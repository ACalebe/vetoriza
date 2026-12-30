//! Áreas de degradê linear: acha a direção pela variação das cores e resume o perfil em poucas paradas.

use crate::cores::{Cor, Imagem, dist};

pub const NENHUM: u16 = u16::MAX;

#[derive(Clone, Debug)]
pub struct Degrade {
    u: [f32; 2],
    t0: f32,
    t1: f32,
    pub paradas: Vec<(f32, Cor)>,
}

impl Degrade {
    pub fn cor(&self, x: f32, y: f32) -> Cor {
        let t = ((x * self.u[0] + y * self.u[1] - self.t0) / (self.t1 - self.t0)).clamp(0.0, 1.0);
        let i = self.paradas.partition_point(|p| p.0 < t).clamp(1, self.paradas.len() - 1);
        let ((a, ca), (b, cb)) = (self.paradas[i - 1], self.paradas[i]);
        let k = (t - a) / (b - a).max(1e-6);
        std::array::from_fn(|c| ca[c] + (cb[c] - ca[c]) * k)
    }

    /// Eixo do degradê passando por um ponto da área, já descontada a margem.
    pub fn eixo(&self, perto: [f64; 2], margem: f64) -> [f64; 4] {
        let u = [self.u[0] as f64, self.u[1] as f64];
        let t = (perto[0] + margem) * u[0] + (perto[1] + margem) * u[1];
        let em = |a: f32| [perto[0] + u[0] * (a as f64 - t), perto[1] + u[1] * (a as f64 - t)];
        let (a, b) = (em(self.t0), em(self.t1));
        [a[0], a[1], b[0], b[1]]
    }
}

/// Devolve os degradês e, por pixel, o índice daquele a que pertence.
pub fn achar(img: &Imagem, ruidosa: bool) -> (Vec<Degrade>, Vec<u16>) {
    let (w, h) = (img.w, img.h);
    let (elo, resto) = if ruidosa { (0.04, 0.05) } else { (0.022, 0.028) };
    let mut marca = vec![NENHUM; w * h];
    let mut visto = vec![false; w * h];
    let mut dono = vec![0u32; w * h];
    let mut achados = vec![];
    let mut area: Vec<usize> = vec![];
    let minimo = (w * h / 500).max(150);
    // vizinhança calma: longe de borda, para a mancha não vazar pelo serrilhado
    let calmo: Vec<bool> = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let d = |j: usize| dist(img.px[i], img.px[j]) < elo;
            (x == 0 || d(i - 1)) && (x + 1 == w || d(i + 1)) && (y == 0 || d(i - w)) && (y + 1 == h || d(i + w))
        })
        .collect();
    for s in 0..w * h {
        if visto[s] || !calmo[s] {
            continue;
        }
        area.clear();
        area.push(s);
        visto[s] = true;
        let mut n = 0;
        let (mut lo, mut hi) = (img.px[s], img.px[s]);
        while n < area.len() {
            let i = area[n];
            n += 1;
            for c in 0..4 {
                lo[c] = lo[c].min(img.px[i][c]);
                hi[c] = hi[c].max(img.px[i][c]);
            }
            let (x, y) = (i % w, i / w);
            let mut v = |j: usize| {
                if !visto[j] && calmo[j] {
                    visto[j] = true;
                    area.push(j);
                }
            };
            if x > 0 { v(i - 1) }
            if x + 1 < w { v(i + 1) }
            if y > 0 { v(i - w) }
            if y + 1 < h { v(i + w) }
        }
        if area.len() < minimo || dist(lo, hi) < 0.07 || lo[3] < 0.05 {
            continue;
        }
        let id = s as u32 + 1;
        area.iter().for_each(|&i| dono[i] = id);
        if let Some(g) = linear(img, &area, &|i| dono[i] == id, resto, ruidosa) {
            if achados.len() + 1 >= NENHUM as usize {
                break;
            }
            for &i in &area {
                if dist(img.px[i], g.cor((i % w) as f32 + 0.5, (i / w) as f32 + 0.5)) < 1.6 * resto {
                    marca[i] = achados.len() as u16;
                }
            }
            // cresce até a borda real: sem isso, a franja ao lado do serrilhado viraria cor nova
            let mut fila: Vec<usize> = area.iter().copied().filter(|&i| marca[i] == achados.len() as u16).collect();
            while let Some(i) = fila.pop() {
                let (x, y) = (i % w, i / w);
                for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    if marca[j] == NENHUM && !calmo[j] && dist(img.px[j], g.cor(nx as f32 + 0.5, ny as f32 + 0.5)) < 1.6 * resto {
                        marca[j] = achados.len() as u16;
                        fila.push(j);
                    }
                }
            }
            achados.push(g);
        }
    }
    (achados, marca)
}

