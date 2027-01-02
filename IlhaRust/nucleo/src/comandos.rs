//! O que mais a busca do Iniciar entende: um timer, as páginas das Configurações do Windows e a internet.
use crate::iniciar::{simples, App};
use crate::widgets::codificar;

/// Começo do "programa" que liga um timer; depois vêm os minutos.
pub const TIMER: &str = "timer:";
/// Começo do que marca um alarme; depois vem o que foi escrito.
pub const ALARME: &str = "alarme:";
/// Começo do que liga o foco; depois vêm os minutos.
pub const FOCO: &str = "foco:";
/// Começo do que mostra um QR code; depois vem o texto dele.
pub const QR: &str = "qr:";
/// Começo do que abre um painel da ilha; depois vem o nome dele.
pub const PAINEL: &str = "painel:";
/// Começo do que fala com o ar-condicionado; depois vem o que foi escrito.
pub const AR: &str = "ar:";
/// Começo do que é uma ordem para o PC (pc.rs); depois vem o que foi escrito.
pub const PC: &str = "pc:";
/// Um visual copiado de alguém (visual.rs).
pub const VISUAL: &str = "gili-1:";
/// O que se acha pela busca sem ocupar lugar em menu nenhum.
const PAINEIS: [(&str, &str, &str); 17] = [
    ("PC travado: fechar programa", "socorro nao responde congelou lento processos forcar", "socorro"),
    ("Mandar para o celular", "receber enviar arquivo telefone android iphone qr foto", "celular"),
    ("Gili no celular", "iphone android app controle remoto parear atalhos pareado", "aparelhos"),
    ("Quem está usando um arquivo", "nao apaga aberto em outro programa excluir", "quem"),
    ("Converter arquivo", "conversor video audio mp3 mp4 pdf imagem", "converter"),
    ("Ar-condicionado", "ar condicionado gree frio temperatura", "ar"),
    ("Tempo de uso", "horas por jogo app tela", "tempo"),
    ("Alarmes", "despertador lembrete", "alarmes"),
    ("Mixer de volume", "som audio programa", "mixer"),
    ("Jogos e desempenho", "fps medidor", "jogos"),
    ("Tarefas", "lista afazeres", "tarefas"),
    ("Notas", "anotar bloco", "notas"),
    ("Capturar e anotar", "print captura tela seta texto borrar desenhar", "anotar"),
    ("Palco: uma janela por vez", "stage miniaturas lateral organizar janelas foco", "palco"),
    ("Quadros para o papel de parede", "galeria museu pintura fundo arte", "galeria"),
    ("Hertz e monitores", "tela hz taxa atualizacao duplicar estender segundo", "telas"),
    (
        "Desligar depois ou não dormir",
        "energia reiniciar suspender acordado agendar desligamento",
        "energia",
    ),
];

/// Nome, palavras que também acham, e o endereço.
const PAGINAS: [(&str, &str, &str); 34] = [
    ("Wi-Fi", "rede internet wifi", "ms-settings:network-wifi"),
    ("Rede e internet", "ethernet ip dns", "ms-settings:network-status"),
    ("Bluetooth e dispositivos", "fone controle parear", "ms-settings:bluetooth"),
    ("Som", "audio volume microfone saida", "ms-settings:sound"),
    ("Volume por programa", "mixer audio", "ms-settings:apps-volume"),
    ("Tela e resolução", "monitor escala hz brilho video", "ms-settings:display"),
    ("Taxa de atualização da tela", "hz monitor", "ms-settings:display-advanced"),
    ("Luz noturna", "azul amarela olhos", "ms-settings:nightlight"),
    ("Placa de vídeo por programa", "gpu grafico desempenho", "ms-settings:display-advancedgraphics"),
    ("Modo de jogo", "game jogos", "ms-settings:gaming-gamemode"),
    ("Notificações", "avisos nao perturbe", "ms-settings:notifications"),
    ("Energia e suspensão", "bateria plano desligar tela", "ms-settings:powersleep"),
    ("Armazenamento", "disco espaco limpar", "ms-settings:storagesense"),
    ("Aplicativos instalados", "desinstalar remover programas", "ms-settings:appsfeatures"),
    ("Aplicativos padrão", "navegador padrao abrir com", "ms-settings:defaultapps"),
    ("Programas ao iniciar", "inicializacao startup boot", "ms-settings:startupapps"),
    ("Windows Update", "atualizar atualizacao", "ms-settings:windowsupdate"),
    ("Segurança do Windows", "antivirus defender virus", "windowsdefender:"),
    ("Mouse", "ponteiro velocidade dpi", "ms-settings:mousetouchpad"),
    ("Teclado", "teclas idioma layout", "ms-settings:typing"),
    ("Idioma e região", "lingua portugues", "ms-settings:regionlanguage"),
    ("Data e hora", "relogio fuso horario", "ms-settings:dateandtime"),
    ("Papel de parede do Windows", "fundo imagem", "ms-settings:personalization-background"),
    ("Tela de bloqueio", "senha", "ms-settings:lockscreen"),
    ("Contas e senha", "login pin usuario", "ms-settings:signinoptions"),
    ("Privacidade da câmera", "webcam permissao", "ms-settings:privacy-webcam"),
    ("Privacidade do microfone", "permissao", "ms-settings:privacy-microphone"),
    ("Área de transferência", "copiar colar ctrl v", "ms-settings:clipboard"),
    ("Sobre este PC", "nome processador memoria ram versao", "ms-settings:about"),
    ("Impressoras", "scanner imprimir", "ms-settings:printers"),
    ("VPN", "rede", "ms-settings:network-vpn"),
    ("Gerenciador de Dispositivos", "driver hardware", "devmgmt.msc"),
    ("Gerenciamento de Disco", "particao formatar hd ssd", "diskmgmt.msc"),
    ("Painel de Controle", "configuracoes antigas", "control.exe"),
];
/// Quantas páginas aparecem de uma vez.
const PAGINAS_NA_LISTA: usize = 3;

