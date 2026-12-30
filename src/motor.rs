use crate::{ajuste, contorno, cores, juiz, montagem};
use cores::{Imagem, OpcoesCor};

#[derive(Clone)]
pub struct Opcoes {
    pub cor: OpcoesCor,
    pub tol: f64,
    pub cisco: usize,
    pub sem_fundo: bool,
    pub sem_ampliar: bool,
    /// Força a grade ampliada (0 = decide sozinho).
    pub ampliar: usize,
}

impl Default for Opcoes {
    fn default() -> Self {
        Opcoes { cor: OpcoesCor::default(), tol: 0.0, cisco: 4, sem_fundo: false, sem_ampliar: false, ampliar: 0 }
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
    if op.ampliar > 1 {
        return passada(img, op, op.ampliar);
    }
    let pequena = img.w.max(img.h) <= 640;
    if pequena && !op.sem_ampliar && cores::sujeira(img) == cores::Sujeira::Halo {
        return passada(img, op, 4);
    }
    let a = passada(img, op, 1)?;
    if a.nota.aprovado() || !pequena || op.sem_ampliar {
        return Ok(a);
    }
    let b = passada(img, op, 4)?;
    Ok(if b.nota.aprovado() || b.nota.ruins() * 2 < a.nota.ruins() { b } else { a })
}

/// `k` > 1 traça numa grade ampliada k vezes; as coordenadas saem sempre na escala do original.
fn passada(img: &Imagem, op: &Opcoes, k: usize) -> Result<Resultado, String> {
    let mut op = op.clone();
    let nivel = cores::sujeira(img);
    op.cor.sujo |= nivel == cores::Sujeira::Chiado;
    op.cor.halo = nivel == cores::Sujeira::Halo;
    let sujo = op.cor.sujo;
    let original = img;
    let limpa;
    let img = if sujo { limpa = cores::em_brilho(&cores::limpar(img)); &limpa } else { img };
    let q: f64 = if sujo { 4.0 } else if op.cor.halo { if img.w.max(img.h) <= 640 { 2.5 } else { 1.6 } } else { 1.0 };
    if op.tol <= 0.0 {
        // imagem pequena será vista ampliada: meio pixel ali aparece mais
        let porte = (img.w.max(img.h) as f64 / 1000.0).clamp(if op.cor.halo { 0.45 } else { 0.55 }, 1.0);
        op.tol = if sujo { 0.65 } else { 0.35 } * porte;
    }
    if sujo {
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
    let tinta = cores::Rotulos { paleta: rot.paleta.clone(), degrades: rot.degrades.clone(), largura: alvo.w, mapa: vec![], partes: vec![] };
    let beira = (!sujo).then(|| cores::cor_de_fundo(alvo));
    let (gw, gh) = (alvo.w * k, alvo.h * k);
    let mut mapa = if k == 1 {
        contorno::tracar(gw, gh, &|i, a, b| cores::cobertura_com_fundo(alvo.px[i], tinta.cor_em(a, i), tinta.cor_em(b, i), beira), &mut rot, op.cisco, sujo, 1)
    } else {
        let (r, cam) = cores::ampliar(&rot, alvo.w, alvo.h, k);
        rot = r;
        contorno::tracar(gw, gh, &|i, a, b| cam[a][i] / (cam[a][i] + cam[b][i]).max(1e-6), &mut rot, op.cisco * k * k, sujo, k)
    };
    for p in mapa.arcos.iter_mut().flat_map(|a| &mut a.pts) {
        *p = [p[0] / k as f64 - m as f64, p[1] / k as f64 - m as f64];
    }
    // contorno em degraus só conhece a borda com meio pixel de incerteza
    let mut tol: Vec<f64> = mapa.arcos.iter().map(|a| if a.degraus { op.tol.max(0.6) } else { op.tol }).collect();
    let qa = |a: &contorno::Arco| if a.degraus { q.max(4.0) } else { q };
    let escala = if !op.cor.halo { 1.0 } else { (520.0 / img.w.max(img.h) as f64).clamp(1.0, 2.0) };
    let mut formas: Vec<_> = mapa.arcos.iter().zip(&tol).map(|(a, &t)| na_escala(a, t, qa(a), escala)).collect();
    let paleta: Vec<_> = rot.paleta.iter().map(|&c| if sujo { cores::do_brilho(c) } else { c }).collect();
    let mut degrades = rot.degrades.clone();
    if sujo {
        degrades.iter_mut().flatten().flat_map(|g| &mut g.paradas).for_each(|p| p.1 = cores::do_brilho(p.1));
    }
    let cor_fundo = fundo.map(|f| paleta[f]);
    let (com, todos) = mapa.arcos.iter().fold((0, 0), |s, a| (s.0 + a.degraus as usize * a.pts.len(), s.1 + a.pts.len()));
    let degraus = com * 2 > todos;
    let avaliar = |formas: &[ajuste::Forma]| -> Result<_, String> {
        let svg = montagem::montar(img.w, img.h, &mapa, formas, &paleta, &degrades, m as f64, fundo);
        let nota = juiz::comparar(original, &juiz::render(&juiz::abrir(&svg.texto)?, img.w, img.h, cor_fundo), sujo);
        let nota = juiz::Nota { degraus, ..nota };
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
            if !a.degraus && a.pts.iter().any(perto) {
                tol[i] *= 0.55;
                novas[i] = na_escala(a, tol[i], qa(a), escala);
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
    Ok(Resultado { svg, nota, cores: rot.paleta.len(), sujo, ampliada: k > 1 })
}

/// Ajusta como se a imagem fosse `e` vezes maior: as janelas de canto e de reta são em pixels.
fn na_escala(a: &contorno::Arco, tol: f64, q: f64, e: f64) -> ajuste::Forma {
    use ajuste::{Forma, Seg};
    if e == 1.0 {
        return ajuste::ajustar(&a.pts, a.fechado, tol, q);
    }
    let v = |p: [f64; 2]| [p[0] / e, p[1] / e];
    let pts: Vec<_> = a.pts.iter().map(|p| [p[0] * e, p[1] * e]).collect();
    match ajuste::ajustar(&pts, a.fechado, tol * e, q) {
        Forma::Elipse { c, rx, ry, ang } => Forma::Elipse { c: v(c), rx: rx / e, ry: ry / e, ang },
        Forma::Caminho { nos, segs, fechado } => Forma::Caminho {
            nos: nos.into_iter().map(v).collect(),
            segs: segs.into_iter().map(|s| match s { Seg::Curva(a, b) => Seg::Curva(v(a), v(b)), s => s }).collect(),
            fechado,
        },
    }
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
    fn fundo_vazando_na_divisa_nao_vira_cor() {
        // duas metades encostadas na diagonal: o renderizador deixa um fio de fundo entre elas
        let r = volta(&format!("{C}<path d='M20 20H93L121 180H20Z' fill='#0a5'/><path d='M93 20H180V180H121Z' fill='#036'/></svg>"));
        assert!(r.svg.formas == 2 && r.svg.pontos <= 9 && r.nota.aprovado(), "{} formas, {} pontos, desvio {}", r.svg.formas, r.svg.pontos, r.nota.desvio);
    }

    #[test]
    fn imagem_pequena_redimensionada_mantem_as_curvas() {
        // anel de 260 px com a ondulação típica de redimensionamento junto da borda
        let (w, r1, r2) = (260usize, 100.0f64, 60.0f64);
        let f = |d: f64| if d.abs() >= 3.0 { (d > 0.0) as u8 as f64 } else { (0.5 + d * 0.5).clamp(0.0, 1.0) + 0.06 * d.signum() * ((d.abs() - 1.0).max(0.0) * 1.6).sin() };
        let px = (0..w * w)
            .map(|i| {
                let d = ((i % w) as f64 + 0.5 - 130.0).hypot((i / w) as f64 + 0.5 - 130.0);
                let t = (f(r1 - d) * f(d - r2)).clamp(-0.1, 1.1);
                let c = |a: f64, b: f64| ((b + (a - b) * t).clamp(0.0, 1.0) * 255.0).round() as f32 / 255.0;
                [c(0.2, 0.9), c(0.3, 0.9), c(0.5, 0.9), 1.0]
            })
            .collect();
        let r = vetorizar(&Imagem { w, h: w, px }, &Opcoes::default()).unwrap();
        assert!(r.cores == 2 && r.svg.pontos <= 12, "{} cores, {} pontos", r.cores, r.svg.pontos);
    }

    #[test]
    fn curva_rasa_nao_amontoa_nos() {
        let r = volta(&format!("{C}<path d='M10 100C10 20 40 10 100 10S190 20 190 100S160 190 100 190S10 180 10 100Z' fill='#123'/></svg>"));
        assert!(r.svg.pontos <= 10 && r.nota.aprovado(), "{} pontos", r.svg.pontos);
    }

    #[test]
    fn degrade_linear_vira_gradiente_de_verdade() {
        let r = volta(&format!("{C}<linearGradient id='g' gradientUnits='userSpaceOnUse' x1='30' y1='30' x2='170' y2='170'><stop stop-color='#f06'/><stop offset='.5' stop-color='#fc0'/><stop offset='1' stop-color='#06c'/></linearGradient><circle cx='100' cy='100' r='80' fill='url(#g)'/></svg>"));
        assert!(r.svg.formas == 1 && r.svg.texto.contains("linearGradient") && r.nota.aprovado(), "{} {}", r.nota.desvio, r.svg.texto);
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
