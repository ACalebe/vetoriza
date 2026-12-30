//! Regiões conexas e arcos de fronteira. Cada arco é traçado uma vez só e usado pelos dois vizinhos.

use crate::cores::Rotulos;

pub type P = [f64; 2];
pub const FORA: usize = usize::MAX;

pub struct Regiao {
    pub cor: usize,
    pub area: usize,
}

pub struct Arco {
    /// Pontos subpixel, com `esq` à esquerda do sentido de percurso (y para baixo).
    pub pts: Vec<P>,
    pub fechado: bool,
    /// Contorno em degraus de pixel, sem suavização na imagem.
    pub degraus: bool,
    pub esq: usize,
    pub dir: usize,
    pub ini: usize,
    pub fim: usize,
    /// Pixel à esquerda na primeira e na última aresta, para encadear nas junções.
    pix_ini: (i32, i32),
    pix_fim: (i32, i32),
    pix_dir_ini: (i32, i32),
    pix_dir_fim: (i32, i32),
}

pub struct Mapa {
    pub regioes: Vec<Regiao>,
    pub arcos: Vec<Arco>,
    /// Por região: laços de (arco, invertido).
    pub lacos: Vec<Vec<Vec<(usize, bool)>>>,
}

fn componentes(w: usize, h: usize, mapa: &[u16]) -> (Vec<usize>, Vec<Regiao>) {
    let mut id = vec![FORA; w * h];
    let mut regs = vec![];
    let mut pilha = vec![];
    for s in 0..w * h {
        if id[s] != FORA {
            continue;
        }
        let n = regs.len();
        id[s] = n;
        pilha.push(s);
        let mut area = 0;
        while let Some(i) = pilha.pop() {
            area += 1;
            let (x, y) = (i % w, i / w);
            let mut v = |j: usize| {
                if id[j] == FORA && mapa[j] == mapa[s] {
                    id[j] = n;
                    pilha.push(j);
                }
            };
            if x > 0 { v(i - 1) }
            if x + 1 < w { v(i + 1) }
            if y > 0 { v(i - w) }
            if y + 1 < h { v(i + w) }
        }
        regs.push(Regiao { cor: mapa[s] as usize, area });
    }
    (id, regs)
}

/// Ciscos menores que `minimo` pixels adotam a cor do vizinho com mais contato.
fn limpar_ciscos(w: usize, h: usize, mapa: &mut [u16], minimo: usize) {
    for _ in 0..3 {
        let (id, regs) = componentes(w, h, mapa);
        let mut votos: std::collections::HashMap<usize, std::collections::BTreeMap<u16, usize>> = Default::default();
        for i in 0..w * h {
            if regs[id[i]].area >= minimo {
                continue;
            }
            let (x, y) = (i % w, i / w);
            let v = votos.entry(id[i]).or_default();
            for (dx, dy) in [(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                    let j = ny as usize * w + nx as usize;
                    if id[j] != id[i] {
                        *v.entry(mapa[j]).or_default() += 1;
                    }
                }
            }
        }
        if votos.is_empty() {
            return;
        }
        for i in 0..w * h {
            if let Some(v) = votos.get(&id[i]) {
                if let Some((&c, _)) = v.iter().max_by_key(|e| *e.1) {
                    mapa[i] = c;
                }
            }
        }
    }
}

const DIRS: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];

