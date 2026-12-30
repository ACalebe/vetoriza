//! Regiões + formas -> SVG. Pinta de trás para a frente; o que fica coberto não é recortado.

use crate::ajuste::{Forma, Seg};
use crate::contorno::{FORA, Mapa, P};
use crate::cores::Cor;
use crate::degrade::Degrade;
use std::fmt::Write;

pub struct Svg {
    pub texto: String,
    pub pontos: usize,
    pub formas: usize,
    pub esqueleto: String,
}

struct No {
    p: P,
    seg: Seg, // segmento que sai deste nó
}

enum Laco {
    Nos(Vec<No>),
    Elipse(P, f64, f64, f64),
}

fn n(v: f64) -> String {
    let s = format!("{:.2}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

fn area(p: impl Iterator<Item = P>) -> f64 {
    let v: Vec<P> = p.collect();
    (0..v.len()).map(|i| { let (a, b) = (v[i], v[(i + 1) % v.len()]); a[0] * b[1] - a[1] * b[0] }).sum::<f64>() * 0.5
}

/// Empurra o arco para baixo do vizinho pintado depois, sem criar nós.
/// `pontas`: deslocamento das extremidades quando elas podem deslizar pela borda do vizinho.
fn sangrar(nos: &mut [P], segs: &mut [Seg], fechado: bool, para_dir: bool, pontas: [Option<P>; 2]) {
    let k = if para_dir { 0.8 } else { -0.8 };
    let orig = nos.to_vec();
    let nn = orig.len();
    let normal = |a: P, b: P| {
        let d = [b[0] - a[0], b[1] - a[1]];
        let c = d[0].hypot(d[1]).max(1e-9);
        [-d[1] / c * k, d[0] / c * k]
    };
    let m = segs.len();
    let ns: Vec<P> = (0..m).map(|i| normal(orig[i], orig[(i + 1) % nn])).collect();
    let desl: Vec<Option<P>> = (0..nn)
        .map(|i| {
            if !fechado && i == 0 {
                return pontas[0];
            }
            if !fechado && i == nn - 1 {
                return pontas[1];
            }
            let (a, b) = (ns[(i + m - 1) % m], ns[i % m]);
            Some([(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5])
        })
        .collect();
    for i in 0..nn {
        let d = desl[i].unwrap_or([0.0; 2]);
        nos[i] = [orig[i][0] + d[0], orig[i][1] + d[1]];
    }
    for i in 0..m {
        let (a, b) = (orig[i], orig[(i + 1) % nn]);
        let (da, db) = (desl[i], desl[(i + 1) % nn]);
        let v = ns[i];
        let (c1, c2) = match segs[i] {
            Seg::Curva(c1, c2) => (c1, c2),
            Seg::Reta => {
                // reta deslocada continua reta; só ponta presa pede uma leve barriga
                if da.is_some() && db.is_some() || (b[0] - a[0]).hypot(b[1] - a[1]) < 2.5 {
                    continue;
                }
                let l = |t: f64| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
                (l(1.0 / 3.0), l(2.0 / 3.0))
            }
        };
        // com a ponta presa, a alça vai mais fundo para a sobra não sumir perto dela
        let e = |d: Option<P>| d.unwrap_or([v[0] * 1.6, v[1] * 1.6]);
        let (da, db) = (e(da), e(db));
        segs[i] = Seg::Curva([c1[0] + da[0], c1[1] + da[1]], [c2[0] + db[0], c2[1] + db[1]]);
    }
}

/// Direção em que o arco sai de uma das pontas.
fn saida(f: &Forma, no_fim: bool) -> P {
    let Forma::Caminho { nos, segs, .. } = f else { return [0.0; 2] };
    let (a, b) = if no_fim {
        (nos[nos.len() - 1], match segs[segs.len() - 1] { Seg::Curva(_, c) => c, _ => nos[nos.len() - 2] })
    } else {
        (nos[0], match segs[0] { Seg::Curva(c, _) => c, _ => nos[1] })
    };
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = d[0].hypot(d[1]).max(1e-9);
    [d[0] / l, d[1] / l]
}

fn dados(l: &Laco, d: &mut String) {
    match l {
        Laco::Elipse(c, rx, ry, ang) => {
            let (s, co) = ang.sin_cos();
            let (a, b) = ([c[0] - rx * co, c[1] - rx * s], [c[0] + rx * co, c[1] + rx * s]);
            // raio um fio menor que a corda: o SVG o amplia até caber e o centro não sai do lugar
            let (rx, ry, g) = (n(*rx - 0.01), n(*ry - 0.01), n(ang.to_degrees()));
            write!(d, "M{} {}A{rx} {ry} {g} 0 1 {} {}A{rx} {ry} {g} 0 1 {} {}Z", n(a[0]), n(a[1]), n(b[0]), n(b[1]), n(a[0]), n(a[1])).unwrap();
        }
        Laco::Nos(v) => {
            write!(d, "M{} {}", n(v[0].p[0]), n(v[0].p[1])).unwrap();
            for i in 0..v.len() {
                let (a, b) = (v[i].p, v[(i + 1) % v.len()].p);
                match v[i].seg {
                    Seg::Reta if i == v.len() - 1 => {}
                    Seg::Reta if n(a[1]) == n(b[1]) => write!(d, "H{}", n(b[0])).unwrap(),
                    Seg::Reta if n(a[0]) == n(b[0]) => write!(d, "V{}", n(b[1])).unwrap(),
                    Seg::Reta => write!(d, "L{} {}", n(b[0]), n(b[1])).unwrap(),
                    Seg::Curva(p, q) => write!(d, "C{} {} {} {} {} {}", n(p[0]), n(p[1]), n(q[0]), n(q[1]), n(b[0]), n(b[1])).unwrap(),
                }
            }
            d.push('Z');
        }
    }
}

pub fn montar(w: usize, h: usize, m: &Mapa, formas: &[Forma], paleta: &[Cor], degrades: &[Option<Degrade>], margem: f64, fundo: Option<usize>) -> Svg {
    let nr = m.regioes.len();
    let alfa = |r: usize| if Some(m.regioes[r].cor) == fundo { 0.0 } else {
        let k = m.regioes[r].cor;
        degrades[k].as_ref().map_or(paleta[k][3], |g| g.paradas.iter().map(|p| p.1[3]).fold(1.0, f32::min))
    };
    let mut viz: Vec<Vec<usize>> = vec![vec![]; nr];
    for a in &m.arcos {
        if a.esq != FORA && a.dir != FORA {
            viz[a.esq].push(a.dir);
            viz[a.dir].push(a.esq);
        }
    }
    let area_laco = |l: &Vec<(usize, bool)>| {
        area(l.iter().flat_map(|&(a, inv)| {
            let p = &m.arcos[a].pts;
            (0..p.len()).map(move |i| if inv { p[p.len() - 1 - i] } else { p[i] })
        }))
    };
    // (região, laço externo, área externa)
    let mut ordem: Vec<(usize, usize, f64)> = (0..nr)
        .filter(|&r| alfa(r) > 0.02)
        .map(|r| {
            let (i, a) = m.lacos[r].iter().enumerate().map(|(i, l)| (i, area_laco(l).abs())).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
            (r, i, a)
        })
        .collect();
    ordem.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut posto = vec![usize::MAX; nr];
    for (i, o) in ordem.iter().enumerate() {
        posto[o.0] = i;
    }

    let mut em: std::collections::HashMap<usize, Vec<(usize, bool)>> = Default::default();
    for (i, a) in m.arcos.iter().enumerate().filter(|x| !x.1.fechado) {
        em.entry(a.ini).or_default().push((i, false));
        em.entry(a.fim).or_default().push((i, true));
    }
    // Junção em T: a borda da região de baixo segue reta na do vizinho, então a ponta pode deslizar por ela.
    let deslize = |a: usize, no_fim: bool, r: usize| -> Option<P> {
        let v = &em[&if no_fim { m.arcos[a].fim } else { m.arcos[a].ini }];
        if v.len() != 3 {
            return None;
        }
        let (mut meu, mut dele) = (None, None);
        for &(b, f) in v.iter().filter(|x| **x != (a, no_fim)) {
            let d = saida(&formas[b], f);
            if m.arcos[b].esq == r || m.arcos[b].dir == r { meu = Some(d) } else { dele = Some(d) }
        }
        let (b, c, d) = (meu?, dele?, saida(&formas[a], no_fim));
        let seno = (b[0] * d[1] - b[1] * d[0]).abs();
        let reto = (b[0] * c[1] - b[1] * c[0]).abs() < 0.12 && b[0] * c[0] + b[1] * c[1] < 0.0;
        (reto && seno > 0.3).then(|| [c[0] * 0.8 / seno, c[1] * 0.8 / seno])
    };

    let mut defs = String::new();
    let mut corpo = String::new();
    let mut guia = String::new();
    let (mut pontos, mut qtd) = (0, 0);
    let mut marca = vec![usize::MAX; nr];
    let mut rodada = 0;
    let raio = (w.max(h) as f64 / 260.0).max(0.5);
    for &(r, externo, _) in &ordem {
        let mut lacos: Vec<Laco> = vec![];
        for (li, laco) in m.lacos[r].iter().enumerate() {
            if li != externo {
                // buraco todo coberto por cor opaca não precisa de recorte
                rodada += 1;
                marca[r] = rodada;
                let mut pilha: Vec<usize> = laco.iter().map(|&(a, inv)| if inv { m.arcos[a].esq } else { m.arcos[a].dir }).collect();
                let mut opaco = true;
                while let Some(v) = pilha.pop() {
                    if v == FORA || alfa(v) < 0.99 {
                        opaco = false;
                        break;
                    }
                    if marca[v] != rodada {
                        marca[v] = rodada;
                        pilha.extend(viz[v].iter().filter(|&&x| marca[x] != rodada));
                    }
                }
                if opaco {
                    continue;
                }
            }
            let mut nos: Vec<No> = vec![];
            let mut elipse = None;
            let mut ponta: Option<P> = None; // fim deslocado do arco anterior
            let mut primeira = None;
            for &(a, inv) in laco {
                let arco = &m.arcos[a];
                let outro = if inv { arco.esq } else { arco.dir };
                let baixo = outro != FORA && alfa(outro) >= 0.99 && posto[outro] > posto[r];
                match &formas[a] {
                    Forma::Elipse { c, rx, ry, ang } => elipse = Some(Laco::Elipse(*c, *rx, *ry, *ang)),
                    Forma::Caminho { nos: p, segs, fechado } => {
                        let (mut p, mut s) = (p.clone(), segs.clone());
                        let mut mov = [None; 2];
                        if baixo {
                            if !*fechado {
                                mov = [deslize(a, false, r), deslize(a, true, r)];
                            }
                            sangrar(&mut p, &mut s, *fechado, !inv, mov);
                        }
                        if inv {
                            p.reverse();
                            s.reverse();
                            if *fechado {
                                // o segmento de fechamento continua sendo o último
                                s.rotate_left(1);
                            }
                            for g in &mut s {
                                if let Seg::Curva(a, b) = g {
                                    std::mem::swap(a, b);
                                }
                            }
                        }
                        if inv {
                            mov.reverse();
                        }
                        if let (None, Some(q)) = (mov[0], ponta) {
                            p[0] = q;
                        }
                        if nos.is_empty() {
                            primeira = Some(mov[0].is_some());
                        }
                        ponta = mov[1].map(|_| p[p.len() - 1]);
                        nos.extend(s.iter().enumerate().map(|(i, &seg)| No { p: p[i], seg }));
                    }
                }
            }
            if let Some(e) = elipse {
                lacos.push(e);
                continue;
            }
            if let (Some(false), Some(q)) = (primeira, ponta) {
                nos[0].p = q;
            }
            // nó no meio de uma reta não serve para nada
            let mut i = 0;
            while nos.len() > 3 && i < nos.len() {
                let k = nos.len();
                let (a, b, c) = (nos[(i + k - 1) % k].p, nos[i].p, nos[(i + 1) % k].p);
                let d = [c[0] - a[0], c[1] - a[1]];
                let l = d[0].hypot(d[1]);
                let fora = (d[0] * (b[1] - a[1]) - d[1] * (b[0] - a[0])).abs() / l.max(1e-9);
                let entre = (b[0] - a[0]) * d[0] + (b[1] - a[1]) * d[1];
                if matches!((nos[(i + k - 1) % k].seg, nos[i].seg), (Seg::Reta, Seg::Reta)) && fora < 0.1 && entre > 0.0 && entre < l * l {
                    nos.remove(i);
                } else {
                    i += 1;
                }
            }
            if nos.len() >= 2 {
                lacos.push(Laco::Nos(nos));
            }
        }
        if lacos.is_empty() {
            continue;
        }
        let c = paleta[m.regioes[r].cor];
        let hexa = |c: Cor| {
            let v = |i: usize| (c[i] / c[3].max(1e-3) * 255.0).round().clamp(0.0, 255.0) as u8;
            format!("#{:02x}{:02x}{:02x}", v(0), v(1), v(2))
        };
        let mut tinta = format!("fill=\"{}\"", hexa(c));
        if let Some(g) = &degrades[m.regioes[r].cor] {
            let perto = m.arcos[m.lacos[r][externo][0].0].pts[0];
            let e = g.eixo(perto, margem);
            defs += &format!("<linearGradient id=\"d{qtd}\" gradientUnits=\"userSpaceOnUse\" x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\">", n(e[0]), n(e[1]), n(e[2]), n(e[3]));
            for (t, c) in &g.paradas {
                defs += &format!("<stop offset=\"{}\" stop-color=\"{}\"", (t * 1000.0).round() / 1000.0, hexa(*c));
                if c[3] < 0.99 {
                    defs += &format!(" stop-opacity=\"{}\"", n(c[3] as f64));
                }
                defs += "/>";
            }
            defs += "</linearGradient>\n";
            tinta = format!("fill=\"url(#d{qtd})\"");
        } else if c[3] < 0.99 {
            write!(tinta, " fill-opacity=\"{}\"", n(c[3] as f64)).unwrap();
        }
        let mut d = String::new();
        for l in &lacos {
            dados(l, &mut d);
        }
        let ret = |v: &Vec<No>| {
            v.len() == 4 && v.iter().all(|x| matches!(x.seg, Seg::Reta))
                && (0..4).all(|i| { let (a, b) = (v[i].p, v[(i + 1) % 4].p); let k = i % 2; let q = (n(v[0].p[1]) == n(v[1].p[1])) as usize; let e = if q == 1 { 1 - k } else { k }; n(a[e]) == n(b[e]) })
        };
        match &lacos[..] {
            [Laco::Elipse(c, rx, ry, _)] if n(*rx) == n(*ry) => writeln!(corpo, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" {tinta}/>", n(c[0]), n(c[1]), n(*rx)).unwrap(),
            [Laco::Elipse(c, rx, ry, a)] if *a == 0.0 => writeln!(corpo, "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" {tinta}/>", n(c[0]), n(c[1]), n(*rx), n(*ry)).unwrap(),
            [Laco::Nos(v)] if ret(v) => {
                let (a, b) = (v[0].p, v[2].p);
                let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
                writeln!(corpo, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" {tinta}/>", n(x), n(y), n((a[0] - b[0]).abs()), n((a[1] - b[1]).abs())).unwrap()
            }
            _ => writeln!(corpo, "<path d=\"{d}\" {tinta}/>").unwrap(),
        }
        qtd += 1;
        write!(guia, "<path d=\"{d}\"/>").unwrap();
        for l in &lacos {
            let ps: Vec<P> = match l {
                Laco::Elipse(c, rx, ry, g) => {
                    let (s, co) = g.sin_cos();
                    vec![[c[0] + rx * co, c[1] + rx * s], [c[0] - rx * co, c[1] - rx * s], [c[0] - ry * s, c[1] + ry * co], [c[0] + ry * s, c[1] - ry * co]]
                }
                Laco::Nos(v) => v.iter().map(|x| x.p).collect(),
            };
            pontos += ps.len();
            for p in ps {
                write!(guia, "<rect x=\"{}\" y=\"{}\" width=\"{2}\" height=\"{2}\"/>", n(p[0] - raio), n(p[1] - raio), n(2.0 * raio)).unwrap();
            }
        }
    }
    let cab = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"");
    // `fill-rule` porque o sentido dos recortes não importa assim
    Svg {
        texto: format!("{cab} fill-rule=\"evenodd\">\n{}{corpo}</svg>\n", if defs.is_empty() { String::new() } else { format!("<defs>\n{defs}</defs>\n") }),
        pontos,
        formas: qtd,
        esqueleto: format!("{cab} fill=\"#fff\" stroke=\"#1677ff\" stroke-width=\"{}\">{guia}</svg>\n", n(raio * 0.4)),
    }
}
