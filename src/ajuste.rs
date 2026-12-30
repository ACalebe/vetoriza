//! Pontos densos -> mínimo de nós. Cantos primeiro, depois programação dinâmica entre retas e cúbicas.

use crate::contorno::{P, reta};

#[derive(Clone, Copy, Debug)]
pub enum Seg {
    Reta,
    Curva(P, P),
}

#[derive(Clone, Debug)]
pub enum Forma {
    /// nós.len() == segs.len() se fechado, +1 se aberto
    Caminho { nos: Vec<P>, segs: Vec<Seg>, fechado: bool },
    Elipse { c: P, rx: f64, ry: f64, ang: f64 },
}

#[cfg(test)]
impl Forma {
    pub fn pontos(&self) -> usize {
        match self {
            Forma::Caminho { nos, .. } => nos.len(),
            Forma::Elipse { .. } => 4,
        }
    }
}

fn sub(a: P, b: P) -> P { [a[0] - b[0], a[1] - b[1]] }
fn som(a: P, b: P, k: f64) -> P { [a[0] + b[0] * k, a[1] + b[1] * k] }
fn esc(a: P, b: P) -> f64 { a[0] * b[0] + a[1] * b[1] }
fn cruz(a: P, b: P) -> f64 { a[0] * b[1] - a[1] * b[0] }
fn nor(a: P) -> f64 { a[0].hypot(a[1]) }
fn uni(a: P) -> P { let n = nor(a).max(1e-12); [a[0] / n, a[1] / n] }

fn bez(p: &[P; 4], t: f64) -> P {
    let s = 1.0 - t;
    let (a, b, c, d) = (s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t);
    [a * p[0][0] + b * p[1][0] + c * p[2][0] + d * p[3][0], a * p[0][1] + b * p[1][1] + c * p[2][1] + d * p[3][1]]
}

/// Resolve A x = b (n <= 6) por eliminação com pivô.
fn resolver<const N: usize>(mut a: [[f64; N]; N], mut b: [f64; N]) -> Option<[f64; N]> {
    for i in 0..N {
        let p = (i..N).max_by(|&x, &y| a[x][i].abs().total_cmp(&a[y][i].abs()))?;
        if a[p][i].abs() < 1e-12 {
            return None;
        }
        a.swap(i, p);
        b.swap(i, p);
        for r in i + 1..N {
            let k = a[r][i] / a[i][i];
            for c in i..N {
                a[r][c] -= k * a[i][c];
            }
            b[r] -= k * b[i];
        }
    }
    let mut x = [0.0; N];
    for i in (0..N).rev() {
        x[i] = (b[i] - (i + 1..N).map(|c| a[i][c] * x[c]).sum::<f64>()) / a[i][i];
    }
    Some(x)
}

/// Quadrática local por comprimento de arco: (posição, tangente, resíduo máximo) em s = 0.
fn local(am: &[(f64, P)]) -> Option<(P, P, f64)> {
    if am.len() < 4 {
        return None;
    }
    let mut a = [[0.0; 3]; 3];
    let (mut bx, mut by) = ([0.0; 3], [0.0; 3]);
    for &(s, p) in am {
        let v = [1.0, s, s * s];
        for i in 0..3 {
            for j in 0..3 {
                a[i][j] += v[i] * v[j];
            }
            bx[i] += v[i] * p[0];
            by[i] += v[i] * p[1];
        }
    }
    let (x, y) = (resolver(a, bx)?, resolver(a, by)?);
    let r = am
        .iter()
        .map(|&(s, p)| {
            let tg = uni([x[1] + 2.0 * x[2] * s, y[1] + 2.0 * y[2] * s]);
            cruz(tg, sub(p, [x[0] + x[1] * s + x[2] * s * s, y[0] + y[1] * s + y[2] * s * s])).abs()
        })
        .fold(0.0, f64::max);
    Some(([x[0], y[0]], uni([x[1], y[1]]), r))
}

struct Traco<'a> {
    p: &'a [P],
    s: Vec<f64>, // arco acumulado; fechado tem um a mais
    fechado: bool,
}

impl Traco<'_> {
    fn total(&self) -> f64 { *self.s.last().unwrap() }
    /// Pontos com arco em [s0+a, s0+b], com arco relativo a s0.
    fn janela(&self, s0: f64, a: f64, b: f64) -> Vec<(f64, P)> {
        let (n, t) = (self.p.len(), self.total());
        let mut v = vec![];
        let voltas: &[f64] = if self.fechado { &[-1.0, 0.0, 1.0] } else { &[0.0] };
        for &k in voltas {
            let d = k * t - s0;
            let i0 = self.s[..n].partition_point(|&s| s + d < a);
            for i in i0..n {
                let r = self.s[i] + d;
                if r > b {
                    break;
                }
                v.push((r, self.p[i]));
            }
        }
        v
    }
}

struct Canto {
    s: f64,
    v: P,
    corte: f64,
    forca: f64,
}