/// `cob(pixel, a, b)`: quanto da cor `a` existe no pixel, em relação a `b`. `k`: quantas vezes a grade foi ampliada.
pub fn tracar(w: usize, h: usize, cob: &dyn Fn(usize, usize, usize) -> f32, rot: &mut Rotulos, cisco: usize, sujo: bool, k: usize) -> Mapa {
    limpar_ciscos(w, h, &mut rot.mapa, cisco);
    let (id, regioes) = componentes(w, h, &rot.mapa);
    let reg = |x: i32, y: i32| if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 { FORA } else { id[y as usize * w + x as usize] };
    // pixel à esquerda/direita da aresta que sai do vértice (vx,vy) na direção d (y para baixo)
    let lados = |vx: i32, vy: i32, d: usize| -> ((i32, i32), (i32, i32)) {
        match d {
            0 => ((vx, vy - 1), (vx, vy)),
            1 => ((vx, vy), (vx - 1, vy)),
            2 => ((vx - 1, vy), (vx - 1, vy - 1)),
            _ => ((vx - 1, vy - 1), (vx, vy - 1)),
        }
    };
    let tem = |vx: i32, vy: i32, d: usize| {
        let (nx, ny) = (vx + DIRS[d].0, vy + DIRS[d].1);
        if nx < 0 || ny < 0 || nx > w as i32 || ny > h as i32 {
            return false;
        }
        let (e, r) = lados(vx, vy, d);
        reg(e.0, e.1) != reg(r.0, r.1)
    };
    let vid = |x: i32, y: i32| y as usize * (w + 1) + x as usize;
    let total = (w + 1) * (h + 1);
    let mut usada = vec![0u8; total]; // bit0 = aresta para a direita, bit1 = para baixo
    let chave = |x: i32, y: i32, d: usize| match d {
        0 => (vid(x, y), 1u8),
        1 => (vid(x, y), 2),
        2 => (vid(x - 1, y), 1),
        _ => (vid(x, y - 1), 2),
    };
    let grau = |x: i32, y: i32| (0..4).filter(|&d| tem(x, y, d)).count();

    // (ponto, exato?)
    let ponto = |vx: i32, vy: i32, d: usize| -> (P, bool) {
        let (e, r) = lados(vx, vy, d);
        let meio = [vx as f64 + DIRS[d].0 as f64 * 0.5, vy as f64 + DIRS[d].1 as f64 * 0.5];
        if reg(e.0, e.1) == FORA || reg(r.0, r.1) == FORA {
            return (meio, true);
        }
        let (ie, ir) = (e.1 as usize * w + e.0 as usize, r.1 as usize * w + r.0 as usize);
        let (ca, cb) = (rot.mapa[ie] as usize, rot.mapa[ir] as usize);
        // Soma da cobertura atravessando a borda: posição média exata, se a transição couber em 4 pixels.
        let (nx, ny) = (r.0 - e.0, r.1 - e.1);
        let (ea, rd) = ((e.0 - nx, e.1 - ny), (r.0 + nx, r.1 + ny));
        if reg(ea.0, ea.1) == reg(e.0, e.1) && reg(rd.0, rd.1) == reg(r.0, r.1) {
            let k = |p: (i32, i32)| cob(p.1 as usize * w + p.0 as usize, ca, cb) as f64;
            let (k0, k1, k2, k3) = (k(ea), k(e), k(r), k(rd));
            // em contraste baixo, um degrau de 8 bits já é uma fração visível da cobertura
            let passo8 = 0.009 / crate::cores::dist(rot.paleta[ca], rot.paleta[cb]).max(0.02) as f64;
            let f = (if sujo { 0.12 } else { 0.015 } + passo8 * if rot.degrades[ca].is_some() || rot.degrades[cb].is_some() { 4.0 } else { 1.0 }).min(0.2);
            if k0 > 1.0 - f && k3 < f {
                let s = k1.clamp(0.0, 1.0) + k2.clamp(0.0, 1.0) - 1.0; // relativo à divisa dos pixels
                return ([meio[0] + nx as f64 * s, meio[1] + ny as f64 * s], true);
            }
        }
        let ta = (cob(ie, ca, cb) as f64).clamp(0.5, 1.0);
        let tb = (cob(ir, ca, cb) as f64).clamp(0.0, 0.5);
        // distância do centro do pixel esquerdo até a isolinha de 50%
        let s = if ta - tb < 1e-6 { 0.5 } else { (ta - 0.5) / (ta - tb) };
        let c = |p: (i32, i32)| [p.0 as f64 + 0.5, p.1 as f64 + 0.5];
        let (pe, pr) = (c(e), c(r));
        ([pe[0] + (pr[0] - pe[0]) * s, pe[1] + (pr[1] - pe[1]) * s], false)
    };

    let mut arcos: Vec<Arco> = vec![];
    let mut seguir = |x0: i32, y0: i32, d0: usize, usada: &mut Vec<u8>, laco: bool| {
        let (mut x, mut y, mut d) = (x0, y0, d0);
        let (e0, r0) = lados(x, y, d);
        let mut pts = vec![];
        let (mut e, mut r);
        loop {
            let (k, b) = chave(x, y, d);
            usada[k] |= b;
            pts.push(ponto(x, y, d));
            (e, r) = lados(x, y, d);
            x += DIRS[d].0;
            y += DIRS[d].1;
            if (x, y) == (x0, y0) && laco || !laco && grau(x, y) != 2 {
                break;
            }
            d = (0..4).find(|&n| n != (d + 2) % 4 && tem(x, y, n)).unwrap();
        }
        // Ponto aproximado entre dois exatos só acrescenta ruído.
        let n = pts.len();
        let mut pts: Vec<P> = (0..n)
            .filter(|&i| {
                let v = |k: usize| if laco { pts[(i + n + k - 1) % n].1 } else { (i + k).checked_sub(1).and_then(|j| pts.get(j)).is_some_and(|p| p.1) };
                pts[i].1 || !(v(0) && v(2))
            })
            .map(|i| pts[i].0)
            .collect();
        let degraus = alisar_degraus(&mut pts, laco, k);
        if !degraus && !sujo && k == 1 {
            let cor = |p: (i32, i32)| rot.paleta[rot.mapa[p.1 as usize * w + p.0 as usize] as usize];
            // borda da imagem não tem suavização a desfazer
            if reg(e0.0, e0.1) != FORA && reg(r0.0, r0.1) != FORA {
                let passo8 = 0.006 / crate::cores::dist(cor(e0), cor(r0)).max(0.02) as f64;
                degraus_finos(&mut pts, laco, (0.01 + passo8).min(0.07));
            }
        }
        if !laco {
            pts.insert(0, [x0 as f64, y0 as f64]);
            pts.push([x as f64, y as f64]);
        }
        arcos.push(Arco {
            pts,
            fechado: laco,
            degraus,
            esq: reg(e0.0, e0.1),
            dir: reg(r0.0, r0.1),
            ini: vid(x0, y0),
            fim: vid(x, y),
            pix_ini: e0,
            pix_fim: e,
            pix_dir_ini: r0,
            pix_dir_fim: r,
        });
    };
    let mut juncoes = vec![];
    for y in 0..=h as i32 {
        for x in 0..=w as i32 {
            if grau(x, y) > 2 {
                juncoes.push((x, y));
            }
        }
    }
    for &(x, y) in &juncoes {
        for d in 0..4 {
            let (k, b) = chave(x, y, d.min(3));
            if tem(x, y, d) && usada[k] & b == 0 {
                seguir(x, y, d, &mut usada, false);
            }
        }
    }
    for y in 0..=h as i32 {
        for x in 0..=w as i32 {
            for d in 0..2 {
                if tem(x, y, d) {
                    let (k, b) = chave(x, y, d);
                    if usada[k] & b == 0 {
                        seguir(x, y, d, &mut usada, true);
                    }
                }
            }
        }
    }
    refinar_juncoes(&mut arcos, &juncoes, w, h, k);

    // Encadeia arcos em laços, sempre com a região à esquerda.
    let mut saidas: std::collections::HashMap<(usize, usize), Vec<(usize, bool)>> = Default::default();
    let mut lacos: Vec<Vec<Vec<(usize, bool)>>> = regioes.iter().map(|_| vec![]).collect();
    for (i, a) in arcos.iter().enumerate() {
        for (r, inv, ini) in [(a.esq, false, a.ini), (a.dir, true, a.fim)] {
            if r == FORA {
                continue;
            }
            if a.fechado {
                lacos[r].push(vec![(i, inv)]);
            } else {
                saidas.entry((r, ini)).or_default().push((i, inv));
            }
        }
    }
    let mut feito = vec![[false; 2]; arcos.len()];
    for i in 0..arcos.len() {
        for inv in [false, true] {
            let r = if inv { arcos[i].dir } else { arcos[i].esq };
            if arcos[i].fechado || r == FORA || feito[i][inv as usize] {
                continue;
            }
            let mut laco = vec![];
            let (mut a, mut v) = (i, inv);
            while !feito[a][v as usize] {
                feito[a][v as usize] = true;
                laco.push((a, v));
                let (fim, pix) = if v { (arcos[a].ini, arcos[a].pix_dir_ini) } else { (arcos[a].fim, arcos[a].pix_fim) };
                let ops = &saidas[&(r, fim)];
                let bate = |&&(b, vb): &&(usize, bool)| (if vb { arcos[b].pix_dir_fim } else { arcos[b].pix_ini }) == pix;
                let &(b, vb) = ops
                    .iter()
                    .find(bate)
                    .or_else(|| ops.iter().find(|&&(b, vb)| !feito[b][vb as usize]))
                    .unwrap_or(&ops[0]);
                (a, v) = (b, vb);
            }
            lacos[r].push(laco);
        }
    }
    Mapa { regioes, arcos, lacos }
}

