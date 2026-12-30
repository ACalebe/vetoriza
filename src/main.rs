mod ajuste;
mod contorno;
mod cores;
mod degrade;
mod juiz;
mod montagem;
mod motor;
mod relatorio;

use cores::Imagem;
use motor::{Opcoes, vetorizar};
use rayon::prelude::*;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Instant;

const AJUDA: &str = "vetoriza: logos e ícones em SVG, com poucos pontos

  vetoriza <pasta ou imagens...> [-o saida] [opções]
  vetoriza julgar <original> <vetor.svg>
  vetoriza png <vetor.svg> <saida.png> [--lado N]
  vetoriza gabarito <pasta de svgs> [-o saida] [--lado 1000] [--max N] [--fatia i/n] [--degrade] [--estrago jpg|zap|print|peq|gif|fino]

Opções:
  --sem-fundo      a cor de fundo vira transparente
  --cores N        no máximo N cores
  --juntar X       distância para tratar duas cores como uma (padrão 0.07; 0.16 em JPG)
  --tolerancia X   folga da curva em px (padrão 0.35; 0.65 em JPG; maior = menos pontos)
  --cisco N        ignora manchas menores que N px (padrão 4)
  --ampliar K      traça numa grade K vezes maior (2 a 4; ajuda linha fina)
  --sem-ampliar    não tenta de novo com a imagem ampliada
  --nucleos N      imagens em paralelo (padrão: todos)";

fn main() {
    if let Err(e) = rodar() {
        eprintln!("erro: {e}");
        std::process::exit(1);
    }
}

fn abrir_imagem(p: &Path) -> Result<Imagem, String> {
    let i = image::ImageReader::open(p).and_then(|r| r.with_guessed_format()).map_err(|e| e.to_string())?.decode().map_err(|e| e.to_string())?.to_rgba8();
    Ok(Imagem::de_rgba(i.width() as usize, i.height() as usize, i.as_raw()))
}

fn rodar() -> Result<(), String> {
    let mut op = Opcoes::default();
    let (mut livres, mut saida, mut lado, mut max, mut fatia) = (vec![], PathBuf::from("vetores"), 1000usize, usize::MAX, (0usize, 1usize));
    let mut lado_dado = false;
    let mut estrago = String::new();
    let mut degrade = false;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut v = || it.next().ok_or(format!("{a} precisa de um valor"));
        fn num<T: std::str::FromStr>(s: String) -> Result<T, String> { s.parse().map_err(|_| format!("valor inválido: {s}")) }
        match a.as_str() {
            "-h" | "--help" => { println!("{AJUDA}"); return Ok(()); }
            "-o" => saida = v()?.into(),
            "--sem-fundo" => op.sem_fundo = true,
            "--degrade" => degrade = true,
            "--estrago" => estrago = v()?,
            "--ampliar" => op.ampliar = num(v()?)?,
            "--sem-ampliar" => op.sem_ampliar = true,
            "--cores" => op.cor.max_cores = num(v()?)?,
            "--juntar" => op.cor.juntar = num(v()?)?,
            "--tolerancia" => op.tol = num(v()?)?,
            "--cisco" => op.cisco = num(v()?)?,
            "--lado" => { lado = num(v()?)?; lado_dado = true; }
            "--max" => max = num(v()?)?,
            "--fatia" => { let s = v()?; let (a, b) = s.split_once('/').ok_or("use i/n")?; fatia = (num(a.into())?, num(b.into())?); }
            "--nucleos" => rayon::ThreadPoolBuilder::new().num_threads(num(v()?)?).build_global().map_err(|e| e.to_string())?,
            _ if a.starts_with('-') => return Err(format!("opção desconhecida: {a}\n\n{AJUDA}")),
            _ => livres.push(a.clone()),
        }
    }
    match livres.first().map(|s| s.as_str()) {
        None => { println!("{AJUDA}"); Ok(()) }
        Some("julgar") if livres.len() == 3 => julgar(Path::new(&livres[1]), Path::new(&livres[2])),
        Some("png") if livres.len() == 3 => {
            let t = juiz::abrir(&std::fs::read_to_string(&livres[1]).map_err(|e| e.to_string())?)?;
            let z = t.size();
            let k = if lado_dado { lado as f32 / z.width().max(z.height()) } else { 1.0 };
            let i = juiz::render_margem(&t, k, 0);
            let b: Vec<u8> = i.px.iter().flat_map(|p| { let a = p[3].max(1e-6); [p[0] / a, p[1] / a, p[2] / a, p[3]].map(|v| (v * 255.0).round().min(255.0) as u8) }).collect();
            image::save_buffer(&livres[2], &b, i.w as u32, i.h as u32, image::ColorType::Rgba8).map_err(|e| e.to_string())
        }
        Some("gabarito") if livres.len() == 2 => gabarito(Path::new(&livres[1]), &saida, lado, max, fatia, &estrago, degrade, &op),
        _ => lote(&livres, &saida, &op),
    }
}