fn cantos(t: &Traco, q: f64) -> Vec<Canto> {
    let mut achados: Vec<Canto> = vec![];
    let total = t.total();
    for i in 0..t.p.len() {
        let s = t.s[i];
        let mut melhor: Option<Canto> = None;
        for l in [7.0f64, 4.5, 3.0] {
            if total < 2.2 * l || !t.fechado && (s < 2.5 || total - s < 2.5) {
                continue;
            }
            let folga = if l < 4.0 { 0.7 } else { 1.2 };
            let (e, d) = (t.janela(s, -l, -folga), t.janela(s, folga, l));
            if e.len() < 3 || d.len() < 3 {
                continue;
            }
            let pts = |v: &[(f64, P)]| v.iter().map(|x| x.1).collect::<Vec<_>>();
            let ((ce, de), (cd, dd)) = (reta(&pts(&e)), reta(&pts(&d)));
            let ang = cruz(de, dd).atan2(esc(de, dd)).abs();
            if ang < 0.40 {
                continue;
            }
            let k = cruz(sub(cd, ce), dd) / cruz(de, dd);
            let mut v = if ang > 3.0 { t.p[i] } else { som(ce, de, k) };
            let meia = (std::f64::consts::PI - ang) * 0.5;
            let res = |v: &[(f64, P)], c: P, d: P| v.iter().map(|x| cruz(d, sub(x.1, c)).abs()).fold(0.0, f64::max);
            let torto = res(&e, ce, de).max(res(&d, cd, dd));
            let permitido = 0.3 + 0.5 / meia.tan().max(0.12);
            if torto > 0.035 * q {
                // Lados curvos: num canto de verdade o ângulo sobrevive à extrapolação; numa curva lisa, some.
                match cruzar_curvas(&e, &d) {
                    Some((q, a)) if l > 4.0 && a > 0.4 && torto < 0.6 && nor(sub(q, v)) < 1.0 => v = q,
                    _ => continue,
                }
            }
            let dist = nor(sub(v, t.p[i]));
            if dist > permitido {
                continue;
            }
            let forca = ang - 0.3 * dist / permitido;
            if melhor.as_ref().is_none_or(|m| forca > m.forca + 0.1) {
                melhor = Some(Canto { s, v, corte: (dist * 1.3 + 0.4).max(1.1), forca });
            }
        }
        achados.extend(melhor);
    }
    achados.sort_by(|a, b| b.forca.total_cmp(&a.forca));
    let mut fica: Vec<Canto> = vec![];
    for c in achados {
        let longe = |o: &Canto| {
            let d = (c.s - o.s).abs();
            let d = if t.fechado { d.min(total - d) } else { d };
            d > 2.6 && nor(sub(c.v, o.v)) > 1.2
        };
        if fica.iter().all(longe) {
            fica.push(c);
        }
    }
    fica.sort_by(|a, b| a.s.total_cmp(&b.s));
    fica
}

fn cruzar_curvas(e: &[(f64, P)], d: &[(f64, P)]) -> Option<(P, f64)> {
    let q = |v: &[(f64, P)]| -> Option<([f64; 3], [f64; 3])> {
        if v.len() < 5 {
            return None;
        }
        let mut a = [[0.0; 3]; 3];
        let (mut bx, mut by) = ([0.0; 3], [0.0; 3]);
        for &(s, p) in v {
            let w = [1.0, s, s * s];
            for i in 0..3 {
                for j in 0..3 {
                    a[i][j] += w[i] * w[j];
                }
                bx[i] += w[i] * p[0];
                by[i] += w[i] * p[1];
            }
        }
        // curvatura só entra se for clara: segura o ruído da extrapolação
        a[2][2] += 1.5;
        Some((resolver(a, bx)?, resolver(a, by)?))
    };
    let ((ex, ey), (dx, dy)) = (q(e)?, q(d)?);
    let (mut a, mut b) = (0.0, 0.0);
    let ev = |c: &[f64; 3], s: f64| c[0] + c[1] * s + c[2] * s * s;
    let dv = |c: &[f64; 3], s: f64| c[1] + 2.0 * c[2] * s;
    for _ in 0..8 {
        let f = [ev(&ex, a) - ev(&dx, b), ev(&ey, a) - ev(&dy, b)];
        let j = [[dv(&ex, a), -dv(&dx, b)], [dv(&ey, a), -dv(&dy, b)]];
        let r = resolver(j, f)?;
        a -= r[0];
        b -= r[1];
        if a.abs() > 4.0 || b.abs() > 4.0 {
            return None;
        }
    }
    let (te, td) = ([dv(&ex, a), dv(&ey, a)], [dv(&dx, b), dv(&dy, b)]);
    Some(([ev(&ex, a), ev(&ey, a)], cruz(te, td).atan2(esc(te, td)).abs()))
}

#[derive(Clone, Copy)]
struct Cand {
    p: P,
    /// Tangente conhecida; None nos cantos, onde a alça é livre.
    t: Option<P>,
    /// índice do primeiro ponto do trecho depois do candidato
    i: usize,
    eixo: bool,
}