/// Borda sem suavização: todo ponto cai na divisa exata entre pixels, com desvio de até meio pixel.
/// A média ao longo do contorno devolve a linha que gerou os degraus.
fn alisar_degraus(pts: &mut Vec<P>, laco: bool, k: usize) -> bool {
    let n = pts.len();
    if n < 12 || k > 1 {
        return false;
    }
    let inteiro = |v: f64| (v - v.round()).abs() < 0.1;
    let na_grade = pts.iter().filter(|p| inteiro(p[0]) || inteiro(p[1])).count();
    let vira = pts.windows(2).filter(|w| (w[0][0] - w[1][0]).abs() > 0.1 && (w[0][1] - w[1][1]).abs() > 0.1).count();
    // retângulo alinhado também cai na grade, mas quase não tem degrau
    if na_grade * 100 < n * 93 || vira * 12 < n {
        return false;
    }
    for r in [3i64, 2] {
        let o = pts.clone();
        for i in 0..n as i64 {
            let r = if laco { r } else { r.min(i).min(n as i64 - 1 - i) };
            let mut s = [0.0; 2];
            for j in -r..=r {
                let q = o[(i + j).rem_euclid(n as i64) as usize];
                s = [s[0] + q[0], s[1] + q[1]];
            }
            pts[i as usize] = [s[0] / (2 * r + 1) as f64, s[1] / (2 * r + 1) as f64];
        }
    }
    true
}

