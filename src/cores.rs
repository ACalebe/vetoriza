//! Paleta das áreas chapadas e rótulo de cada pixel.
//! Cores ficam em RGBA pré-multiplicado (0..1), assim "transparente" é só mais uma cor.

use crate::degrade::{self, Degrade};
use std::collections::HashMap;

pub type Cor = [f32; 4];

pub struct Imagem {
    pub w: usize,
    pub h: usize,
    pub px: Vec<Cor>,
}

impl Imagem {
    pub fn de_rgba(w: usize, h: usize, bytes: &[u8]) -> Self {
        let px = bytes
            .chunks_exact(4)
            .map(|c| {
                let a = c[3] as f32 / 255.0;
                [c[0] as f32 / 255.0 * a, c[1] as f32 / 255.0 * a, c[2] as f32 / 255.0 * a, a]
            })
            .collect();
        Imagem { w, h, px }
    }
}

pub fn dist(a: Cor, b: Cor) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum::<f32>().sqrt()
}

/// Quanto de `a` existe em `p`, supondo `p` = mistura de `a` e `b`. Sem limitar a 0..1.
pub fn cobertura(p: Cor, a: Cor, b: Cor) -> f32 {
    let (mut num, mut den) = (0.0, 0.0);
    for i in 0..4 {
        let d = a[i] - b[i];
        num += (p[i] - b[i]) * d;
        den += d * d;
    }
    if den < 1e-9 { 0.5 } else { num / den }
}

fn residuo_mistura(p: Cor, a: Cor, b: Cor) -> (f32, f32) {
    let t = cobertura(p, a, b).clamp(0.0, 1.0);
    let mut m = [0.0; 4];
    for i in 0..4 {
        m[i] = b[i] + (a[i] - b[i]) * t;
    }
    (dist(p, m), t)
}

/// Formas encostadas e suavizadas uma por vez deixam o fundo `f` vazar na divisa: a parte `t` de `a`
/// cobre só o que sobrou de `b`. Devolve (resíduo, t).
fn vazamento(p: Cor, a: Cor, b: Cor, f: Cor) -> (f32, f32) {
    let em = |t: f32, k: f32| {
        // k: quanto restou por baixo; a de cima cobre t, a de baixo s
        let s = 1.0 - t;
        let (x, y) = if k > 0.5 { (t, s * s) } else { (t * t, s) };
        dist(p, std::array::from_fn(|i| a[i] * x + b[i] * y + f[i] * t * s))
    };
    let mut m = (f32::MAX, 0.0);
    for k in [0.0, 1.0] {
        let (mut t, mut passo) = (0.5f32, 0.25f32);
        let mut e = f32::MAX;
        for i in 1..10 {
            let v = em(i as f32 * 0.1, k);
            if v < e { (e, t) = (v, i as f32 * 0.1) }
        }
        passo *= 0.2;
        while passo > 0.002 {
            for c in [t - passo, t + passo] {
                let v = em(c.clamp(0.0, 1.0), k);
                if v < e { (e, t) = (v, c.clamp(0.0, 1.0)) }
            }
            passo *= 0.6;
        }
        if e < m.0 { m = (e, t) }
    }
    m
}

/// Como `residuo_mistura`, aceitando que o fundo tenha vazado entre `a` e `b`.
fn mistura_com_fundo(p: Cor, a: Cor, b: Cor, f: Option<Cor>) -> (f32, f32) {
    let m = residuo_mistura(p, a, b);
    match f {
        Some(f) if m.0 > 0.03 && dist(a, f) > 0.06 && dist(b, f) > 0.06 => {
            let v = vazamento(p, a, b, f);
            if v.0 < 0.03 && v.0 < 0.4 * m.0 { v } else { m }
        }
        _ => m,
    }
}