/// Cúbica com pontas fixas. Alças: na direção dada, ou livres nos cantos.
fn cubica(pts: &[P], a: P, ta: Option<P>, b: P, tb: Option<P>) -> Option<(P, P, f64, f64)> {
    let passo = pts.len().div_ceil(28).max(1);
    let q: Vec<P> = pts.iter().copied().step_by(passo).collect();
    let corda = nor(sub(b, a));
    let mut u = vec![];
    let mut ant = a;
    let mut acc = 0.0;
    for &p in &q {
        acc += nor(sub(p, ant));
        u.push(acc);
        ant = p;
    }
    let tot = acc + nor(sub(b, ant));
    if tot < 1e-6 {
        return None;
    }
    u.iter_mut().for_each(|x| *x /= tot);
    if q.len() < 2 {
        return Some((som(a, sub(b, a), 1.0 / 3.0), som(b, sub(a, b), 1.0 / 3.0), 0.0, 0.0));
    }
    let livres = ta.is_none() as usize + tb.is_none() as usize;
    let poucos = q.len() < 3 + 2 * livres;
    let (dir_a, dir_b) = (ta.or(poucos.then(|| uni(sub(q[0], a)))), tb.or(poucos.then(|| uni(sub(b, q[q.len() - 1])))));
    let mut c = [a, a, b, b];
    let mut maxd = f64::MAX;
    let mut soma = 0.0;
    for it in 0..7 {
        // incógnitas: c1 = a + x0*e0 + x1*e1 ; c2 = b + x2*f0 + x3*f1
        let ea = dir_a.map_or([[1.0, 0.0], [0.0, 1.0]], |t| [t, [0.0, 0.0]]);
        let eb = dir_b.map_or([[1.0, 0.0], [0.0, 1.0]], |t| [[-t[0], -t[1]], [0.0, 0.0]]);
        let base = [ea[0], ea[1], eb[0], eb[1]];
        let mut m = [[0.0; 4]; 4];
        let mut v = [0.0; 4];
        for (p, &t) in q.iter().zip(&u) {
            let s = 1.0 - t;
            let (b1, b2) = (3.0 * s * s * t, 3.0 * s * t * t);
            let fixo = bez(&[a, a, b, b], t);
            let r = sub(*p, fixo);
            let g = [b1, b1, b2, b2];
            for i in 0..4 {
                for j in 0..4 {
                    m[i][j] += g[i] * g[j] * esc(base[i], base[j]);
                }
                v[i] += g[i] * esc(base[i], r);
            }
        }
        for i in 0..4 {
            m[i][i] += 1e-7;
        }
        let x = resolver(m, v)?;
        if dir_a.is_some() && !(0.02 * tot..1.2 * tot).contains(&x[0]) || dir_b.is_some() && !(0.02 * tot..1.2 * tot).contains(&x[2]) {
            return None;
        }
        c[1] = som(som(a, base[0], x[0]), base[1], x[1]);
        c[2] = som(som(b, base[2], x[2]), base[3], x[3]);
        if nor(sub(c[1], a)) > 1.3 * tot || nor(sub(c[2], b)) > 1.3 * tot {
            return None;
        }
        maxd = 0.0;
        soma = 0.0;
        for (p, t) in q.iter().zip(u.iter_mut()) {
            for _ in 0..2 {
                let s = 1.0 - *t;
                let d = sub(bez(&c, *t), *p);
                let d1 = [0, 1].map(|k| 3.0 * (s * s * (c[1][k] - c[0][k]) + 2.0 * s * *t * (c[2][k] - c[1][k]) + *t * *t * (c[3][k] - c[2][k])));
                let d2 = [0, 1].map(|k| 6.0 * (s * (c[2][k] - 2.0 * c[1][k] + c[0][k]) + *t * (c[3][k] - 2.0 * c[2][k] + c[1][k])));
                let den = esc(d1, d1) + esc(d, d2);
                let den = if den > 1e-9 { den } else { esc(d1, d1).max(1e-9) };
                *t = (*t - (esc(d, d1) / den).clamp(-0.15, 0.15)).clamp(0.0, 1.0);
            }
            let e = nor(sub(bez(&c, *t), *p));
            maxd = f64::max(maxd, e);
            soma += e * e;
        }
        if it >= 2 && maxd > 6.0 * (corda * 0.01 + 1.0) {
            break;
        }
    }
    // Curva mais comprida que o contorno deu uma volta extra: passa pelos pontos, mas inventa área.
    let comprimento: f64 = (0..32).map(|i| nor(sub(bez(&c, (i + 1) as f64 / 32.0), bez(&c, i as f64 / 32.0)))).sum();
    if comprimento > 1.12 * tot + 1.0 {
        return None;
    }
    if passo > 1 && maxd < 1.5 {
        // confere todos os pontos, não só a amostra: um canto curto pode caber entre duas amostras
        let pol: Vec<P> = (0..=96).map(|i| bez(&c, i as f64 / 96.0)).collect();
        let mut k = 0;
        for p in pts {
            let d = |k: usize| {
                let (a, v) = (pol[k], sub(pol[k + 1], pol[k]));
                let t = (esc(sub(*p, a), v) / esc(v, v).max(1e-12)).clamp(0.0, 1.0);
                nor(sub(*p, som(a, v, t)))
            };
            while k + 1 < 96 && d(k + 1) <= d(k) {
                k += 1;
            }
            maxd = maxd.max(d(k));
        }
    }
    Some((c[1], c[2], maxd, (soma / q.len() as f64).sqrt()))
}

/// Quanto pesa chegar perto da tolerância: alto o bastante para reta longa não virar curva com barriga.
const PESO: f64 = 1.0;

struct Trecho {
    nos: Vec<Cand>,
    segs: Vec<Seg>,
}

struct Reto {
    a: f64,
    b: f64,
    pa: P,
    pb: P,
    d: P,
}