/// Patamares com menos pixels que isso não confundem o ajuste.
const CURTO: f64 = 4.0;

/// Suavização grossa (4 amostras por pixel) faz a borda quase reta andar em saltos de 1/4 de pixel.
/// A borda real cruza o meio de cada salto: os patamares viram a linha que liga esses cruzamentos.
fn degraus_finos(pts: &mut [P], laco: bool, eps: f64) {
    let n = pts.len();
    // pontos quase todos na divisa dos pixels: imagem sem suavização, não há quarto de pixel a corrigir
    let inteiro = |v: f64| (v - v.round()).abs() < 0.02;
    if n < 12 || pts.iter().filter(|p| inteiro(p[0]) || inteiro(p[1])).count() * 10 > n * 7 {
        return;
    }
    for v in 0..2 {
        let u = 1 - v;
        if laco {
            // começa onde a borda anda depressa neste eixo, para não partir um patamar
            let Some(i) = (0..n).find(|&i| (pts[i][v] - pts[(i + 1) % n][v]).abs() > 0.5) else { continue };
            pts.rotate_left((i + 1) % n);
        }
        let mut pat: Vec<(usize, usize)> = vec![]; // [i, j]
        let mut i = 0;
        while i < n {
            let mut j = i;
            while j + 1 < n && (pts[j + 1][v] - pts[i][v]).abs() < eps && (pts[j + 1][u] - pts[j][u]).abs() > 0.5 {
                j += 1;
            }
            if j > i {
                pat.push((i, j));
            }
            i = j + 1;
        }
        // cruzamento entre patamares vizinhos: (u, v)
        let o = pts.to_vec();
        let salto = |a: (usize, usize), b: (usize, usize)| -> Option<P> {
            let (va, vb) = (o[a.0][v], o[b.0][v]);
            let sentido = (o[a.1][u] - o[a.0][u]).signum();
            if b.0 - a.1 > 2 || !(0.11..0.3).contains(&(va - vb).abs()) || sentido != (o[b.1][u] - o[b.0][u]).signum() {
                return None;
            }
            let x = if b.0 - a.1 == 2 {
                let f = ((o[a.1 + 1][v] - vb) / (va - vb)).clamp(0.0, 1.0);
                o[a.1 + 1][u] + sentido * (f - 0.5)
            } else {
                (o[a.1][u] + o[b.0][u]) * 0.5
            };
            Some([x, (va + vb) * 0.5])
        };
        let cruza: Vec<Option<P>> = pat.windows(2).map(|w| salto(w[0], w[1])).collect();
        let largura = |k: usize| (pat[k].1 - pat[k].0 + 1) as f64;
        for k in 1..pat.len().saturating_sub(1) {
            let (Some(a), Some(b)) = (cruza[k - 1], cruza[k]) else { continue };
            // patamar curto já foi bem lido; muito maior que os vizinhos é reta de verdade
            if largura(k) < CURTO || largura(k) > 6.0 * largura(k - 1).max(largura(k + 1)) || (b[0] - a[0]).abs() < 1e-6 {
                continue;
            }
            let meio = o[pat[k].0][v];
            let mut c = 0.0;
            if (a[1] - b[1]).abs() < 0.02 + eps {
                // topo da curva: parábola pelos cruzamentos de fora
                let fora = [k.checked_sub(2).and_then(|x| cruza[x]), cruza.get(k + 1).copied().flatten()];
                let cs: Vec<f64> = fora.iter().flatten().map(|t| (t[1] - a[1]) / ((t[0] - a[0]) * (t[0] - b[0]))).filter(|c| c.is_finite()).collect();
                if cs.is_empty() {
                    continue;
                }
                c = cs.iter().sum::<f64>() / cs.len() as f64;
            }
            for p in &mut pts[pat[k].0..=pat[k].1] {
                let t = (p[u] - a[0]) / (b[0] - a[0]);
                let y = a[1] + (b[1] - a[1]) * t + c * (p[u] - a[0]) * (p[u] - b[0]);
                p[v] = y.clamp(meio - 0.15, meio + 0.15);
            }
        }
        // patamar da ponta: só um cruzamento; do outro lado a borda já anda depressa e foi lida direito
        for k in 0..pat.len() {
            let (antes, depois) = (k.checked_sub(1).and_then(|j| cruza[j]), cruza.get(k).copied().flatten());
            let (c, viz, longe) = match (antes, depois) {
                (Some(c), None) => (c, k - 1, pat[k].1 + 1),
                (None, Some(c)) if pat[k].0 > 0 => (c, k + 1, pat[k].0 - 1),
                _ => continue,
            };
            let Some(&f) = o.get(longe) else { continue };
            let meio = o[pat[k].0][v];
            if largura(k) < CURTO || largura(k) > 1.3 * largura(viz) + 1.0 || (f[v] - meio) * (meio - c[1]) <= 0.0 || (f[v] - meio).abs() > 0.6 || (f[u] - c[0]).abs() < 1e-6 {
                continue;
            }
            for p in &mut pts[pat[k].0..=pat[k].1] {
                let y = c[1] + (f[v] - c[1]) * (p[u] - c[0]) / (f[u] - c[0]);
                p[v] = y.clamp(meio - 0.15, meio + 0.15);
            }
        }
        for (k, c) in cruza.iter().enumerate() {
            if let (Some(c), 2, true) = (c, pat[k + 1].0 - pat[k].1, largura(k).max(largura(k + 1)) >= CURTO) {
                pts[pat[k].1 + 1][v] = c[1];
            }
        }
    }
}