/// Parte de `a` em `p`, se `p` for uma divisa de `a` e `b` com o fundo vazando.
pub fn vazou(p: Cor, a: Cor, b: Cor, f: Cor) -> Option<f32> {
    if dist(a, b) < 0.06 || residuo_mistura(p, a, b).0 <= 0.03 {
        return None;
    }
    let (r, t) = mistura_com_fundo(p, a, b, Some(f));
    (r < 0.03).then_some(t)
}

pub fn cobertura_com_fundo(p: Cor, a: Cor, b: Cor, f: Option<Cor>) -> f32 {
    if f.is_some() {
        let m = residuo_mistura(p, a, b);
        if m.0 > 0.03 {
            let v = mistura_com_fundo(p, a, b, f);
            if v.0 < m.0 { return v.1 }
        }
    }
    cobertura(p, a, b)
}

/// Cor mais comum na beirada da imagem.
pub fn cor_de_fundo(img: &Imagem) -> Cor {
    let (w, h) = (img.w, img.h);
    let mut n: HashMap<[i16; 4], (usize, Cor)> = HashMap::new();
    for i in (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])) {
        n.entry(img.px[i].map(|v| (v * 64.0).round() as i16)).or_insert((0, img.px[i])).0 += 1;
    }
    n.into_iter().max_by_key(|(k, v)| (v.0, *k)).map_or([0.0; 4], |x| x.1.1)
}

#[derive(Clone, Debug)]
pub struct OpcoesCor {
    /// Distância abaixo da qual duas cores são a mesma (0 = automático: 0,07 limpa, 0,16 comprimida).
    pub juntar: f32,
    /// Limite de cores na paleta (0 = automático).
    pub max_cores: usize,
    /// Imagem com sujeira de compressão (JPG, WebP com perda).
    pub sujo: bool,
    /// Redimensionada: ondulação só junto das bordas.
    pub halo: bool,
}

impl Default for OpcoesCor {
    fn default() -> Self {
        OpcoesCor { juntar: 0.0, max_cores: 0, sujo: false, halo: false }
    }
}

#[derive(Clone, Copy, PartialEq, PartialOrd, Debug, Default)]
pub enum Sujeira {
    #[default]
    Limpa,
    /// Ondulação colada nas bordas, deixada por redimensionamento.
    Halo,
    /// Chiado de compressão, que se espalha para longe das bordas.
    Chiado,
}

pub fn sujeira(img: &Imagem) -> Sujeira {
    let (w, h) = (img.w, img.h);
    let (mut leve, mut forte, mut bordas) = (0usize, 0usize, 0usize);
    // variação suave de degradê não é chiado
    let (_, marca) = degrade::achar(img, false);
    let mut perto = vec![false; w * h];
    let mut fraco = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let dx = if x + 1 < w { dist(img.px[i], img.px[i + 1]) } else { 0.0 };
            let dy = if y + 1 < h { dist(img.px[i], img.px[i + w]) } else { 0.0 };
            if marca[i] == degrade::NENHUM && dx > 0.003 && dx < 0.04 { leve += 1 } else if dx > 0.15 { forte += 1 }
            fraco[i] = dx > 0.003;
            if dx > 0.06 || dy > 0.06 {
                bordas += 1;
                for ny in y.saturating_sub(4)..(y + 5).min(h) {
                    perto[ny * w + x.saturating_sub(4)..ny * w + (x + 5).min(w)].fill(true);
                }
            }
        }
    }
    let longe = (0..w * h).filter(|&i| fraco[i] && !perto[i] && marca[i] == degrade::NENHUM).count() as f64 / bordas.max(1) as f64;
    let razao = leve as f64 / forte.max(1) as f64;
    // Redimensionar passa do ponto: junto da borda a cor vai para o lado contrário antes de saltar.
    // Suavização comum nunca faz isso.
    let (mut saltos, mut contra) = (0usize, 0usize);
    let mut ver = |a: Cor, b: Cor, c: Cor| {
        let (d1, d2) = (dist(a, b), dist(b, c));
        if d2 > 0.15 && d1 < 0.15 {
            saltos += 1;
            let e: f32 = (0..4).map(|k| (b[k] - a[k]) * (c[k] - b[k])).sum();
            contra += (d1 > 0.008 && e < -0.5 * d1 * d2) as usize;
        }
    };
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let i = y * w + x;
            let p = |j: usize| img.px[j];
            ver(p(i - 1), p(i), p(i + 1));
            ver(p(i + 1), p(i), p(i - 1));
            ver(p(i - w), p(i), p(i + w));
            ver(p(i + w), p(i), p(i - w));
        }
    }
    let ondula = contra as f64 / saltos.max(1) as f64;
    if leve < (w + h) / 4 {
        Sujeira::Limpa
    } else if longe > 0.03 || razao > 1.5 && longe > 0.008 {
        Sujeira::Chiado
    } else if ondula > 0.25 || razao > 0.9 {
        Sujeira::Halo
    } else {
        Sujeira::Limpa
    }
}