fn trechos_retos(t: &Traco, sj: f64) -> Vec<Reto> {
    let (p, s, n) = (t.p, &t.s, t.p.len());
    let folga = 0.05 * sj;
    let mut v: Vec<Reto> = vec![];
    let serve = |i: usize, j: usize| {
        let (c, d) = reta(&p[i..j]);
        if p[i..j].iter().any(|q| cruz(d, sub(*q, c)).abs() > folga) {
            return None;
        }
        // giro ao longo do trecho, pela curvatura da parábola ajustada: arco de círculo grande não passa
        let (mut m, mut b) = ([[0.0; 3]; 3], [0.0; 3]);
        let l = s[j - 1] - s[i];
        for q in &p[i..j] {
            let (x, y) = (esc(d, sub(*q, c)) / l, cruz(d, sub(*q, c)));
            let w = [1.0, x, x * x];
            for a in 0..3 {
                for e in 0..3 {
                    m[a][e] += w[a] * w[e];
                }
                b[a] += w[a] * y;
            }
        }
        let k = resolver(m, b)?;
        ((2.0 * k[2] / l).abs() * 2.0 < sj * if l < 30.0 { 0.006 } else { 0.012 }).then_some((c, d))
    };
    let mut i = 0;
    while i < n {
        let mut j = s.partition_point(|&x| x < s[i] + 12.0 * sj.sqrt());
        if j >= n {
            break;
        }
        let Some(mut r) = (j - i >= 6).then(|| serve(i, j)).flatten() else {
            i = s.partition_point(|&x| x < s[i] + 2.5).max(i + 1);
            continue;
        };
        let mut passo = (j - i) / 2;
        while passo > 0 {
            match (j + passo <= n).then(|| serve(i, j + passo)).flatten() {
                Some(x) => {
                    r = x;
                    j += passo;
                    passo = (j - i) / 2;
                }
                None => passo /= 2,
            }
        }
        // refaz pelo miolo e apara as pontas que já começaram a curvar
        let g = (j - i) / 8;
        let (c, mut d) = if j - i > 16 { reta(&p[i + g..j - g]) } else { r };
        let l = s[j - 1] - s[i];
        for k in 0..2 {
            if d[k].abs() * l < 0.08 {
                d = [0.0; 2];
                d[1 - k] = p[j - 1][1 - k] - p[i][1 - k];
                d = uni(d);
            }
        }
        let fora = |q: P| cruz(d, sub(q, c)).abs() > 0.04 * sj;
        let (mut a, mut b) = (i, j - 1);
        while a + 6 < b && fora(p[a]) { a += 1 }
        while a + 6 < b && fora(p[b]) { b -= 1 }
        let pe = |q: P| som(c, d, esc(sub(q, c), d));
        // O desvio cresce com o quadrado da distância: duas leituras dizem onde a curva começou de fato.
        let recuo = |k: usize, passo: isize| -> f64 {
            let mut q = k as isize;
            loop {
                q += passo;
                if q < 0 || q >= n as isize || (s[q as usize] - s[k]).abs() > 40.0 {
                    return 0.0;
                }
                let e = cruz(d, sub(p[q as usize], c)).abs();
                if e > 0.5 * sj.sqrt() {
                    let (x, y) = ((0.04 * sj).sqrt(), e.sqrt());
                    return ((s[q as usize] - s[k]).abs() * x / (y - x)).min(0.3 * (s[b] - s[a]));
                }
            }
        };
        let (ra, rb) = (recuo(a, -1), recuo(b, 1));
        v.push(Reto { a: s[a] + ra, b: s[b] - rb, pa: som(pe(p[a]), d, ra), pb: som(pe(p[b]), d, -rb), d });
        i = j;
    }
    v
}