/// A junção real é onde as retas dos arcos se encontram; perto dela o serrilhado mistura três cores.
fn refinar_juncoes(arcos: &mut [Arco], juncoes: &[(i32, i32)], w: usize, h: usize, esc: usize) {
    let f = esc as f64;
    let mut em: std::collections::HashMap<usize, Vec<(usize, bool)>> = Default::default();
    for (i, a) in arcos.iter().enumerate() {
        if !a.fechado {
            em.entry(a.ini).or_default().push((i, false));
            em.entry(a.fim).or_default().push((i, true));
        }
    }
    for &(x, y) in juncoes {
        let Some(lista) = em.get(&(y as usize * (w + 1) + x as usize)) else { continue };
        let v = [x as f64, y as f64];
        let mut firmes = 0;
        // mínimos quadrados: ponto mais próximo de todas as retas
        let (mut a11, mut a12, mut a22, mut b1, mut b2) = (1e-3, 0.0, 1e-3, 1e-3 * v[0], 1e-3 * v[1]);
        for &(i, inv) in lista {
            let pts = &arcos[i].pts;
            let n = pts.len();
            let it: Vec<P> = (1..n.saturating_sub(1))
                .map(|k| if inv { pts[n - 1 - k] } else { pts[k] })
                .filter(|p| (p[0] - v[0]).hypot(p[1] - v[1]) > 1.6 * f)
                .step_by(esc)
                .take(24)
                .collect();
            if it.len() < 3 {
                continue;
            }
            // quanto mais longa a reta, mais firme a direção; para antes de ela curvar
            let (c, d) = reta(&it[..it.len().min(6)]);
            let mut r = (c, d, 1.0);
            for k in [10, 16, 24] {
                if it.len() < k {
                    break;
                }
                let (c, d) = reta(&it[..k]);
                if it[..k].iter().any(|p| (d[0] * (p[1] - c[1]) - d[1] * (p[0] - c[0])).abs() > 0.05 * f) {
                    break;
                }
                r = (c, d, (k as f64 / 6.0).powi(2));
            }
            let (c, d, peso) = r;
            firmes += (peso > 6.0) as usize;
            let nrm = [-d[1], d[0]];
            let k = nrm[0] * c[0] + nrm[1] * c[1];
            a11 += peso * nrm[0] * nrm[0];
            a12 += peso * nrm[0] * nrm[1];
            a22 += peso * nrm[1] * nrm[1];
            b1 += peso * nrm[0] * k;
            b2 += peso * nrm[1] * k;
        }
        let det = a11 * a22 - a12 * a12;
        let mut j = v;
        if det > 1e-6 {
            let c = [(b1 * a22 - b2 * a12) / det, (a11 * b2 - a12 * b1) / det];
            if (c[0] - v[0]).hypot(c[1] - v[1]) < if firmes >= 2 { 4.0 } else { 2.2 } * f {
                j = c;
            }
        }
        if x == 0 || x == w as i32 { j[0] = v[0] }
        if y == 0 || y == h as i32 { j[1] = v[1] }
        for &(i, inv) in lista {
            let pts = &mut arcos[i].pts;
            let n = pts.len();
            *(if inv { &mut pts[n - 1] } else { &mut pts[0] }) = j;
        }
    }
    // pontos colados na junção estão contaminados pela terceira cor
    for a in arcos.iter_mut().filter(|a| !a.fechado) {
        let n = a.pts.len();
        if n > 8 * esc {
            let (i, f) = (a.pts[0], a.pts[n - 1]);
            let mut k = 0;
            a.pts.retain(|p| {
                k += 1;
                k == 1 || k == n || (p[0] - i[0]).hypot(p[1] - i[1]) > 1.3 * esc as f64 && (p[0] - f[0]).hypot(p[1] - f[1]) > 1.3 * esc as f64
            });
        }
    }
}