fn lote(entradas: &[String], saida: &Path, op: &Opcoes) -> Result<(), String> {
    let imagem = |p: &Path| p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["png", "jpg", "jpeg", "webp"].contains(&e.to_lowercase().as_str()));
    let mut arqs = vec![];
    for e in entradas {
        let p = PathBuf::from(e);
        if p.is_dir() {
            arqs.extend(std::fs::read_dir(&p).map_err(|e| e.to_string())?.flatten().map(|x| x.path()).filter(|x| imagem(x)));
        } else if p.is_file() {
            arqs.push(p);
        } else {
            return Err(format!("não encontrei {e}"));
        }
    }
    if arqs.is_empty() {
        return Err("nenhuma imagem PNG, JPG ou WebP".into());
    }
    arqs.sort();
    arqs.dedup();
    let conf = saida.join("_conferir");
    std::fs::create_dir_all(&conf).map_err(|e| e.to_string())?;
    // nomes iguais (logo.png e logo.jpg) não podem se sobrescrever
    let mut vistos = std::collections::HashMap::new();
    let nomes: Vec<String> = arqs
        .iter()
        .map(|a| {
            let b = a.file_stem().unwrap().to_string_lossy().to_string();
            let k = vistos.entry(b.clone()).and_modify(|x| *x += 1).or_insert(1);
            if *k > 1 { format!("{b}-{k}") } else { b }
        })
        .collect();
    let t0 = Instant::now();
    let linhas: Vec<Value> = arqs
        .par_iter()
        .zip(&nomes)
        .map(|(a, nome)| {
            let t = Instant::now();
            let f = || -> Result<Value, String> {
                let r = vetorizar(&abrir_imagem(a)?, op)?;
                let svg = format!("{nome}.svg");
                let orig = format!("_conferir/{nome}.{}", a.extension().unwrap().to_string_lossy());
                let e = |e: std::io::Error| e.to_string();
                std::fs::write(saida.join(&svg), &r.svg.texto).map_err(e)?;
                std::fs::write(conf.join(format!("{nome}.pontos.svg")), &r.svg.esqueleto).map_err(e)?;
                std::fs::copy(a, saida.join(&orig)).map_err(e)?;
                Ok(relatorio::linha(nome, &svg, &orig, &r, t.elapsed().as_millis()))
            };
            f().unwrap_or_else(|e| json!({"nome": nome, "erro": e, "aprovado": false}))
        })
        .collect();
    let seg = t0.elapsed().as_secs_f64();
    for l in &linhas {
        match l["erro"].as_str() {
            Some(e) => println!("ERRO     {}: {e}", l["nome"].as_str().unwrap()),
            None => println!("{} {}: {} pontos, desvio {} px, {} cores", if l["aprovado"] == true { "ok      " } else { "REVISAR " }, l["nome"].as_str().unwrap(), l["pontos"], l["desvio_px"], l["cores"]),
        }
    }
    let ok = linhas.iter().filter(|l| l["aprovado"] == true).count();
    println!("{ok} de {} aprovados em {seg:.1} s · {}", linhas.len(), saida.join("comparativo.html").display());
    relatorio::pagina(saida, &linhas).map_err(|e| e.to_string())?;
    std::fs::write(saida.join("resultado.json"), serde_json::to_string_pretty(&linhas).unwrap()).map_err(|e| e.to_string())
}