/// Escolhe os nós de um trecho liso entre `a` e `b`.
fn trecho(pts: &[P], a: Cand, b: Cand, tol: f64, q: f64) -> Trecho {
    let n = pts.len();
    if n < 2 {
        return Trecho { nos: vec![a, b], segs: vec![Seg::Reta] };
    }
    let mut s = vec![0.0; n];
    for i in 1..n {
        s[i] = s[i - 1] + nor(sub(pts[i], pts[i - 1]));
    }
    let t = Traco { p: pts, s, fechado: false };
    let total = t.total();
    let suave = |s0: f64| -> Option<(P, P)> {
        let mut r = None;
        for j in [8.0, 5.5, 4.0, 2.8, 2.0] {
            let j = f64::min(j, (s0.min(total - s0) + 1.5).max(2.0));
            if let Some((p, tg, res)) = local(&t.janela(s0, -j, j)) {
                r = Some((p, tg));
                if res < 0.06 * q {
                    break;
                }
            }
        }
        r
    };
    let mut cs = vec![Cand { i: 0, ..a }];
    // Varredura fina; vira candidato quem acumulou giro, distância ou fica onde a curvatura muda.
    let h = (total / 2000.0).max(1.5);
    let mut fina: Vec<(f64, P, P)> = vec![];
    let mut s0 = 1.5;
    while s0 < total - 1.4 {
        if let Some((p, tg)) = suave(s0) {
            fina.push((s0, p, tg));
        }
        s0 += h;
    }
    let giro = |a: P, b: P| cruz(a, b).atan2(esc(a, b));
    let k = (4.5 / h).round().max(1.0) as usize;
    let salto: Vec<f64> = (0..fina.len())
        .map(|i| {
            if i < k || i + k >= fina.len() {
                return 0.0;
            }
            (giro(fina[i].2, fina[i + k].2) - giro(fina[i - k].2, fina[i].2)).abs()
        })
        .collect();
    let longo = (total / 24.0).max(6.0);
    let mut interno: Vec<(f64, Cand)> = vec![];
    let (mut ac, mut ult) = (0.0, 0.0);
    for i in 0..fina.len() {
        let (s0, p, tg) = fina[i];
        if i > 0 {
            ac += giro(fina[i - 1].2, tg).abs();
        }
        let pico = salto[i] > 0.07 && (i.saturating_sub(k / 2 + 1)..(i + k / 2 + 2).min(fina.len())).all(|j| salto[j] <= salto[i]);
        if pico || ac > 0.2 || s0 - ult > longo {
            interno.push((s0, Cand { p, t: Some(tg), i: t.s.partition_point(|&x| x < s0), eixo: false }));
            ac = 0.0;
            ult = s0;
        }
    }
    // Extremos: onde designer põe nó, com alça na horizontal ou vertical.
    let mut ext = vec![];
    for w in interno.windows(2) {
        let (ta, tb) = (w[0].1.t.unwrap(), w[1].1.t.unwrap());
        for k in 0..2 {
            if ta[k] * tb[k] <= 0.0 && (ta[k] != 0.0 || tb[k] != 0.0) && esc(ta, tb) > 0.0 {
                let f = ta[k].abs() / (ta[k].abs() + tb[k].abs());
                let s0 = w[0].0 + (w[1].0 - w[0].0) * f;
                if let Some((p, tg)) = suave(s0) {
                    if tg[k].abs() < 0.12 {
                        let mut e = [0.0; 2];
                        e[1 - k] = tg[1 - k].signum();
                        ext.push((s0, Cand { p, t: Some(e), i: t.s.partition_point(|&x| x < s0), eixo: true }));
                    }
                }
            }
        }
    }
    interno.retain(|c| ext.iter().all(|e| (e.0 - c.0).abs() > 1.2));
    interno.extend(ext);
    interno.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Trechos de fato retos: nós nas pontas, com a direção exata da reta.
    let retos = trechos_retos(&t, q);
    for r in &retos {
        interno.retain(|c| c.0 < r.a - 2.0 || c.0 > r.b + 2.0);
        for (s0, p) in [(r.a, r.pa), (r.b, r.pb)] {
            if s0 > 2.0 && s0 < total - 2.0 {
                interno.push((s0, Cand { p, t: Some(r.d), i: t.s.partition_point(|&x| x < s0), eixo: true }));
            }
        }
    }
    interno.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut arco: Vec<f64> = vec![0.0];
    arco.extend(interno.iter().map(|c| c.0));
    arco.push(total);
    cs.extend(interno.iter().map(|c| c.1));
    cs.push(Cand { i: n, ..b });
    let m = cs.len();
    let mut custo = vec![f64::MAX; m];
    let mut vem = vec![(0usize, Seg::Reta); m];
    custo[0] = 0.0;
    for i in 0..m - 1 {
        if custo[i] == f64::MAX {
            continue;
        }
        let mut falhas = 0;
        let mut giro = 0.0;
        for j in i + 1..m {
            if let (Some(x), Some(y)) = (cs[j - 1].t, cs[j].t) {
                giro += cruz(x, y).atan2(esc(x, y)).abs();
            }
            let (ca, cb) = (&cs[i], &cs[j]);
            let meio = &pts[ca.i.min(cb.i)..cb.i];
            let extra = if j == m - 1 { 0.0 } else if cb.eixo { 0.0 } else { 0.25 };
            let d = uni(sub(cb.p, ca.p));
            let desvio = |p: &P| cruz(d, sub(*p, ca.p)).abs();
            let mx = meio.iter().map(desvio).fold(0.0, f64::max);
            let mut op: Option<(f64, Seg)> = None;
            // reta exige que a tangente dos nós lisos concorde
            let concorda = |t: Option<P>| t.is_none_or(|t| cruz(t, d).abs() < 0.12 && esc(t, d) > 0.0);
            let folga_reta = if q > 1.0 && q < 4.0 { 0.35 } else { 0.9 };
            if mx <= tol * folga_reta && (j == i + 1 || concorda(ca.t) && concorda(cb.t)) {
                op = Some((1.0 + 0.5 * (mx / tol).powi(2), Seg::Reta));
            }
            if giro < 3.0 && mx > 0.25 * tol {
                if let Some((c1, c2, e, _)) = cubica(meio, ca.p, ca.t, cb.p, cb.t) {
                    // curva que engole uma reta longa fica com barriga
                    let engole = retos.iter().any(|r| r.a >= arco[i] - 0.1 && r.b <= arco[j] + 0.1 && r.b - r.a > 30.0 && r.b - r.a > 0.3 * (arco[j] - arco[i]));
                    let k = 1.3 + PESO * (e / tol).powi(2) + if engole { 1.5 } else { 0.0 };
                    if e <= tol && op.is_none_or(|o| k < o.0) {
                        op = Some((k, Seg::Curva(c1, c2)));
                    }
                }
            }
            if op.is_none() && j == i + 1 {
                op = Some((3.0 + mx, Seg::Reta));
                if let Some((c1, c2, e, _)) = cubica(meio, ca.p, ca.t, cb.p, cb.t).filter(|c| c.2 < mx) {
                    op = Some((3.0 + e, Seg::Curva(c1, c2)));
                }
            }
            match op {
                Some((k, sg)) => {
                    falhas = 0;
                    if custo[i] + k + extra < custo[j] {
                        custo[j] = custo[i] + k + extra;
                        vem[j] = (i, sg);
                    }
                }
                None => {
                    falhas += 1;
                    if falhas > 7 || giro > 3.6 {
                        break;
                    }
                }
            }
        }
    }
    let mut j = m - 1;
    let (mut nos, mut segs) = (vec![cs[j]], vec![]);
    while j > 0 {
        segs.push(vem[j].1);
        j = vem[j].0;
        nos.push(cs[j]);
    }
    nos.reverse();
    segs.reverse();
    Trecho { nos, segs }
}

