//! Normal, Jogo, Estudo e Relaxar. Cada modo lembra o papel de parede e a cor do vidro que estavam quando a pessoa saiu dele:
//! não há o que configurar, é só arrumar do jeito que quiser com o modo ligado.
use crate::util;
use windows::core::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const MODOS: [&str; 4] = ["Normal", "Jogo", "Estudo", "Relaxar"];

pub fn qual(atual: &str) -> usize {
    MODOS.iter().position(|m| *m == atual).unwrap_or(0)
}
fn papel_de_agora() -> String {
    let mut b = [0u16; 1024];
    let r = unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, b.len() as u32, Some(b.as_mut_ptr() as _), Default::default()) };
    let n = b.iter().position(|c| *c == 0).unwrap_or(0);
    r.map_or(String::new(), |_| String::from_utf16_lossy(&b[..n]))
}
/// O Windows demora um pouco para trocar: em outra thread.
pub fn por_papel(arquivo: String) {
    std::thread::spawn(move || por_papel_agora(&arquivo));
}
pub fn por_papel_agora(arquivo: &str) {
    let texto = HSTRING::from(arquivo);
    let r = unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(texto.as_ptr() as _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
    if let Err(e) = r {
        util::anotar(&format!("papel de parede: {e}"));
    }
}
pub fn trocar(novo: usize) {
    let Some(novo) = MODOS.get(novo) else { return };
    let papel = papel_de_agora();
    let mut entra = None;
    util::mudar_json(|v| {
        let atual = MODOS[qual(v["ModoAtual"].as_str().unwrap_or_default())];
        if atual == *novo {
            return;
        }
        if !v["Modos"].is_object() {
            v["Modos"] = serde_json::json!({});
        }
        let cor = v["CorDoVidro"].as_str().unwrap_or_default().to_string();
        v["Modos"][atual] = serde_json::json!({ "Papel": papel, "CorDoVidro": cor });
        v["ModoAtual"] = (*novo).into();
        // Na primeira vez um modo ainda não tem cara: fica a que está
        let cara = v["Modos"][*novo].clone();
        if let Some(c) = cara["CorDoVidro"].as_str() {
            v["CorDoVidro"] = c.into();
        }
        entra = cara["Papel"].as_str().filter(|p| !p.is_empty() && **p != papel).map(String::from);
    });
    if let Some(p) = entra.filter(|p| std::path::Path::new(p).is_file()) {
        por_papel(p);
    }
}
