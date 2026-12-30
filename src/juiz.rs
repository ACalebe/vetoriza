//! Renderiza o SVG e mede contra o original.

use crate::cores::{Cor, Imagem, dist};
use resvg::{tiny_skia, usvg};

pub struct Nota {
    /// Deslocamento médio de borda, em pixels.
    pub desvio: f64,
    /// Original sem suavização: os degraus dele contam como erro, então o corte é mais largo.
    pub degraus: bool,
    /// Manchas de erro: (x0, y0, x1, y1, pixels).
    pub manchas: Vec<(usize, usize, usize, usize, usize)>,
}

impl Nota {
    pub fn ruins(&self) -> usize { self.manchas.iter().map(|m| m.4).sum() }
    pub fn aprovado(&self) -> bool {
        if self.degraus {
            // tira de um pixel ao longo da borda é degrau; mancha gorda é erro
            return self.desvio < 0.35 && self.manchas.iter().all(|m| m.4 < 12 || (m.2 - m.0).min(m.3 - m.1) < 2 || m.4 < 2 * (m.2 - m.0).max(m.3 - m.1));
        }
        self.desvio < 0.2 && self.manchas.iter().all(|m| m.4 < 12)
    }
}

pub fn abrir(svg: &str) -> Result<usvg::Tree, String> {
    usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default()).map_err(|e| e.to_string())
}

pub fn render(t: &usvg::Tree, w: usize, h: usize, fundo: Option<Cor>) -> Imagem {
    let mut pm = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap();
    let s = t.size();
    resvg::render(t, tiny_skia::Transform::from_scale(w as f32 / s.width(), h as f32 / s.height()), &mut pm.as_mut());
    let px = pm
        .data()
        .chunks_exact(4)
        .map(|c| {
            let mut v = [0, 1, 2, 3].map(|i| c[i] as f32 / 255.0);
            if let Some(f) = fundo {
                let k = 1.0 - v[3];
                (0..4).for_each(|i| v[i] += f[i] * k);
            }
            v
        })
        .collect();
    Imagem { w, h, px }
}

/// Como `render`, com margem em volta e proporção mantida.
pub fn render_margem(t: &usvg::Tree, k: f32, margem: usize) -> Imagem {
    let s = t.size();
    let (w, h) = ((s.width() * k).ceil() as usize + 2 * margem, (s.height() * k).ceil() as usize + 2 * margem);
    let mut pm = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap();
    resvg::render(t, tiny_skia::Transform::from_scale(k, k).post_translate(margem as f32, margem as f32), &mut pm.as_mut());
    Imagem { w, h, px: pm.data().chunks_exact(4).map(|c| [0, 1, 2, 3].map(|i| c[i] as f32 / 255.0)).collect() }
}

