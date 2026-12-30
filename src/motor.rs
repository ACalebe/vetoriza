use crate::{ajuste, contorno, cores, juiz, montagem};
use cores::{Imagem, OpcoesCor};

#[derive(Clone)]
pub struct Opcoes {
    pub cor: OpcoesCor,
    pub tol: f64,
    pub cisco: usize,
    pub sem_fundo: bool,
    pub sem_ampliar: bool,
}

impl Default for Opcoes {
    fn default() -> Self {
        Opcoes { cor: OpcoesCor::default(), tol: 0.35, cisco: 4, sem_fundo: false, sem_ampliar: false }
    }
}

pub struct Resultado {
    pub svg: montagem::Svg,
    pub nota: juiz::Nota,
    pub cores: usize,
    pub sujo: bool,
    pub ampliada: bool,
}

/// Tenta direto; se reprovar e a imagem for pequena, amplia e tenta de novo. Fica com o melhor.
pub fn vetorizar(img: &Imagem, op: &Opcoes) -> Result<Resultado, String> {
    let a = passada(img, op)?;
    if a.nota.aprovado() || img.w.max(img.h) > 640 || op.sem_ampliar {
        return Ok(a);
    }
    let b = ampliada(img, op, 4)?;
    Ok(if b.nota.aprovado() || b.nota.ruins() * 2 < a.nota.ruins() { b } else { a })
}

fn ampliada(img: &Imagem, op: &Opcoes, k: usize) -> Result<Resultado, String> {
    let cru: Vec<f32> = img.px.iter().flatten().copied().collect();
    let buf = image::Rgba32FImage::from_raw(img.w as u32, img.h as u32, cru).ok_or("imagem inválida")?;
    let g = image::imageops::resize(&buf, (img.w * k) as u32, (img.h * k) as u32, image::imageops::FilterType::Lanczos3);
    let px = g.pixels().map(|p| p.0.map(|v| v.clamp(0.0, 1.0))).collect();
    let grande = Imagem { w: img.w * k, h: img.h * k, px };
    let mut op = op.clone();
    op.cor.sujo = true;
    op.tol = 0.35 * k as f64;
    op.cisco = 3 * k * k;
    let mut r = passada(&grande, &op)?;
    // mesmo tamanho do original; as coordenadas internas ficam na escala ampliada
    let de = format!("width=\"{}\" height=\"{}\" viewBox", grande.w, grande.h);
    let para = format!("width=\"{}\" height=\"{}\" viewBox", img.w, img.h);
    r.svg.texto = r.svg.texto.replacen(&de, &para, 1);
    let fundo = op.sem_fundo.then(|| img.px[0]);
    r.nota = juiz::comparar(img, &juiz::render(&juiz::abrir(&r.svg.texto)?, img.w, img.h, fundo), cores::esta_sujo(img));
    r.ampliada = true;
    Ok(r)
}

fn passada(img: &Imagem, op: &Opcoes) -> Result<Resultado, String> {
    let mut op = op.clone();
    op.cor.sujo |= cores::esta_sujo(img);
    let sujo = op.cor.sujo;
    let original = img;
    let limpa;
    let img = if sujo { limpa = cores::em_brilho(&cores::limpar(img)); &limpa } else { img };
    let q = if sujo { 4.0 } else { 1.0 };
    if sujo {
        op.tol = op.tol.max(0.65);
        op.cisco = op.cisco.max(16);
    }
    let rot = cores::rotular(img, &op.cor);
    let fundo = op.sem_fundo.then(|| cor_da_borda(img, &rot.mapa));
    // Fundo transparente: margem para a forma cortada rente ter borda de verdade em todos os lados.
    let (w, h) = (img.w, img.h);
    let na_borda = (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1]));
    let vazado = na_borda.map(|i| img.px[i][3]).any(|a| a < 0.98);
    let m = if vazado { 4 } else { 0 };
    let com_margem;
    let (alvo, mut rot) = if vazado {
        let mut px = vec![[0.0; 4]; (w + 2 * m) * (h + 2 * m)];
        for y in 0..h {
            let d = (y + m) * (w + 2 * m) + m;
            px[d..d + w].copy_from_slice(&img.px[y * w..(y + 1) * w]);
        }
        com_margem = Imagem { w: w + 2 * m, h: h + 2 * m, px };
        let rot = cores::rotular(&com_margem, &op.cor);
        (&com_margem, rot)
    } else {
        (img, rot)
    };
    let fundo = if vazado { fundo.map(|_| cor_da_borda(alvo, &rot.mapa)) } else { fundo };
    let mut mapa = contorno::tracar(alvo, &mut rot, op.cisco, sujo);
    for p in mapa.arcos.iter_mut().flat_map(|a| &mut a.pts) {
        *p = [p[0] - m as f64, p[1] - m as f64];
    }
    let mut tol = vec![op.tol; mapa.arcos.len()];
    let mut formas: Vec<_> = mapa.arcos.iter().map(|a| ajuste::ajustar(&a.pts, a.fechado, op.tol, q)).collect();
    let paleta: Vec<_> = rot.paleta.iter().map(|&c| if sujo { cores::do_brilho(c) } else { c }).collect();
    let cor_fundo = fundo.map(|f| paleta[f]);
    let avaliar = |formas: &[ajuste::Forma]| -> Result<_, String> {
        let svg = montagem::montar(img.w, img.h, &mapa, formas, &paleta, fundo);
        let nota = juiz::comparar(original, &juiz::render(&juiz::abrir(&svg.texto)?, img.w, img.h, cor_fundo), sujo);
        Ok((svg, nota))
    };
    let (mut svg, mut nota) = avaliar(&formas)?;
    // Refaz com mais rigor só os arcos que passam por manchas de erro.
    for _ in 0..2 {
        if nota.manchas.is_empty() {
            break;
        }
        let mut novas = formas.clone();
        let mut mexeu = false;
        for (i, a) in mapa.arcos.iter().enumerate() {
            let perto = |p: &[f64; 2]| {
                nota.manchas.iter().take(200).any(|m| {
                    p[0] > m.0 as f64 - 1.5 && p[0] < m.2 as f64 + 2.5 && p[1] > m.1 as f64 - 1.5 && p[1] < m.3 as f64 + 2.5
                })
            };
            if a.pts.iter().any(perto) {
                tol[i] *= 0.55;
                novas[i] = ajuste::ajustar(&a.pts, a.fechado, tol[i], q);
                mexeu = true;
            }
        }
        if !mexeu {
            break;
        }
        let (s, n) = avaliar(&novas)?;
        if n.ruins() < nota.ruins() {
            (svg, nota, formas) = (s, n, novas);
        }
    }
    Ok(Resultado { svg, nota, cores: rot.paleta.len(), sujo, ampliada: false })
}