const CROMA: f32 = 0.5;

/// Brilho pesa mais que cor: JPG guarda a cor em meia resolução, então a borda nítida está no brilho.
pub fn em_brilho(img: &Imagem) -> Imagem {
    let px = img.px.iter().map(|p| {
        let y = 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2];
        [y * 3f32.sqrt(), (p[2] - y) * CROMA, (p[0] - y) * CROMA, p[3]]
    });
    Imagem { w: img.w, h: img.h, px: px.collect() }
}

pub fn do_brilho(c: Cor) -> Cor {
    let y = c[0] / 3f32.sqrt();
    let (b, r) = (y + c[1] / CROMA, y + c[2] / CROMA);
    [r, (y - 0.299 * r - 0.114 * b) / 0.587, b, c[3]].map(|v| v.clamp(0.0, 1.0))
}

/// Mediana 3x3 por canal só onde não há borda forte: tira o chiado sem mover contornos.
pub fn limpar(img: &Imagem) -> Imagem {
    let (w, h) = (img.w, img.h);
    let mut px = img.px.clone();
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let c = img.px[y * w + x];
            let mut v = [[0f32; 9]; 4];
            let mut borda = false;
            for k in 0..9 {
                let q = img.px[(y + k / 3 - 1) * w + x + k % 3 - 1];
                borda |= dist(q, c) > 0.2;
                for i in 0..4 { v[i][k] = q[i] }
            }
            if !borda {
                for i in 0..4 {
                    v[i].sort_by(f32::total_cmp);
                    px[y * w + x][i] = v[i][4];
                }
            }
        }
    }
    Imagem { w, h, px }
}

pub struct Rotulos {
    pub paleta: Vec<Cor>,
    /// Para cada cor da paleta, o degradê que ela representa, se for um.
    pub degrades: Vec<Option<Degrade>>,
    pub largura: usize,
    pub mapa: Vec<u16>,
    /// Composição de cada pixel: (cor a, cor b, quanto de a).
    pub partes: Vec<(u16, u16, f32)>,
}

impl Rotulos {
    /// Cor do rótulo `k` no pixel `i`: num degradê ela depende do lugar.
    pub fn cor_em(&self, k: usize, i: usize) -> Cor {
        match &self.degrades[k] {
            Some(g) => g.cor((i % self.largura) as f32 + 0.5, (i / self.largura) as f32 + 0.5),
            None => self.paleta[k],
        }
    }
}

const NADA: u16 = u16::MAX;