/// Reta por mínimos quadrados totais: (centro, direção unitária no sentido dos pontos).
pub fn reta(p: &[P]) -> (P, P) {
    let n = p.len() as f64;
    let c = [p.iter().map(|q| q[0]).sum::<f64>() / n, p.iter().map(|q| q[1]).sum::<f64>() / n];
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for q in p {
        let (dx, dy) = (q[0] - c[0], q[1] - c[1]);
        xx += dx * dx;
        xy += dx * dy;
        yy += dy * dy;
    }
    let t = 0.5 * (2.0 * xy).atan2(xx - yy);
    let mut d = [t.cos(), t.sin()];
    let (a, b) = (p[0], p[p.len() - 1]);
    if d[0] * (b[0] - a[0]) + d[1] * (b[1] - a[1]) < 0.0 {
        d = [-d[0], -d[1]];
    }
    (c, d)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::cores::{Imagem, OpcoesCor, cobertura, rotular};

    #[test]
    fn borda_subpixel() {
        // retângulo preto de x=10,3 a 30, y=10 a 30 em fundo branco
        let (w, h) = (40, 40);
        let mut b = vec![];
        for y in 0..h {
            for x in 0..w {
                let dentro = (10..30).contains(&y) && (10..30).contains(&x);
                let v = if !dentro { 255 } else if x == 10 { (255.0 * 0.3) as u8 } else { 0 };
                b.extend([v, v, v, 255u8]);
            }
        }
        let img = Imagem::de_rgba(w, h, &b);
        let mut r = rotular(&img, &OpcoesCor::default());
        let pal = r.paleta.clone();
        let m = tracar(w, h, &|i, a, b| cobertura(img.px[i], pal[a], pal[b]), &mut r, 3, false, 1);
        assert_eq!(m.regioes.len(), 2);
        let a = m.arcos.iter().find(|a| a.esq != FORA && a.dir != FORA).unwrap();
        let esq = a.pts.iter().filter(|p| p[1] > 14.0 && p[1] < 26.0 && p[0] < 15.0);
        let xs: Vec<f64> = esq.map(|p| p[0]).collect();
        assert!(!xs.is_empty() && xs.iter().all(|x| (x - 10.3).abs() < 0.12), "{xs:?}");
    }
}