/// "timer 10", "timer 1h30", "10 min".
pub fn timer(texto: &str) -> Option<u64> {
    let t = simples(texto.trim());
    let (com_nome, t) = match t.strip_prefix("timer").or_else(|| t.strip_prefix("cronometro")) {
        Some(r) => (true, r.trim().to_string()),
        None => (false, t),
    };
    let numero = |t: &str| t.trim().parse::<u64>().ok();
    let minutos = if let Some((h, m)) = t.split_once('h') {
        let m = m.trim_start_matches("oras").trim_start_matches("ora").trim_end_matches("min").trim();
        numero(h)? * 60 + if m.is_empty() { 0 } else { numero(m)? }
    } else if let Some(m) = t.strip_suffix("minutos").or(t.strip_suffix("minuto")).or(t.strip_suffix("min")) {
        numero(m)?
    } else if com_nome {
        numero(&t)?
    } else {
        return None; // só um número é uma busca
    };
    (1..=24 * 60).contains(&minutos).then_some(minutos)
}
/// Vêm antes de tudo: a pessoa escreveu exatamente isto.
pub fn primeiros(texto: &str) -> Vec<App> {
    let mut l = vec![];
    if let Some(m) = timer(texto) {
        let nome = match (m / 60, m % 60) {
            (0, m) => format!("Timer de {m} min"),
            (h, 0) => format!("Timer de {h} h"),
            (h, m) => format!("Timer de {h} h {m} min"),
        };
        l.push(App::novo(nome, format!("{TIMER}{m}")));
    }
    if crate::visual::ler(texto).is_some() {
        l.push(App::novo("Usar este visual", texto.trim().to_string()));
        return l;
    }
    if let Some(o) = crate::pc::entender(texto) {
        l.push(App::novo(crate::pc::nome(o), format!("{PC}{}", texto.trim())));
    }
    if let Some((nome, _)) = crate::ar::entender(texto) {
        l.push(App::novo(nome, format!("{AR}{}", texto.trim())));
    }
    let t = simples(texto.trim());
    if let Some(m) = t.strip_prefix("foco").filter(|r| r.is_empty() || r.starts_with(' ')) {
        let m = if m.trim().is_empty() {
            Some(25)
        } else {
            timer(m).or_else(|| m.trim().parse().ok())
        };
        if let Some(m) = m.filter(|m| (1..=600).contains(m)) {
            l.push(App::novo(format!("Foco por {m} min, sem avisos"), format!("{FOCO}{m}")));
        }
    }
    if let Some(r) = texto.trim().get(..3).filter(|c| c.eq_ignore_ascii_case("qr ")).map(|_| texto.trim()[3..].trim()) {
        if !r.is_empty() {
            l.push(App::novo(format!("QR code de {}", r.chars().take(40).collect::<String>()), format!("{QR}{r}")));
        }
    }
    if t.len() >= 3 {
        for (nome, outras, qual) in PAINEIS {
            let alvo = format!("{} {outras}", simples(nome));
            if t.split_whitespace().all(|p| alvo.split_whitespace().any(|a| a.starts_with(p))) {
                l.push(App::novo(nome, format!("{PAINEL}{qual}")));
            }
        }
        l.truncate(3);
    }
    if simples(texto.trim()).starts_with("alarme ") {
        if let Some(a) = crate::alarme::entender(texto, 0) {
            let hora = a.quando.rem_euclid(1440);
            let nome = format!("Alarme às {:02}:{:02}  {}", hora / 60, hora % 60, a.texto);
            l.push(App::novo(nome.trim_end(), format!("{ALARME}{}", texto.trim())));
        }
    }
    if let Some(b) = texto.trim().strip_prefix("yt ").map(str::trim).filter(|b| !b.is_empty()) {
        l.push(App::novo(
            format!("“{b}” no YouTube"),
            format!("https://www.youtube.com/results?search_query={}", codificar(b)),
        ));
    }
    l
}
/// Vêm depois dos programas e dos arquivos.
pub fn paginas(texto: &str) -> Vec<App> {
    let t = simples(texto.trim());
    if t.chars().count() < 2 {
        return vec![];
    }
    let mut l: Vec<(u8, App)> = PAGINAS
        .iter()
        .filter_map(|(nome, outras, endereco)| {
            let n = simples(nome);
            let comeca = |t2: &str| t2.split([' ', '-']).any(|p| p.starts_with(&t));
            let nota = match () {
                _ if n.starts_with(&t) => 0,
                _ if comeca(&n) => 1,
                _ if comeca(outras) => 2,
                _ => return None,
            };
            Some((nota, App::novo(*nome, *endereco)))
        })
        .collect();
    l.sort_by_key(|a| a.0);
    l.into_iter().take(PAGINAS_NA_LISTA).map(|a| a.1).collect()
}
/// Sempre a última: se nada serviu, o Enter procura na internet.
pub fn internet(texto: &str) -> Option<App> {
    let t = texto.trim();
    (t.chars().count() >= 2).then(|| App::novo(format!("Procurar “{t}” na internet"), format!("https://www.google.com/search?q={}", codificar(t))))
}
/// O desenho das que não são programas nem arquivos.
pub fn glifo(comando: &str) -> Option<char> {
    match comando {
        c if c.starts_with(TIMER) => Some('\u{E916}'),
        c if c.starts_with(ALARME) => Some('\u{E7ED}'),
        c if c.starts_with(FOCO) => Some('\u{E708}'),
        c if c.starts_with(QR) => Some('\u{ED14}'),
        c if c.starts_with(PC) => crate::pc::entender(&c[PC.len()..]).map(crate::pc::glifo),
        c if c.starts_with(AR) || c == "painel:ar" => Some('\u{E9CA}'),
        "painel:anotar" => Some('\u{E70F}'),
        "painel:palco" => Some('\u{E737}'),
        "painel:galeria" => Some('\u{E91B}'),
        c if c.starts_with(VISUAL) => Some('\u{E790}'),
        "painel:telas" => Some('\u{E7F4}'),
        "painel:energia" => Some('\u{E7E8}'),
        c if c.starts_with(PAINEL) => Some('\u{E8A9}'),
        c if c.starts_with("https://") => Some('\u{E774}'),
        c if PAGINAS.iter().any(|p| p.2 == c) => Some('\u{E713}'),
        _ => None,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn timers() {
        assert_eq!(
            (timer("timer 10"), timer("Timer 1h30"), timer("5 min"), timer("2h")),
            (Some(10), Some(90), Some(5), Some(120))
        );
        for t in ["10", "timer", "timer x", "h", "minutos", "chrome", "0 min", "timer 99999"] {
            assert_eq!(timer(t), None, "{t}");
        }
    }
    #[test]
    fn foco_e_paineis() {
        assert_eq!(primeiros("foco 45")[0].comando, "foco:45");
        assert_eq!(primeiros("Foco")[0].comando, "foco:25");
        assert_eq!(primeiros("qr https://A.b/C")[0].comando, "qr:https://A.b/C");
        assert!(primeiros("focos").is_empty() && primeiros("foco x").is_empty());
        assert_eq!(primeiros("tempo de uso")[0].comando, "painel:tempo");
        assert_eq!(primeiros("horas jogo")[0].comando, "painel:tempo");
        assert!(primeiros("zz").is_empty());
        let l = primeiros("desligar em 30 min");
        assert_eq!((l[0].comando.as_str(), glifo(&l[0].comando)), ("pc:desligar em 30 min", Some('\u{E7E8}')));
        assert_eq!(primeiros("hertz")[0].comando, "painel:telas");
    }
    #[test]
    fn alarmes() {
        let l = primeiros("alarme 15h Dentista");
        assert_eq!(
            (l[0].nome.as_str(), l[0].comando.as_str()),
            ("Alarme às 15:00  Dentista", "alarme:alarme 15h Dentista")
        );
        assert_eq!(primeiros("alarme")[0].comando, "painel:alarmes");
    }
    #[test]
    fn paginas_e_internet() {
        assert_eq!(paginas("wi")[0].nome, "Wi-Fi");
        assert_eq!(paginas("atualizar")[0].comando, "ms-settings:windowsupdate");
        assert!(paginas("w").is_empty() && paginas("zzzz").is_empty() && paginas("a ").len() <= 3);
        assert_eq!(primeiros("yt lo fi")[0].comando, "https://www.youtube.com/results?search_query=lo%20fi");
        assert!(internet("a").is_none() && internet("abc").is_some_and(|a| glifo(&a.comando).is_some()));
        assert_eq!((glifo("timer:5"), glifo(r"C:\x.exe")), (Some('\u{E916}'), None));
    }
}
