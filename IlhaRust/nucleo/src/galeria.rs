//! Os quadros do Museu de Arte de Cleveland que são de domínio público (CC0), para papel de parede.
use crate::widgets::codificar;
use serde_json::Value;

pub const SERVIDOR: &str = "openaccess-api.clevelandart.org";
pub const IMAGENS: &str = "https://openaccess-cdn.clevelandart.org/";
/// O que se lê no botão e o que se procura.
pub const TEMAS: [(&str, &str); 6] = [
    ("Paisagens", "landscape"),
    ("Mar", "sea"),
    ("Flores", "flowers"),
    ("Montanhas", "mountain"),
    ("Cidades", "view"),
    ("Inverno", "winter"),
];
#[derive(Clone, Debug, PartialEq)]
pub struct Quadro {
    pub titulo: String,
    /// "Claude Monet, 1882".
    pub autor: String,
    /// Os caminhos no servidor de imagens: a pequena e a grande.
    pub pequena: String,
    pub grande: String,
}
pub fn caminho(tema: usize) -> String {
    let q = TEMAS.get(tema).map_or("landscape", |t| t.1);
    format!(
        "/api/artworks/?q={}&cc0=1&type=Painting&has_image=1&limit=100&fields=title,creation_date,creators,images",
        codificar(q)
    )
}
/// Só os deitados, que enchem uma tela sem perder quase nada, e grandes o bastante.
pub fn ler(json: &str) -> Vec<Quadro> {
    let v: Value = serde_json::from_str(json).unwrap_or_default();
    let n = |v: &Value| v.as_str().and_then(|t| t.parse::<f32>().ok()).or_else(|| v.as_f64().map(|n| n as f32)).unwrap_or(0.0);
    let um = |a: &Value| {
        let (web, print) = (&a["images"]["web"], &a["images"]["print"]);
        let (w, h) = (n(&print["width"]), n(&print["height"]));
        let serve = w >= 1900.0 && (1.2..=2.3).contains(&(w / h.max(1.0))) && n(&print["filesize"]) < 14e6;
        let onde = |v: &Value| v["url"].as_str()?.strip_prefix(IMAGENS).map(|c| format!("/{c}"));
        let (pequena, grande) = (onde(web)?, onde(print)?);
        let titulo = a["title"].as_str()?.split_whitespace().collect::<Vec<_>>().join(" ");
        // "Claude Monet (French, 1840–1926)"
        let quem = a["creators"][0]["description"].as_str().unwrap_or_default();
        let quem = quem.split(" (").next().unwrap_or_default();
        let quando = a["creation_date"].as_str().unwrap_or_default();
        let autor = [quem, quando].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join(", ");
        serve.then_some(Quadro { titulo, autor, pequena, grande })
    };
    v["data"].as_array().map(|l| l.iter().filter_map(um).collect()).unwrap_or_default()
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn so_os_que_servem() {
        let um = |t: &str, w: u32, h: u32| {
            serde_json::json!({"title": t, "creation_date": "1882", "creators": [{"description": "Claude Monet (French, 1840–1926)"}],
            "images": {"web": {"url": format!("{IMAGENS}1/1_web.jpg")}, "print": {"url": format!("{IMAGENS}1/1_print.jpg"), "width": w.to_string(), "height": h.to_string(), "filesize": "5000000"}}})
        };
        let v = serde_json::json!({"data": [um("Low Tide\n at Pourville", 3400, 2500), um("em pé", 2000, 3000), um("pequeno", 1200, 800), {"title": "sem imagem", "images": null}]});
        let l = ler(&v.to_string());
        assert_eq!(l.len(), 1);
        assert_eq!(
            (l[0].titulo.as_str(), l[0].autor.as_str(), l[0].grande.as_str()),
            ("Low Tide at Pourville", "Claude Monet, 1882", "/1/1_print.jpg")
        );
        assert!(ler("erro").is_empty());
    }
}