fn cor_da_borda(img: &Imagem, mapa: &[u16]) -> usize {
    let (w, h) = (img.w, img.h);
    let mut c = std::collections::BTreeMap::new();
    for i in (0..w).flat_map(|x| [x, (h - 1) * w + x]).chain((0..h).flat_map(|y| [y * w, y * w + w - 1])) {
        *c.entry(mapa[i]).or_insert(0usize) += 1;
    }
    c.into_iter().max_by_key(|e| e.1).unwrap().0 as usize
}

#[cfg(test)]
mod testes {
    use super::*;

    fn volta(svg: &str) -> Resultado {
        let img = juiz::render(&juiz::abrir(svg).unwrap(), 200, 200, None);
        vetorizar(&img, &Opcoes::default()).unwrap()
    }
    const C: &str = "<svg xmlns='http://www.w3.org/2000/svg' width='200' height='200'>";

    #[test]
    fn anel_transparente_recorta_e_opaco_nao() {
        let r = volta(&format!("{C}<path fill-rule='evenodd' d='M20 20H180V180H20ZM60 60H140V140H60Z'/></svg>"));
        assert_eq!((r.svg.formas, r.svg.pontos), (1, 8), "{}", r.svg.texto);
        let r = volta(&format!("{C}<path d='M20 20H180V180H20Z'/><circle cx='100' cy='100' r='40' fill='#f00'/></svg>"));
        assert_eq!((r.svg.formas, r.svg.pontos), (2, 8), "{}", r.svg.texto);
        assert!(r.svg.texto.contains("<circle") && r.nota.aprovado());
    }

    #[test]
    fn triangulo_rente_a_borda_tem_tres_nos() {
        let r = volta(&format!("{C}<path d='M100 13.4L200 186.6H0Z'/></svg>"));
        assert_eq!(r.svg.pontos, 3, "{}", r.svg.texto);
    }

    #[test]
    fn linha_de_um_pixel_em_imagem_pequena_sobrevive() {
        let s = format!("{C}<circle cx='100' cy='100' r='70' fill='#6cd' stroke='#000' stroke-width='1.2'/></svg>");
        let img = juiz::render(&juiz::abrir(&s).unwrap(), 200, 200, None);
        let r = vetorizar(&img, &Opcoes::default()).unwrap();
// limite conhecido: linha de ~1 px sobrevive sem sumir, mas ainda gasta muitos pontos
        assert!(r.nota.desvio < 0.25, "{} pontos, {} px", r.svg.pontos, r.nota.desvio);
    }

    #[test]
    fn vizinhos_sem_fresta() {
        let r = volta(&format!("{C}<path fill='#06c' d='M20 20L120 20L80 180L20 180Z'/><path fill='#fc0' d='M120 20L180 20V180H80Z'/></svg>"));
        assert_eq!(r.svg.formas, 2);
        assert!(r.svg.pontos <= 8, "{}", r.svg.texto);
        let img = juiz::render(&juiz::abrir(&r.svg.texto).unwrap(), 200, 200, None);
        let pior = (40..160).flat_map(|y| (22..178).map(move |x| (x, y))).min_by(|a, b| img.px[a.1 * 200 + a.0][3].total_cmp(&img.px[b.1 * 200 + b.0][3])).unwrap();
        assert!(img.px[pior.1 * 200 + pior.0][3] > 0.97, "fresta em {pior:?}: {:?} {}", img.px[pior.1 * 200 + pior.0], r.svg.texto);
    }
}