fn julgar(orig: &Path, svg: &Path) -> Result<(), String> {
    let img = abrir_imagem(orig)?;
    let t = juiz::abrir(&std::fs::read_to_string(svg).map_err(|e| e.to_string())?)?;
    // original opaco e vetor sem fundo: compara sobre a cor do canto
    let fundo = (img.px[0][3] > 0.99).then_some(img.px[0]);
    let n = juiz::comparar(&img, &juiz::render(&t, img.w, img.h, fundo), cores::sujeira(&img) == cores::Sujeira::Chiado);
    println!("{}", json!({"aprovado": n.aprovado(), "desvio_px": n.desvio, "pontos": juiz::contar_nos(&t), "manchas": n.manchas.iter().take(12).map(|m| json!([m.0,m.1,m.2,m.3,m.4])).collect::<Vec<_>>()}));
    Ok(())
}

/// Original | vetor | erro, para inspeção.
fn tira(img: &Imagem, svg: &str, destino: &Path) {
    let Ok(t) = juiz::abrir(svg) else { return };
    let r = juiz::render(&t, img.w, img.h, None);
    let mut o = image::RgbImage::new(img.w as u32 * 3, img.h as u32);
    for i in 0..img.w * img.h {
        let (x, y) = ((i % img.w) as u32, (i / img.w) as u32);
        let q = |p: cores::Cor| image::Rgb([0, 1, 2].map(|k| ((p[k] + (1.0 - p[3]) * 0.85) * 255.0).min(255.0) as u8));
        o.put_pixel(x, y, q(img.px[i]));
        o.put_pixel(x + img.w as u32, y, q(r.px[i]));
        let d = (cores::dist(img.px[i], r.px[i]) * 255.0).min(255.0) as u8;
        o.put_pixel(x + 2 * img.w as u32, y, image::Rgb([255, 255 - d, 255 - d]));
    }
    let _ = o.save(destino);
}

/// Potrace na mesma imagem de uma cor só, para comparação.
fn potrace(img: &Imagem, dir: &Path, nome: &str) -> Option<(usize, f64)> {
    let cor = *img.px.iter().max_by(|a, b| a[3].total_cmp(&b[3]))?;
    let mut pbm = format!("P4\n{} {}\n", img.w, img.h).into_bytes();
    for l in img.px.chunks(img.w) {
        for b in l.chunks(8) {
            pbm.push(b.iter().enumerate().fold(0, |x, (i, p)| x | ((p[3] >= 0.5) as u8) << (7 - i)));
        }
    }
    let (e, s) = (dir.join(format!("{nome}.pbm")), dir.join(format!("{nome}.potrace.svg")));
    std::fs::write(&e, pbm).ok()?;
    let ok = std::process::Command::new("potrace").args(["-b", "svg", "-o"]).arg(&s).arg(&e).status().ok()?.success();
    let _ = std::fs::remove_file(&e);
    let hexa = format!("#{:02x}{:02x}{:02x}", (cor[0] * 255.) as u8, (cor[1] * 255.) as u8, (cor[2] * 255.) as u8);
    let t = juiz::abrir(&std::fs::read_to_string(&s).ok().filter(|_| ok)?.replace("#000000", &hexa)).ok()?;
    Some((juiz::contar_nos(&t), juiz::comparar(img, &juiz::render(&t, img.w, img.h, None), false).desvio))
}

