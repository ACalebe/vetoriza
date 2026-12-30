use crate::motor::Resultado;
use serde_json::{Value, json};
use std::path::Path;

pub fn linha(nome: &str, arquivo: &str, original: &str, r: &Resultado, ms: u128) -> Value {
    json!({
        "nome": nome, "svg": arquivo, "original": original, "aprovado": r.nota.aprovado(),
        "desvio_px": (r.nota.desvio * 1000.0).round() / 1000.0, "pontos": r.svg.pontos, "formas": r.svg.formas,
        "cores": r.cores, "comprimida": r.sujo, "ampliada": r.ampliada, "ms": ms as u64,
        "manchas": r.nota.manchas.iter().take(8).map(|m| json!([m.0, m.1, m.2, m.3, m.4])).collect::<Vec<_>>(),
    })
}

fn limpo(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('"', "&quot;")
}

/// Página local de conferência: original, vetor e pontos lado a lado.
pub fn pagina(pasta: &Path, linhas: &[Value]) -> std::io::Result<()> {
    let mut ord: Vec<&Value> = linhas.iter().collect();
    ord.sort_by_key(|l| l["aprovado"].as_bool());
    let mut c = String::new();
    for l in ord {
        let t = |k: &str| limpo(l[k].as_str().unwrap_or(""));
        if let Some(e) = l["erro"].as_str() {
            c += &format!("<section class=r><h2>{}</h2><p>Erro: {}</p></section>", t("nome"), limpo(e));
            continue;
        }
        let ok = l["aprovado"].as_bool() == Some(true);
        c += &format!(
            "<section class={}><h2>{}</h2><p>{} · {} pontos · {} formas · {} cores · desvio {} px</p><div><figure><img loading=lazy src=\"{}\"><figcaption>Original</figcaption></figure><figure><img loading=lazy src=\"{}\"><figcaption>Vetor</figcaption></figure><figure><img loading=lazy src=\"_conferir/{}.pontos.svg\"><figcaption>Pontos</figcaption></figure></div></section>",
            if ok { "a" } else { "r" }, t("nome"), if ok { "Aprovado" } else { "Revisar" }, l["pontos"], l["formas"], l["cores"], l["desvio_px"], t("original"), t("svg"), t("nome")
        );
    }
    let ok = linhas.iter().filter(|l| l["aprovado"].as_bool() == Some(true)).count();
    std::fs::write(
        pasta.join("comparativo.html"),
        format!("<!doctype html><html lang=pt-BR><meta charset=utf-8><meta name=viewport content=\"width=device-width\"><title>Comparativo dos vetores</title><style>body{{font:15px system-ui;margin:0 auto;max-width:1200px;padding:24px;background:#f3f3f1;color:#1b1b1b}}section{{background:#fff;border-radius:10px;padding:18px;margin:16px 0}}h2{{font-size:17px;margin:0}}p{{margin:4px 0 14px;color:#555}}.r p{{color:#b3261e}}div{{display:grid;grid-template-columns:repeat(3,1fr);gap:14px}}figure{{margin:0}}img{{width:100%;aspect-ratio:1;object-fit:contain;background:repeating-conic-gradient(#e9e9e9 0 25%,#fff 0 50%) 0/20px 20px}}figcaption{{font-size:13px;color:#555;padding-top:6px}}</style><h1>{ok} de {} aprovados</h1>{c}</html>", linhas.len()),
    )
}