pub fn rotular(img: &Imagem, op: &OpcoesCor) -> Rotulos {
    let (w, h) = (img.w, img.h);
    let (liso, juntar) = if op.sujo { (0.11, if op.juntar > 0.0 { op.juntar } else { 0.16 }) } else { (if op.halo { 0.07 } else { 0.045 }, if op.juntar > 0.0 { op.juntar } else if op.halo { 0.11 } else { 0.07 }) };
    let em = |x: i32, y: i32| img.px[y.clamp(0, h as i32 - 1) as usize * w + x.clamp(0, w as i32 - 1) as usize];
    // 2 = miolo chapado, 1 = estável (linha fina), 0 = transição de serrilhado
    let mut tipo = vec![0u8; w * h];
    let mut chapado = vec![false; w * h];
    let rigor = if op.sujo { 0.05 } else if op.halo { 0.03 } else { 0.012 };
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let p = em(x, y);
            let mut maior = 0f32;
            for (dx, dy) in [(1, 0), (0, 1), (1, 1), (1, -1), (-1, 0), (0, -1), (-1, -1), (-1, 1)] {
                maior = maior.max(dist(p, em(x + dx, y + dy)));
            }
            let mut t = 2;
            if maior > liso {
                t = 1;
                for (dx, dy) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
                    let (a, b) = (em(x + dx, y + dy), em(x - dx, y - dy));
                    let d = dist(a, b);
                    if d > 0.06 {
                        let (r, k) = residuo_mistura(p, a, b);
                        if r < if op.sujo { 0.10 + 0.25 * d } else { 0.05 + 0.1 * d } && k > 0.03 && k < 0.97 {
                            t = 0;
                            break;
                        }
                    }
                }
            }
            tipo[y as usize * w + x as usize] = t;
            // chapado de verdade: vizinhança inteira igual, não só parecida
            chapado[y as usize * w + x as usize] = maior < rigor;
        }
    }

    let (degrades, marca) = degrade::achar(img, op.sujo);
    let fundo = (!op.sujo).then(|| cor_de_fundo(img));

    // Histograma quantizado; miolo pesa mais que linha fina.
    let mut hist: HashMap<[i16; 4], (f64, f64, [f64; 4])> = HashMap::new();
    for (i, &p) in img.px.iter().enumerate() {
        if tipo[i] == 0 || marca[i] != degrade::NENHUM {
            continue;
        }
        let k = p.map(|v| (v * 64.0).round() as i16);
        let e = hist.entry(k).or_insert((0.0, 0.0, [0.0; 4]));
        let peso = if tipo[i] == 2 { 1.0 } else { 0.25 };
        e.0 += peso;
        if chapado[i] {
            e.1 += 1.0;
        }
        for c in 0..4 {
            e.2[c] += p[c] as f64 * peso;
        }
    }
    let mut grupos: Vec<_> = hist.into_iter().collect();
    grupos.sort_by(|a, b| b.1.0.total_cmp(&a.1.0).then(a.0.cmp(&b.0)));

    struct Item {
        semente: Cor,
        peso: f64,
        miolo: f64,
        soma: [f64; 4],
        n: f64,
    }
    let mut itens: Vec<Item> = vec![];
    for (_, (peso, miolo, soma)) in grupos {
        let c = soma.map(|s| (s / peso) as f32);
        // Tom próximo com área chapada própria é cor de verdade, mesmo em JPG.
        let raio = if (op.sujo || op.halo) && op.juntar == 0.0 && miolo > (w * h) as f64 * 0.003 { 0.055 } else { juntar };
        match itens
            .iter_mut()
            .filter(|i| dist(i.semente, c) < raio)
            .min_by(|a, b| dist(a.semente, c).total_cmp(&dist(b.semente, c)))
        {
            Some(i) => {
                i.peso += peso;
                i.miolo += miolo;
                // só a vizinhança imediata refina a média, para o serrilhado não puxar a cor
                if dist(i.semente, c) < 0.03 {
                    i.n += peso;
                    for k in 0..4 {
                        i.soma[k] += soma[k];
                    }
                }
            }
            None => itens.push(Item { semente: c, peso, miolo, soma, n: peso }),
        }
    }
    itens.sort_by(|a, b| b.peso.total_cmp(&a.peso));
    // Halo passa do ponto: a borda da letra fica mais escura que a letra. Não é cor nova.
    let passa = |c: Cor, a: Cor, b: Cor| {
        let t = cobertura(c, a, b);
        let e: Cor = std::array::from_fn(|i| b[i] + (a[i] - b[i]) * t);
        let sobra = (-t).max(t - 1.0).max(0.0);
        // canal que já estava no limite não acompanha, daí a folga maior fora do intervalo
        dist(c, e) < if sobra > 0.0 { 0.08 } else { 0.05 } && sobra < 0.17
    };
    let minimo = (w * h) as f64 * 0.00002;
    let mut paleta: Vec<Cor> = vec![];
    for it in &itens {
        if !paleta.is_empty() && (it.peso < minimo.max(3.0) || op.sujo && it.miolo < (15.0 * minimo).max(12.0)) {
            continue;
        }
        let c = it.soma.map(|v| (v / it.n) as f32);
        // Tom intermediário sem miolo de verdade é resto de serrilhado.
        if it.miolo < 0.25 * it.peso.max(1.0) || it.miolo < 6.0 {
            let mistura = (0..paleta.len()).any(|a| {
                (0..a).any(|b| {
                    let (r, t) = residuo_mistura(c, paleta[a], paleta[b]);
                    r < 0.06 && t > 0.04 && t < 0.96 || fundo.is_some() && mistura_com_fundo(c, paleta[a], paleta[b], fundo).0 < 0.03 || op.halo && passa(c, paleta[a], paleta[b])
                })
            });
            if mistura {
                continue;
            }
        }
        paleta.push(c);
        if op.max_cores > 0 && paleta.len() >= op.max_cores || paleta.len() >= 256 {
            break;
        }
    }
    if paleta.is_empty() && degrades.is_empty() {
        paleta.push(img.px[0]);
    }
    let lisas = paleta.len();
    for g in &degrades {
        paleta.push(g.cor(w as f32 / 2.0, h as f32 / 2.0));
    }
    let cor = |k: u16, i: usize| if (k as usize) < lisas { paleta[k as usize] } else { degrades[k as usize - lisas].cor((i % w) as f32 + 0.5, (i / w) as f32 + 0.5) };
    let perto = |p: Cor| {
        let mut m = (f32::MAX, 0usize);
        for (i, &c) in paleta[..lisas].iter().enumerate() {
            let d = dist(p, c);
            if d < m.0 {
                m = (d, i);
            }
        }
        m
    };
    let mut mapa = vec![NADA; w * h];
    for i in 0..w * h {
        if marca[i] != degrade::NENHUM {
            mapa[i] = lisas as u16 + marca[i];
        } else if tipo[i] > 0 && lisas > 0 {
            let (d, k) = perto(img.px[i]);
            if tipo[i] == 2 && (degrades.is_empty() || d < 2.0 * juntar) || d < juntar {
                mapa[i] = k as u16;
            }
        }
    }
    let sementes = mapa.clone();
    let mut partes: Vec<(u16, u16, f32)> = mapa.iter().map(|&c| (c, c, 1.0)).collect();
    // Serrilhado: só vale mistura de cores que existem ali perto.
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let i = y as usize * w + x as usize;
            if mapa[i] != NADA {
                continue;
            }
            let p = img.px[i];
            let mut cand: Vec<(u16, f32)> = vec![];
            for r in [1i32, 2, 3] {
                for dy in -r..=r {
                    for dx in -r..=r {
                        if dx.abs().max(dy.abs()) != r {
                            continue;
                        }
                        let (nx, ny) = (x + dx, y + dy);
                        if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                            continue;
                        }
                        let s = sementes[ny as usize * w + nx as usize];
                        if s != NADA && !cand.iter().any(|c| c.0 == s) {
                            cand.push((s, ((dx * dx + dy * dy) as f32).sqrt()));
                        }
                    }
                }
                if r >= 2 && cand.len() >= 2 {
                    break;
                }
            }
            if cand.len() < 2 {
                // linha tão fina que nunca chega à cor cheia: procura a mistura com qualquer cor da paleta
                let a = cand.first().map_or(perto(p).1 as u16, |c| c.0);
                let mut m = (f32::MAX, (a, a, 1.0));
                for b in 0..paleta.len() as u16 {
                    if b != a {
                        let (r, t) = residuo_mistura(p, cor(a, i), cor(b, i));
                        if r < m.0 { m = (r, (a, b, t)) }
                    }
                }
                partes[i] = m.1;
            }
            mapa[i] = match cand.len() {
                0 => perto(p).1 as u16,
                1 => {
                    let (d, k) = perto(p);
                    if d < 0.5 * dist(p, cor(cand[0].0, i)) { k as u16 } else { cand[0].0 }
                }
                _ => {
                    let mut m = (f32::MAX, cand[0].0);
                    for a in 0..cand.len() {
                        for b in 0..a {
                            let (ca, cb) = (cor(cand[a].0, i), cor(cand[b].0, i));
                            let (r, t) = mistura_com_fundo(p, ca, cb, fundo);
                            let custo = r + 0.01 * (cand[a].1 + cand[b].1);
                            if custo < m.0 {
                                m = (custo, if t >= 0.5 { cand[a].0 } else { cand[b].0 });
                                partes[i] = (cand[a].0, cand[b].0, t);
                            }
                        }
                    }
                    m.1
                }
            };
        }
    }
    let degrades = (0..lisas).map(|_| None).chain(degrades.iter().cloned().map(Some)).collect();
    Rotulos { paleta, degrades, largura: w, mapa, partes }
}