fn elipse(p: &[P], q: f64) -> Option<Forma> {
    let n = p.len() as f64;
    let c0 = [p.iter().map(|q| q[0]).sum::<f64>() / n, p.iter().map(|q| q[1]).sum::<f64>() / n];
    let esc_ = p.iter().map(|q| nor(sub(*q, c0))).fold(0.0, f64::max);
    if esc_ < 1.2 {
        return None;
    }
    // círculo
    let mut a = [[0.0; 3]; 3];
    let mut b = [0.0; 3];
    let mut m5 = [[0.0; 5]; 5];
    let mut b5 = [0.0; 5];
    for q in p {
        let (x, y) = ((q[0] - c0[0]) / esc_, (q[1] - c0[1]) / esc_);
        let v = [x, y, 1.0];
        let w = [x * x - y * y, x * y, x, y, 1.0];
        for i in 0..3 {
            for j in 0..3 {
                a[i][j] += v[i] * v[j];
            }
            b[i] += v[i] * (x * x + y * y);
        }
        for i in 0..5 {
            for j in 0..5 {
                m5[i][j] += w[i] * w[j];
            }
            b5[i] += w[i] * (x * x + y * y);
        }
    }
    let k = resolver(a, b)?;
    let c = [c0[0] + k[0] * 0.5 * esc_, c0[1] + k[1] * 0.5 * esc_];
    let r = (k[2] + (k[0] * k[0] + k[1] * k[1]) * 0.25).max(0.0).sqrt() * esc_;
    let bom = |f: &dyn Fn(P) -> f64| {
        let e: Vec<f64> = p.iter().map(|q| f(*q).abs()).collect();
        let mx = e.iter().copied().fold(0.0, f64::max);
        let rms = (e.iter().map(|x| x * x).sum::<f64>() / n).sqrt();
        mx < 0.3 * q.sqrt() && rms < 0.11 * q.sqrt()
    };
    if bom(&|q| nor(sub(q, c)) - r) {
        return Some(Forma::Elipse { c, rx: r, ry: r, ang: 0.0 });
    }
    // cônica: x²+y² = A(x²-y²) + Bxy + Cx + Dy + E
    let k = resolver(m5, b5)?;
    let (qa, qb, qc) = (1.0 - k[0], -k[1], 1.0 + k[0]);
    if 4.0 * qa * qc - qb * qb <= 1e-6 {
        return None;
    }
    let ce = resolver([[2.0 * qa, qb], [qb, 2.0 * qc]], [k[2], k[3]])?;
    let f = k[4] + qa * ce[0] * ce[0] + qb * ce[0] * ce[1] + qc * ce[1] * ce[1];
    let mut ang = 0.5 * qb.atan2(qa - qc);
    let (s, co) = ang.sin_cos();
    let l1 = qa * co * co + qb * s * co + qc * s * s;
    let l2 = qa * s * s - qb * s * co + qc * co * co;
    if f <= 0.0 || l1 <= 0.0 || l2 <= 0.0 {
        return None;
    }
    let (mut rx, mut ry) = ((f / l1).sqrt() * esc_, (f / l2).sqrt() * esc_);
    let c = [c0[0] + ce[0] * esc_, c0[1] + ce[1] * esc_];
    let q = std::f64::consts::FRAC_PI_2;
    if ang.abs() > q * 0.5 {
        ang -= q * ang.signum();
        std::mem::swap(&mut rx, &mut ry);
    }
    if ang.abs() * (rx - ry).abs() < 0.15 {
        ang = 0.0;
    }
    let (s, co) = ang.sin_cos();
    let e = |p: P| {
        let d = sub(p, c);
        let (x, y) = (d[0] * co + d[1] * s, -d[0] * s + d[1] * co);
        let g = (x / rx).powi(2) + (y / ry).powi(2) - 1.0;
        let gr = 2.0 * (x / (rx * rx)).hypot(y / (ry * ry));
        g / gr.max(1e-9)
    };
    bom(&e).then_some(Forma::Elipse { c, rx, ry, ang })
}