/// Imagem limpa sobre branco e a versão estragada dela, como chega na vida real.
fn estragar(limpa: &Imagem, tipo: &str, tmp: &Path) -> Option<(Imagem, Imagem)> {
    let px: Vec<cores::Cor> = limpa.px.iter().map(|p| { let k = 1.0 - p[3]; [p[0] + k, p[1] + k, p[2] + k, 1.0] }).collect();
    if tipo == "gif" {
        // sem suavização: cada pixel vira a cor chapada mais presente nele
        let i = Imagem { w: limpa.w, h: limpa.h, px };
        let r = cores::rotular(&i, &cores::OpcoesCor::default());
        let z = Imagem { w: i.w, h: i.h, px: r.mapa.iter().map(|&c| r.paleta[c as usize]).collect() };
        return Some((i, z));
    }
    let b: Vec<u8> = px.iter().flat_map(|p| p.map(|v| (v * 255.0).round() as u8)).collect();
    let (a, z) = (tmp.with_extension("a.png"), tmp.with_extension(if ["print", "peq"].contains(&tipo) { "z.png" } else { "z.jpg" }));
    image::save_buffer(&a, &b, limpa.w as u32, limpa.h as u32, image::ColorType::Rgba8).ok()?;
    let mut c = std::process::Command::new("magick");
    c.env("MAGICK_THREAD_LIMIT", "1").arg(&a).args(["-alpha", "off"]);
    match tipo {
        "jpg" => c.args(["-sampling-factor", "4:2:0", "-quality", "82"]),
        "zap" => c.args(["-resize", "80%", "-sampling-factor", "4:2:0", "-quality", "60"]),
        "print" => c.args(["-filter", "Triangle", "-resize", "73%"]),
        _ => c.args(["-filter", "Lanczos", "-resize", "26%"]),
    };
    let ok = c.arg(&z).status().ok()?.success();
    let r = ok.then(|| abrir_imagem(&z).ok()).flatten();
    let _ = (std::fs::remove_file(&a), std::fs::remove_file(&z));
    Some((Imagem { w: limpa.w, h: limpa.h, px }, r?))
}

/// Média exata de blocos: a suavização fica mais fina que a do renderizador.
fn reduzir(g: &Imagem, k: usize) -> Imagem {
    let (w, h) = (g.w / k, g.h / k);
    let px = (0..w * h)
        .map(|i| {
            let mut s = [0f32; 4];
            for j in 0..k * k {
                let c = g.px[(i / w * k + j / k) * g.w + i % w * k + j % k];
                (0..4).for_each(|n| s[n] += c[n] / (k * k) as f32);
            }
            s.map(|v| (v * 255.0).round() / 255.0)
        })
        .collect();
    Imagem { w, h, px }
}