fn linear(img: &Imagem, area: &[usize], dentro: &dyn Fn(usize) -> bool, resto: f32, ruidosa: bool) -> Option<Degrade> {
    let w = img.w;
    let passo = ((area.len() as f32).sqrt() / 12.0).clamp(3.0, 40.0) as usize;
    let amostra = (area.len() / 4000).max(1);
    let (mut xx, mut xy, mut yy) = (0f64, 0f64, 0f64);
    for &i in area.iter().step_by(amostra) {
        let (a, b) = (i + passo, i + passo * w);
        if i % w + passo >= w || b >= img.px.len() || !dentro(a) || !dentro(b) {
            continue;
        }
        for c in 0..4 {
            let (dx, dy) = ((img.px[a][c] - img.px[i][c]) as f64, (img.px[b][c] - img.px[i][c]) as f64);
            xx += dx * dx;
            xy += dx * dy;
            yy += dy * dy;
        }
    }
    if xx + yy < 1e-9 {
        return None;
    }
    let mut ang = 0.5 * (2.0 * xy).atan2(xx - yy);
    let q = std::f64::consts::FRAC_PI_4;
    if (ang - (ang / q).round() * q).abs() < 0.012 {
        ang = (ang / q).round() * q;
    }
    let u = [ang.cos() as f32, ang.sin() as f32];
    let t = |i: usize| ((i % w) as f32 + 0.5) * u[0] + ((i / w) as f32 + 0.5) * u[1];
    let (mut t0, mut t1) = (f32::MAX, f32::MIN);
    for &i in area {
        t0 = t0.min(t(i));
        t1 = t1.max(t(i));
    }
    if t1 - t0 < 8.0 {
        return None;
    }
    const N: usize = 64;
    let mut soma = [([0f64; 4], 0f64, 0f64); N];
    for &i in area {
        let f = (t(i) - t0) / (t1 - t0);
        let b = &mut soma[((f * N as f32) as usize).min(N - 1)];
        for c in 0..4 {
            b.0[c] += img.px[i][c] as f64;
        }
        b.1 += 1.0;
        b.2 += f as f64;
    }
    let mut perfil: Vec<(f32, Cor)> = soma.iter().filter(|b| b.1 > 0.0).map(|b| ((b.2 / b.1) as f32, b.0.map(|v| (v / b.1) as f32))).collect();
    if perfil.len() < 3 {
        return None;
    }
    // chiado some na média das faixas; degradê de verdade não
    let (mut lo, mut hi) = (perfil[0].1, perfil[0].1);
    for p in &perfil[1..perfil.len() - 1] {
        for c in 0..4 {
            lo[c] = lo[c].min(p.1[c]);
            hi[c] = hi[c].max(p.1[c]);
        }
    }
    if dist(lo, hi) < if ruidosa { 0.12 } else { 0.05 } {
        return None;
    }
    // estende até as pontas da área
    let n = perfil.len();
    let extra = |a: (f32, Cor), b: (f32, Cor), t: f32| -> (f32, Cor) {
        let k = (t - a.0) / (b.0 - a.0);
        (t, std::array::from_fn(|c| (a.1[c] + (b.1[c] - a.1[c]) * k).clamp(0.0, 3f32.sqrt())))
    };
    let (ini, fim) = (extra(perfil[1], perfil[0], 0.0), extra(perfil[n - 2], perfil[n - 1], 1.0));
    perfil.insert(0, ini);
    perfil.push(fim);
    let mut fica = vec![0, perfil.len() - 1];
    // acrescenta a parada onde a aproximação mais erra
    while fica.len() < 8 {
        let mut pior = (resto * 0.4, 0);
        for j in fica.windows(2) {
            let (a, b) = (perfil[j[0]], perfil[j[1]]);
            for (i, p) in perfil.iter().enumerate().take(j[1]).skip(j[0] + 1) {
                let k = (p.0 - a.0) / (b.0 - a.0).max(1e-6);
                let e = dist(p.1, std::array::from_fn(|c| a.1[c] + (b.1[c] - a.1[c]) * k));
                if e > pior.0 {
                    pior = (e, i);
                }
            }
        }
        if pior.1 == 0 {
            break;
        }
        fica.push(pior.1);
        fica.sort();
    }
    let g = Degrade { u, t0, t1, paradas: fica.iter().map(|&i| perfil[i]).collect() };
    let fora = area.iter().step_by(amostra).filter(|&&i| dist(img.px[i], g.cor((i % w) as f32 + 0.5, (i / w) as f32 + 0.5)) > resto).count();
    (fora * 25 < area.len().div_ceil(amostra)).then_some(g)
}