/// `q`: 1 em imagem limpa; maior quanto mais ruído há nos pontos.
pub fn ajustar(p: &[P], fechado: bool, tol: f64, q: f64) -> Forma {
    let n = p.len();
    if fechado && n >= 8 {
        if let Some(e) = elipse(p, q) {
            // fresta em forma de lua também cai sobre um círculo; só a área distingue
            let area = (0..n).map(|i| cruz(p[i], p[(i + 1) % n])).sum::<f64>().abs() * 0.5;
            if let Forma::Elipse { rx, ry, .. } = e {
                if (area / (std::f64::consts::PI * rx * ry) - 1.0).abs() < 0.12 {
                    return e;
                }
            }
        }
    }
    let mut s = vec![0.0];
    for i in 1..n + fechado as usize {
        s.push(s[i - 1] + nor(sub(p[i % n], p[i - 1])));
    }
    let t = Traco { p, s, fechado };
    let total = t.total();
    let cs = if n >= 6 { cantos(&t, q) } else { vec![] };
    let livre = |p: P| Cand { p, t: None, i: 0, eixo: false };

    // (candidato, corte de pontos contaminados, arco)
    let mut quinas: Vec<(Cand, f64, f64)> = cs.iter().map(|c| (livre(c.v), c.corte, c.s)).collect();
    let mut fixas = vec![false; quinas.len()];
    if !fechado {
        quinas.insert(0, (livre(p[0]), 0.01, 0.0));
        quinas.push((livre(p[n - 1]), 0.01, total));
        fixas.insert(0, true);
        fixas.push(true);
    } else if quinas.is_empty() {
        // laço liso: começa num extremo horizontal/vertical
        let i = (0..n).min_by(|&a, &b| p[a][1].total_cmp(&p[b][1])).unwrap();
        let c = local(&t.janela(t.s[i], -4.0, 4.0)).map(|l| {
            let eixo = l.1[1].abs() < 0.15;
            Cand { p: l.0, t: Some(if eixo { [l.1[0].signum(), 0.0] } else { l.1 }), i: 0, eixo }
        });
        quinas.push((c.unwrap_or(livre(p[i])), 0.3, t.s[i]));
        fixas.push(false);
    }
    let nq = quinas.len();
    let partes = if fechado { nq } else { nq - 1 };
    let (mut nos, mut segs, mut fixo, mut usados): (Vec<Cand>, Vec<Seg>, Vec<bool>, Vec<Vec<P>>) = Default::default();
    for k in 0..partes {
        let (a, b) = (&quinas[k], &quinas[(k + 1) % nq]);
        let mut comp = b.2 - a.2;
        if comp <= 1e-9 {
            comp += total;
        }
        let (ca, cb) = (a.1.min(comp * 0.3), b.1.min(comp * 0.3));
        let pts: Vec<P> = t.janela(a.2, ca, comp - cb).into_iter().map(|x| x.1).collect();
        let tr = trecho(&pts, a.0, b.0, tol, q);
        // pontos de cada segmento, para o acerto fino
        let m = tr.nos.len();
        for i in 0..m - 1 {
            nos.push(tr.nos[i]);
            fixo.push(i == 0 && fixas[k]);
            segs.push(tr.segs[i]);
            let (x, y) = (tr.nos[i].i.min(pts.len()), tr.nos[i + 1].i.min(pts.len()));
            let x = if i == 0 { 0 } else { x };
            let y = if i == m - 2 { pts.len() } else { y };
            usados.push(pts[x.min(y)..y].to_vec());
        }
    }
    if !fechado {
        nos.push(quinas[nq - 1].0);
        fixo.push(true);
    }
    acertar(&mut nos, &mut segs, &fixo, &usados, fechado, tol);
    Forma::Caminho { nos: nos.iter().map(|c| c.p).collect(), segs, fechado }
}