/// `sujo`: ignora o chiado de compressão, que o vetor não deve copiar.
pub fn comparar(a: &Imagem, b: &Imagem, sujo: bool) -> Nota {
    let piso = if sujo { 0.12 } else { 0.03 };
    let (ca, cb);
    let (a, b) = if sujo { (ca, cb) = (crate::cores::em_brilho(a), crate::cores::em_brilho(b)); (&ca, &cb) } else { (a, b) };
    let (w, h) = (a.w, a.h);
    let fundo = (!sujo).then(|| crate::cores::cor_de_fundo(a));
    let (mut erro, mut borda) = (0f64, 0f64);
    let mut ruim = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut d = dist(a.px[i], b.px[i]);
            if let (true, Some(f)) = (d > piso && x > 1 && y > 1 && x + 2 < w && y + 2 < h, fundo) {
                // fio de fundo entre formas encostadas é defeito da imagem: vale só a posição da divisa
                for v in [2, 2 * w, 2 * w + 2, 2 * w - 2] {
                    let (p, q) = (b.px[i - v], b.px[i + v]);
                    if let Some(t) = crate::cores::vazou(a.px[i], p, q, f) {
                        d = d.min((t - crate::cores::cobertura(b.px[i], p, q)).abs() * dist(p, q));
                    }
                }
            }
            if d > piso {
                erro += d as f64;
            }
            ruim[i] = d > 0.45;
            let gx = if x + 1 < w { dist(a.px[i], a.px[i + 1]) } else { 0.0 };
            let gy = if y + 1 < h { dist(a.px[i], a.px[i + w]) } else { 0.0 };
            let g = gx.hypot(gy);
            if g > piso {
                borda += g as f64;
            }
        }
    }
    let mut manchas = vec![];
    let mut pilha = vec![];
    for s in 0..w * h {
        if !ruim[s] {
            continue;
        }
        ruim[s] = false;
        pilha.push(s);
        let mut m = (w, h, 0, 0, 0);
        while let Some(i) = pilha.pop() {
            let (x, y) = (i % w, i / w);
            m = (m.0.min(x), m.1.min(y), m.2.max(x), m.3.max(y), m.4 + 1);
            for ny in y.saturating_sub(1)..(y + 2).min(h) {
                for nx in x.saturating_sub(1)..(x + 2).min(w) {
                    if ruim[ny * w + nx] {
                        ruim[ny * w + nx] = false;
                        pilha.push(ny * w + nx);
                    }
                }
            }
        }
        if m.4 >= 3 {
            manchas.push(m);
        }
    }
    manchas.sort_by_key(|m| std::cmp::Reverse(m.4));
    Nota { desvio: erro / borda.max(1.0), degraus: false, manchas }
}

/// Conta nós de qualquer SVG do mesmo jeito (círculo e retângulo viram caminho no usvg).
pub fn contar_nos(t: &usvg::Tree) -> usize {
    fn grupo(g: &usvg::Group) -> usize {
        g.children()
            .iter()
            .map(|n| match n {
                usvg::Node::Group(g) => grupo(g),
                usvg::Node::Path(p) => caminho(p.data()),
                _ => 0,
            })
            .sum()
    }
    fn caminho(p: &tiny_skia::Path) -> usize {
        use tiny_skia::PathSegment::*;
        let (mut total, mut segs) = (0, 0usize);
        let (mut ini, mut fim) = ((0f32, 0f32), (0f32, 0f32));
        let mut fechar = |segs: &mut usize, ini: (f32, f32), fim: (f32, f32)| {
            if *segs > 0 {
                let volta = (ini.0 - fim.0).hypot(ini.1 - fim.1) < 1e-3;
                total += *segs + !volta as usize;
            }
            *segs = 0;
        };
        for s in p.segments() {
            let q = match s {
                MoveTo(q) => {
                    fechar(&mut segs, ini, fim);
                    ini = (q.x, q.y);
                    fim = ini;
                    continue;
                }
                LineTo(q) | QuadTo(_, q) | CubicTo(_, _, q) => q,
                Close => continue,
            };
            segs += 1;
            fim = (q.x, q.y);
        }
        fechar(&mut segs, ini, fim);
        total
    }
    grupo(t.root())
}

#[cfg(test)]
mod testes {
    use super::*;
    fn q(x: f64) -> Imagem {
        let s = format!("<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100'><rect x='{x}' y='20' width='50' height='60'/></svg>");
        render(&abrir(&s).unwrap(), 100, 100, None)
    }
    #[test]
    fn igual_da_zero_e_deslocado_da_a_medida() {
        assert_eq!(comparar(&q(20.0), &q(20.0), false).desvio, 0.0);
        let d = comparar(&q(20.0), &q(21.0), false);
        // só as laterais andaram: 120 de 220 px de contorno
        assert!((d.desvio - 120.0 / 220.0).abs() < 0.05, "{}", d.desvio);
        assert_eq!(d.manchas.len(), 2);
    }
    #[test]
    fn conta_nos() {
        let s = "<svg xmlns='http://www.w3.org/2000/svg' width='9' height='9'><path d='M1 1H5V5H1Z'/><path d='M1 1H5V5H1V1Z'/></svg>";
        assert_eq!(contar_nos(&abrir(s).unwrap()), 8);
    }
}
