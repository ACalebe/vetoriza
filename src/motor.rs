use crate::{ajuste, contorno, cores, juiz, montagem};
use cores::{Imagem, OpcoesCor};

#[derive(Clone)]
pub struct Opcoes {
    pub cor: OpcoesCor,
    pub tol: f64,
    pub cisco: usize,
    pub sem_fundo: bool,
}

impl Default for Opcoes {
    fn default() -> Self {
        Opcoes { cor: OpcoesCor::default(), tol: 0.35, cisco: 4, sem_fundo: false }
    }
}

pub struct Resultado {
    pub svg: montagem::Svg,
    pub nota: juiz::Nota,
    pub cores: usize,
}

pub fn vetorizar(img: &Imagem, op: &Opcoes) -> Result<Resultado, String> {
    let mut rot = cores::rotular(img, &op.cor);
    let fundo = op.sem_fundo.then(|| cor_da_borda(img, &rot.mapa));
    let mapa = contorno::tracar(img, &mut rot, op.cisco);
    let mut tol = vec![op.tol; mapa.arcos.len()];
    let mut formas: Vec<_> = mapa.arcos.iter().map(|a| ajuste::ajustar(&a.pts, a.fechado, op.tol)).collect();
    let cor_fundo = fundo.map(|f| rot.paleta[f]);
    let avaliar = |formas: &[ajuste::Forma]| -> Result<_, String> {
        let svg = montagem::montar(img.w, img.h, &mapa, formas, &rot.paleta, fundo);
        let nota = juiz::comparar(img, &juiz::render(&juiz::abrir(&svg.texto)?, img.w, img.h, cor_fundo));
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
                novas[i] = ajuste::ajustar(&a.pts, a.fechado, tol[i]);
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
    Ok(Resultado { svg, nota, cores: rot.paleta.len() })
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
    fn vizinhos_sem_fresta() {
        let r = volta(&format!("{C}<path fill='#06c' d='M20 20L120 20L80 180L20 180Z'/><path fill='#fc0' d='M120 20L180 20V180H80Z'/></svg>"));
        assert_eq!(r.svg.formas, 2);
        assert!(r.svg.pontos <= 8, "{}", r.svg.texto);
        let img = juiz::render(&juiz::abrir(&r.svg.texto).unwrap(), 200, 200, None);
        let pior = (40..160).flat_map(|y| (22..178).map(move |x| (x, y))).min_by(|a, b| img.px[a.1 * 200 + a.0][3].total_cmp(&img.px[b.1 * 200 + b.0][3])).unwrap();
        assert!(img.px[pior.1 * 200 + pior.0][3] > 0.97, "fresta em {pior:?}: {:?} {}", img.px[pior.1 * 200 + pior.0], r.svg.texto);
    }
}