/// Amplia a quantidade de cada cor, e não a imagem: assim não nasce tom intermediário.
pub fn ampliar(rot: &Rotulos, w: usize, h: usize, k: usize) -> (Rotulos, Vec<Vec<f32>>) {
    use image::{ImageBuffer, Luma, imageops};
    let camadas: Vec<Vec<f32>> = (0..rot.paleta.len() as u16)
        .map(|c| {
            let v: Vec<f32> = rot.partes.iter().map(|&(a, b, t)| if a == c && b == c { 1.0 } else if a == c { t } else if b == c { 1.0 - t } else { 0.0 }).collect();
            let im: ImageBuffer<Luma<f32>, _> = ImageBuffer::from_raw(w as u32, h as u32, v).unwrap();
            imageops::resize(&im, (w * k) as u32, (h * k) as u32, imageops::FilterType::CatmullRom).into_raw()
        })
        .collect();
    let mapa = (0..w * h * k * k).map(|i| (0..camadas.len()).max_by(|&a, &b| camadas[a][i].total_cmp(&camadas[b][i])).unwrap() as u16).collect();
    (Rotulos { paleta: rot.paleta.clone(), degrades: rot.degrades.clone(), largura: rot.largura, mapa, partes: vec![] }, camadas)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn borda_preto_branco_nao_vira_cinza() {
        // metade preta, metade branca, coluna de serrilhado cinza e um quadrado cinza legítimo longe dali
        let (w, h) = (60, 40);
        let mut b = vec![];
        for y in 0..h {
            for x in 0..w {
                let v = if (45..55).contains(&x) && (10..30).contains(&y) { 128 } else if x < 20 { 0 } else if x == 20 { 128 } else { 255 };
                b.extend([v, v, v, 255u8]);
            }
        }
        let r = rotular(&Imagem::de_rgba(w, h, &b), &OpcoesCor::default());
        assert_eq!(r.paleta.len(), 3);
        let cinza = r.mapa[20 * w + 50];
        assert!((0..h).all(|y| r.mapa[y * w + 20] != cinza));
    }

    #[test]
    fn linha_fina_mantem_a_cor() {
        let (w, h) = (40, 40);
        let mut b = vec![];
        for _ in 0..h {
            for x in 0..w {
                let v = if x == 20 { 0 } else { 255 };
                b.extend([v, v, v, 255u8]);
            }
        }
        let r = rotular(&Imagem::de_rgba(w, h, &b), &OpcoesCor::default());
        assert_eq!(r.paleta.len(), 2);
        assert_ne!(r.mapa[20 * w + 20], r.mapa[20 * w + 5]);
    }
}