fn gabarito(pasta: &Path, saida: &Path, lado: usize, max: usize, fatia: (usize, usize), estrago: &str, degrade: bool, op: &Opcoes) -> Result<(), String> {
    std::fs::create_dir_all(saida).map_err(|e| e.to_string())?;
    let mut arqs: Vec<PathBuf> = std::fs::read_dir(pasta).map_err(|e| e.to_string())?.flatten().map(|x| x.path()).filter(|p| p.extension().is_some_and(|e| e == "svg")).collect();
    arqs.sort();
    let chapado = |s: &str| s.contains("linearGradient") == degrade && ![if degrade { "radialGradient" } else { "radient" }, "<image", "filter", "<mask", "<text", "pattern", "opacity"].iter().any(|k| s.contains(k));
    let arqs: Vec<(PathBuf, String)> = arqs.into_iter().filter_map(|p| std::fs::read_to_string(&p).ok().map(|s| (p, s))).filter(|x| chapado(&x.1)).enumerate().filter(|(i, _)| i % fatia.1 == fatia.0).map(|x| x.1).take(max).collect();
    let t0 = Instant::now();
    let v: Vec<Value> = arqs
        .par_iter()
        .filter_map(|(p, s)| {
            let nome = p.file_stem()?.to_string_lossy().to_string();
            let t = juiz::abrir(s).ok()?;
            let z = t.size();
            let margem = lado / 40;
            let esc = (lado - 2 * margem) as f32 / z.width().max(z.height());
            let img = if estrago == "fino" { reduzir(&juiz::render_margem(&t, esc * 3.0, margem * 3), 3) } else { juiz::render_margem(&t, esc, margem) };
            let nos = juiz::contar_nos(&t);
            let (limpa, img) = if ["", "fino"].contains(&estrago) { (None, img) } else { let (l, e) = estragar(&img, estrago, &saida.join(&nome))?; (Some(l), e) };
            let t1 = Instant::now();
            let r = match std::panic::catch_unwind(|| vetorizar(&img, op)) {
                Ok(Ok(r)) => r,
                Ok(Err(e)) => return Some(json!({"nome": nome, "erro": e})),
                Err(_) => return Some(json!({"nome": nome, "erro": "pânico"})),
            };
            let ms = t1.elapsed().as_millis() as u64;
            let _ = std::fs::write(saida.join(format!("{nome}.svg")), &r.svg.texto);
            let _ = std::fs::write(saida.join(format!("{nome}.pontos.svg")), &r.svg.esqueleto);
            // com estrago, o que vale é a distância até o logo limpo, não até a imagem suja
            let real = limpa.as_ref().and_then(|l| Some(juiz::comparar(l, &juiz::render(&juiz::abrir(&r.svg.texto).ok()?, l.w, l.h, None), false)));
            if let (Some(l), Some(n)) = (&limpa, &real) {
                if n.ruins() > 60 || !r.nota.aprovado() {
                    tira(l, &r.svg.texto, &saida.join(format!("{nome}.tira.png")));
                }
            } else if !r.nota.aprovado() {
                tira(&img, &r.svg.texto, &saida.join(format!("{nome}.tira.png")));
            }
            let pot = if r.cores == 2 && img.px.iter().any(|p| p[3] < 0.01) { potrace(&img, saida, &nome) } else { None };
            Some(json!({"nome": nome, "gabarito": nos, "pontos": r.svg.pontos, "desvio": r.nota.desvio, "ruins": r.nota.ruins(), "aprovado": r.nota.aprovado(), "cores": r.cores, "ms": ms, "real": real.as_ref().map(|n| n.desvio), "real_ruins": real.as_ref().map(|n| n.ruins()),
                "potrace": pot.map(|p| p.0), "potrace_desvio": pot.map(|p| p.1)}))
        })
        .collect();
    let bons: Vec<&Value> = v.iter().filter(|x| x["erro"].is_null()).collect();
    let mediana = |f: &dyn Fn(&Value) -> Option<f64>, l: &[&Value]| {
        let mut a: Vec<f64> = l.iter().filter_map(|x| f(x)).collect();
        a.sort_by(f64::total_cmp);
        a.get(a.len() / 2).copied().unwrap_or(f64::NAN)
    };
    let razao = |a: &'static str, b: &'static str| move |x: &Value| Some(x[a].as_f64()? / x[b].as_f64()?.max(1.0));
    let com: Vec<&Value> = bons.iter().copied().filter(|x| !x["potrace"].is_null()).collect();
    println!("{} logos em {:.1} s · {} erros · {} aprovados", v.len(), t0.elapsed().as_secs_f64(), v.len() - bons.len(), bons.iter().filter(|x| x["aprovado"] == true).count());
    println!("mediana: desvio {:.3} px · pontos/gabarito {:.2} · {:.0} ms", mediana(&|x| x["desvio"].as_f64(), &bons), mediana(&razao("pontos", "gabarito"), &bons), mediana(&|x| x["ms"].as_f64(), &bons));
    if !["", "fino"].contains(&estrago) {
        // medido no tamanho cheio: numa imagem menor, o mesmo erro aparece ampliado
        let folga = match estrago { "zap" => 1.25, "print" => 1.37, "gif" => 2.0, "peq" => 3.85, _ => 1.0 };
        let bom = |x: &Value| x["real_ruins"].as_f64().unwrap_or(1e9) <= 60.0 * folga * folga && x["real"].as_f64().unwrap_or(1e9) < 0.35 * folga;
        let n = |f: &dyn Fn(&&&Value) -> bool| bons.iter().filter(|x| f(x)).count();
        println!("contra o limpo: desvio {:.3} px · bons de fato {} · juiz reprovou bom {} · juiz aprovou ruim {}", mediana(&|x| x["real"].as_f64(), &bons), n(&|x| bom(x)), n(&|x| bom(x) && x["aprovado"] == false), n(&|x| !bom(x) && x["aprovado"] == true));
        return std::fs::write(saida.join("gabarito.json"), serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string());
    }
    println!("contra o Potrace ({} de uma cor): nossos/potrace {:.2} · desvio {:.3} x {:.3} · vence nos dois em {}", com.len(), mediana(&razao("pontos", "potrace"), &com), mediana(&|x| x["desvio"].as_f64(), &com), mediana(&|x| x["potrace_desvio"].as_f64(), &com),
        com.iter().filter(|x| x["pontos"].as_f64() <= x["potrace"].as_f64() && x["desvio"].as_f64() <= x["potrace_desvio"].as_f64()).count());
    std::fs::write(saida.join("gabarito.json"), serde_json::to_string_pretty(&v).unwrap()).map_err(|e| e.to_string())
}