/// Retas longas definem os cantos; retas quase retas viram retas exatas; curvas são refeitas encostando nelas.
fn acertar(nos: &mut [Cand], segs: &mut [Seg], fixo: &[bool], usados: &[Vec<P>], fechado: bool, tol: f64) {
    let (n, m) = (nos.len(), segs.len());
    let reta_de = |i: usize| (matches!(segs[i], Seg::Reta) && usados[i].len() >= 4).then(|| reta(&usados[i]));
    let retas: Vec<_> = (0..m).map(reta_de).collect();
    for i in 0..n {
        if fixo[i] {
            continue;
        }
        let ant = if i > 0 { Some(i - 1) } else if fechado { Some(m - 1) } else { None };
        let (ra, rb) = (ant.and_then(|a| retas[a]), if i < m { retas[i] } else { None });
        let p = nos[i].p;
        let alvo = match (ra, rb) {
            (Some((ca, da)), Some((cb, db))) if cruz(da, db).abs() > 0.15 => som(ca, da, cruz(sub(cb, ca), db) / cruz(da, db)),
            (Some((c, d)), None) | (None, Some((c, d))) => som(c, d, esc(sub(p, c), d)),
            _ => p,
        };
        // em canto agudo, um erro pequeno na borda anda muito ao longo dela
        let agudo = match (ra, rb) { (Some(a), Some(b)) => cruz(a.1, b.1).abs().max(0.2), _ => 1.0 };
        let longas = ra.is_some() && rb.is_some() && ant.is_some_and(|a| usados[a].len() >= 12) && i < m && usados[i].len() >= 12;
        if nor(sub(alvo, p)) < if longas { 2.0 } else { 0.8 } / agudo {
            nos[i].p = alvo;
        }
        // nó liso entre reta e curva: a tangente é a da reta
        if nos[i].t.is_some() {
            if let (Some((_, d)), None) | (None, Some((_, d))) = (ra, rb) {
                nos[i].t = Some(d);
            }
        }
    }
    for i in 0..m {
        if !matches!(segs[i], Seg::Reta) {
            continue;
        }
        let j = (i + 1) % n;
        let d = sub(nos[j].p, nos[i].p);
        for k in 0..2 {
            if d[k].abs() < 0.3 && d[k].abs() < 0.03 * d[1 - k].abs() {
                let v = match (fixo[i], fixo[j]) {
                    (true, true) => continue,
                    (true, false) => nos[i].p[k],
                    (false, true) => nos[j].p[k],
                    _ => (nos[i].p[k] + nos[j].p[k]) * 0.5,
                };
                nos[i].p[k] = v;
                nos[j].p[k] = v;
                let mut e = [0.0; 2];
                e[1 - k] = d[1 - k].signum();
                for x in [i, j] {
                    if nos[x].t.is_some() {
                        nos[x].t = Some(e);
                    }
                }
            }
        }
    }
    for i in 0..m {
        if let Seg::Curva(..) = segs[i] {
            let (a, b) = (nos[i], nos[(i + 1) % n]);
            if let Some((c1, c2, e, _)) = cubica(&usados[i], a.p, a.t, b.p, b.t) {
                if e < 1.5 * tol {
                    segs[i] = Seg::Curva(c1, c2);
                }
            }
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn circulo_vira_primitiva() {
        let p: Vec<P> = (0..200).map(|i| (i as f64 / 200.0 * std::f64::consts::TAU).sin_cos()).map(|(s, c)| [50.0 + 30.0 * c, 50.0 + 30.0 * s]).collect();
        let Forma::Elipse { c, rx, ry, .. } = ajustar(&p, true, 0.35, 1.0) else { panic!() };
        assert!((c[0] - 50.0).abs() < 0.01 && (rx - 30.0).abs() < 0.01 && rx == ry);
    }

    #[test]
    fn retangulo_tem_quatro_nos() {
        let mut p = vec![];
        for i in 0..40 { p.push([10.5 + i as f64, 10.0]) }
        for i in 0..20 { p.push([50.0, 10.5 + i as f64]) }
        for i in 0..40 { p.push([49.5 - i as f64, 30.0]) }
        for i in 0..20 { p.push([10.0, 29.5 - i as f64]) }
        let f = ajustar(&p, true, 0.35, 1.0);
        let Forma::Caminho { nos, segs, .. } = &f else { panic!() };
        assert_eq!(nos.len(), 4, "{f:?}");
        assert!(segs.iter().all(|s| matches!(s, Seg::Reta)));
        assert!(nos.iter().any(|q| nor(sub(*q, [10.0, 10.0])) < 0.05));
    }

    #[test]
    fn lua_fina_nao_vira_circulo() {
        let arco = |r: f64, i: usize| { let a = i as f64 * 0.05; [50.0 + r * a.cos(), 50.0 + r * a.sin()] };
        let p: Vec<P> = (0..24).map(|i| arco(20.2, i)).chain((0..24).rev().map(|i| arco(19.8, i))).collect();
        assert!(matches!(ajustar(&p, true, 0.35, 1.0), Forma::Caminho { .. }));
    }

    #[test]
    fn quarto_de_circulo_cabe_numa_cubica() {
        // 3 px de reta de sobra em cada lado, como sai do detector de retas
        for r in [6.0, 12.0, 95.0, 400.0] {
            let mut p: Vec<P> = vec![[-3.0, 0.0], [-2.0, 0.0], [-1.0, 0.0]];
            let n = (r * 1.57) as usize;
            for i in 0..=n {
                let (s, c) = (i as f64 / n as f64 * std::f64::consts::FRAC_PI_2).sin_cos();
                p.push([r * s, r - r * c]);
            }
            p.extend([[r, r + 1.0], [r, r + 2.0], [r, r + 3.0]]);
            let c = cubica(&p[1..p.len() - 1], p[0], Some([1.0, 0.0]), p[p.len() - 1], Some([0.0, 1.0])).unwrap();
            assert!(c.2 < 0.3, "r={r} erro {:.3}", c.2);
        }
    }

    #[test]
    fn retangulo_arredondado_tem_oito_nos() {
        let mut p: Vec<P> = vec![];
        let r = 12.0;
        for (cx, cy, a0) in [(68.0, 22.0, -90.0f64), (68.0, 58.0, 0.0), (22.0, 58.0, 90.0), (22.0, 22.0, 180.0)] {
            for i in 0..=18 {
                let a = (a0 + i as f64 * 5.0).to_radians();
                p.push([cx + r * a.cos(), cy + r * a.sin()]);
            }
            let (u, v): (f64, f64) = (-(a0.to_radians().sin()).round(), (a0.to_radians().cos()).round());
            let _ = (u, v);
        }
        // preenche os lados retos
        let mut q = vec![];
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            let k = nor(sub(b, a)).ceil().max(1.0) as usize;
            for j in 0..k { q.push(som(a, sub(b, a), j as f64 / k as f64)) }
        }
        let f = ajustar(&q, true, 0.35, 1.0);
        assert!(f.pontos() <= 8, "{} {f:?}", f.pontos());
    }
}
