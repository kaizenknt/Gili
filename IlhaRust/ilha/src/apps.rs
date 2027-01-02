//! Os programas instalados (os mesmos do "Todos os apps", com os da Loja) e os jogos da Steam e da Epic.
//! Lidos em outra thread; a lista fica guardada para o menu abrir na hora.
use crate::evento::{enviar, Evento};
use crate::util::anotar;
use nucleo::comandos;
use nucleo::iniciar::{destrocar, procurar, serve, valores_da_steam, vezes, App};
use smooth_compose::Bitmap;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::ERROR_MORE_DATA;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;

/// Começo do "programa" que é o resultado de uma conta.
const CONTA: &str = "conta:";
pub const PASTA: &str = r"shell:AppsFolder\";

/// Abre o programa ou o arquivo; o resultado de uma conta é copiado.
pub fn abrir(a: &App, dona: windows::Win32::Foundation::HWND) {
    if let Some(m) = a.comando.strip_prefix(comandos::TIMER).and_then(|m| m.parse().ok()) {
        return enviar(Evento::Timer(m));
    }
    if let Some(t) = a.comando.strip_prefix(comandos::ALARME) {
        return enviar(Evento::NovoAlarme(t.into()));
    }
    if let Some(m) = a.comando.strip_prefix(comandos::FOCO).and_then(|m| m.parse().ok()) {
        return enviar(Evento::Foco(m));
    }
    if let Some(t) = a.comando.strip_prefix(comandos::QR) {
        return crate::paineis::mostrar_qr(t);
    }
    if let Some(t) = a.comando.strip_prefix(comandos::AR) {
        return crate::ar::pedir(t);
    }
    if a.comando.starts_with(comandos::VISUAL) {
        return crate::visual::usar(&a.comando);
    }
    if let Some(o) = a.comando.strip_prefix(comandos::PC).and_then(nucleo::pc::entender) {
        return enviar(Evento::Pc(o));
    }
    if let Some(p) = a.comando.strip_prefix(comandos::PAINEL) {
        use crate::util::{pedir, Comando::*};
        match p {
            "anotar" => return crate::anotar::abrir(None),
            "galeria" => return crate::galeria::abrir(),
            "palco" => return enviar(Evento::AlternarPalco),
            _ => {}
        }
        return pedir(match p {
            "tempo" => TempoDeTela,
            "alarmes" => Alarmes,
            "mixer" => Mixer,
            "jogos" => Jogos,
            "tarefas" => Tarefas,
            "ar" => Ar,
            "converter" => Converter,
            "socorro" => Socorro,
            "quem" => Quem,
            "celular" => Celular,
            "aparelhos" => Aparelhos,
            "telas" => Telas,
            "energia" => Energia,
            _ => Notas,
        });
    }
    match resultado(a) {
        Some(r) => crate::copiar::copiar(dona, r),
        None => crate::util::executar(&a.comando, &a.argumentos, false),
    }
}
pub fn resultado(a: &App) -> Option<&str> {
    a.comando.strip_prefix(CONTA)
}
/// O desenho das que não são programas nem arquivos: contas, timer, configurações e internet.
pub fn desenho(a: &App) -> Option<char> {
    if resultado(a).is_some() {
        return Some('\u{E8EF}');
    }
    comandos::glifo(&a.comando)
}
/// Um arquivo da pessoa, e não um programa da lista?
pub fn e_arquivo(a: &App) -> bool {
    let c = a.comando.to_lowercase();
    c.get(1..3) == Some(r":\") && !c.ends_with(".lnk") && !c.ends_with(".exe")
}

/// O que fica pronto entre uma abertura do menu e outra.
#[derive(Default)]
pub struct Guardados {
    pub apps: Vec<App>,
    pub jogos: Vec<App>,
    /// O que foi digitado, e os arquivos com esse nome.
    pub arquivos: (String, Vec<App>),
    icones: HashMap<String, Guardado>,
    /// O arquivo de quem se pediu o ícone de um tipo inteiro, e o tipo.
    dos_tipos: HashMap<String, String>,
    usos: u64,
    pedidos: Option<Instant>,
}
struct Guardado {
    imagem: Option<Rc<Bitmap>>,
    /// O maior tamanho já pedido.
    pedido: u32,
    /// Um maior foi pedido e ainda não chegou.
    esperando: bool,
    usado: u64,
}
/// Quantos ícones ficam guardados antes de soltar os que já não estão à vista.
const MUITOS_ICONES: usize = 96;
/// Todos os `.pdf` têm o mesmo ícone: um só serve para eles.
fn tipo_do_icone(caminho: &str) -> Option<String> {
    const CADA_UM_O_SEU: [&str; 12] = ["exe", "ico", "lnk", "url", "scr", "cur", "ani", "msc", "jpg", "png", "cpl", "appref-ms"];
    if caminho.get(1..3) != Some(r":\") {
        return None;
    }
    let (_, tipo) = caminho.rsplit('\\').next()?.rsplit_once('.')?;
    let tipo = tipo.to_lowercase();
    // Uma pasta também pode ter ponto no nome ("jogo v1.2")
    let parece = tipo.len() <= 5 && tipo.starts_with(|c: char| c.is_ascii_alphabetic()) && tipo.chars().all(|c| c.is_ascii_alphanumeric());
    (parece && !CADA_UM_O_SEU.contains(&tipo.as_str())).then(|| format!("tipo:{tipo}"))
}
impl Guardados {
    /// Lê a lista de novo, se a que temos já tem alguns minutos.
    pub fn renovar(&mut self, com_jogos: bool) {
        let nova = self.pedidos.is_some_and(|q| q.elapsed() < Duration::from_secs(300));
        if !nova || (com_jogos && self.jogos.is_empty()) {
            self.pedidos = Some(Instant::now());
            pedir(com_jogos);
        }
    }
    /// O que mostrar para uma busca: a conta, se for uma; os programas; e os arquivos, que chegam um pouco depois.
    pub fn achar(&self, onde: &[App], busca: &str) -> Vec<App> {
        let conta = nucleo::contas::conta(busca)
            .or_else(|| nucleo::medidas::converter(busca))
            .map(|r| App::novo(format!("= {r}"), format!("{CONTA}{r}")));
        let mut l: Vec<App> = conta.into_iter().chain(comandos::primeiros(busca)).chain(procurar(onde, busca)).collect();
        l.extend(comandos::paginas(busca));
        if self.arquivos.0 == busca {
            l.extend(self.arquivos.1.iter().cloned());
        }
        l.extend(comandos::internet(busca));
        l
    }
    /// O ícone, se já chegou; senão, pede.
    pub fn icone(&mut self, caminho: &str, tamanho: u32) -> Option<Rc<Bitmap>> {
        if caminho.contains(':') && !caminho.starts_with("shell:") && !caminho.starts_with("janela:") && caminho.get(1..2) != Some(":") {
            return None; // um endereço ou um comando, não um arquivo
        }
        let tipo = tipo_do_icone(caminho);
        let chave = tipo.as_deref().unwrap_or(caminho);
        self.usos += 1;
        if let Some(i) = self.icones.get_mut(chave) {
            i.usado = self.usos;
            if i.pedido >= tamanho {
                return i.imagem.clone();
            }
            // Alguém o mostra maior: vale o que já temos até o novo chegar
            (i.pedido, i.esperando) = (tamanho, true);
            let imagem = i.imagem.clone();
            crate::icones::pedir_por_agora(caminho.into(), tamanho);
            if let Some(t) = tipo {
                self.dos_tipos.insert(caminho.into(), t);
            }
            return imagem;
        }
        if self.icones.len() >= MUITOS_ICONES {
            // Cada pintura passa por todos os que estão à vista
            let limite = self.usos.saturating_sub(MUITOS_ICONES as u64 * 2);
            self.icones.retain(|_, i| i.usado > limite);
        }
        let novo = Guardado {
            imagem: None,
            pedido: tamanho,
            esperando: false,
            usado: self.usos,
        };
        self.icones.insert(chave.into(), novo);
        crate::icones::pedir_por_agora(caminho.into(), tamanho);
        if let Some(t) = tipo {
            self.dos_tipos.insert(caminho.into(), t);
        }
        None
    }
    /// O texto da busca mudou: os ícones que ainda não chegaram só são lidos se continuarem à vista.
    pub fn outra_busca(&mut self) {
        crate::icones::desistir();
        self.icones.retain(|_, i| i.imagem.is_some());
        for i in self.icones.values_mut().filter(|i| i.esperando) {
            // O pedido foi cancelado: na próxima vez, pede de novo
            (i.pedido, i.esperando) = (i.imagem.as_ref().map_or(0, |b| b.w), false);
        }
        self.dos_tipos.clear();
    }
    /// Era um dos nossos?
    pub fn chegou(&mut self, caminho: &str, imagem: &Option<Rc<Bitmap>>) -> bool {
        let tipo = self.dos_tipos.remove(caminho);
        let Some(i) = self.icones.get_mut(tipo.as_deref().unwrap_or(caminho)) else {
            return false;
        };
        i.esperando = false;
        let serve = crate::icones::melhor(imagem, &i.imagem);
        if serve {
            i.imagem = imagem.clone();
        }
        serve
    }
    /// Com o menu fechado ficam só os primeiros ícones, para ele abrir completo sem gastar memória.
    pub fn aliviar(&mut self, ficam: &[String]) {
        self.outra_busca();
        self.icones.retain(|c, _| ficam.contains(c));
        self.arquivos = Default::default();
    }
}

/// As respostas chegam como `Evento::Apps` e `Evento::Jogos`.
pub fn pedir(com_jogos: bool) {
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        if com_jogos {
            enviar(Evento::Jogos(jogos()));
        }
        let lista = crate::ajudante::Ajudante::novo().and_then(|mut a| a.programas());
        let lista = lista.or_else(|e| {
            anotar(&format!("lista de apps: {e}"));
            unsafe { da_pasta_de_apps() } // aqui mesmo, se o ajudante não abre
        });
        let mut lista: Vec<App> = lista.unwrap_or_default().into_iter().map(|(n, c)| App::novo(n, c)).collect();
        if lista.len() < 5 {
            lista = dos_atalhos();
        }
        let usos = usos();
        for a in &mut lista {
            let id = a.comando.strip_prefix(PASTA).unwrap_or(&a.comando);
            a.usos = usos.get(&id.to_lowercase()).copied().unwrap_or(0);
        }
        enviar(Evento::Apps(em_ordem(lista)));
        unsafe { CoUninitialize() };
    });
}
/// Quantas vezes cada programa foi aberto: o Windows já conta, para a lista de mais usados dele.
fn usos() -> HashMap<String, u32> {
    const CHAVE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}\Count");
    let mut l = HashMap::new();
    unsafe {
        let mut k = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, CHAVE, None, KEY_READ, &mut k).is_err() {
            return l;
        }
        let (mut nome, mut dados) = ([0u16; 1024], [0u8; 256]);
        for i in 0.. {
            let (mut n, mut t) = (nome.len() as u32, dados.len() as u32);
            let r = RegEnumValueW(k, i, Some(PWSTR(nome.as_mut_ptr())), &mut n, None, None, Some(dados.as_mut_ptr()), Some(&mut t));
            if r == ERROR_MORE_DATA {
                continue;
            }
            if r.is_err() {
                break;
            }
            let nome = destrocar(&String::from_utf16_lossy(&nome[..n as usize]));
            l.insert(nome.to_lowercase(), vezes(&dados[..t as usize]));
        }
        let _ = RegCloseKey(k);
    }
    l
}
fn em_ordem(mut l: Vec<App>) -> Vec<App> {
    let mut vistos = HashSet::new();
    l.retain(|a| vistos.insert(a.nome.to_lowercase()));
    l.sort_by_cached_key(|a| nucleo::iniciar::simples(&a.nome));
    l
}
pub unsafe fn texto(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as _));
    s
}
/// O nome e o endereço de cada um.
pub unsafe fn da_pasta_de_apps() -> Result<Vec<(String, String)>> {
    let pasta: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
    let itens: IEnumShellItems = pasta.BindToHandler(None, &BHID_EnumItems)?;
    let mut lista = vec![];
    loop {
        let mut um = [None];
        if itens.Next(&mut um, None).is_err() {
            break;
        }
        let Some(item) = um[0].take() else { break };
        let nome = item.GetDisplayName(SIGDN_NORMALDISPLAY).map(|p| texto(p)).unwrap_or_default();
        let id = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).map(|p| texto(p)).unwrap_or_default();
        if serve(&nome, &id) {
            lista.push((nome, format!("{PASTA}{id}")));
        }
    }
    Ok(lista)
}
/// Se o jeito completo falhar: os atalhos do menu Iniciar.
fn dos_atalhos() -> Vec<App> {
    fn olhar(pasta: &Path, fundo: u32, lista: &mut Vec<App>) {
        for a in std::fs::read_dir(pasta).into_iter().flatten().flatten() {
            let caminho = a.path();
            if caminho.is_dir() {
                if fundo < 5 {
                    olhar(&caminho, fundo + 1, lista);
                }
            } else if caminho.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")) {
                let nome = caminho.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let caminho = caminho.to_string_lossy().into_owned();
                if serve(&nome, &caminho) {
                    lista.push(App::novo(nome, caminho));
                }
            }
        }
    }
    let mut lista = vec![];
    for raiz in ["APPDATA", "ProgramData"] {
        let raiz = PathBuf::from(std::env::var_os(raiz).unwrap_or_default());
        olhar(&raiz.join(r"Microsoft\Windows\Start Menu\Programs"), 0, &mut lista);
    }
    lista
}

// ---------------------------------------------------------------- jogos

fn jogos() -> Vec<App> {
    let mut l = da_steam();
    l.extend(da_epic());
    em_ordem(l)
}
fn pasta_da_steam() -> Option<PathBuf> {
    let p = crate::util::ler_texto(r"Software\Valve\Steam", "SteamPath")?;
    Some(PathBuf::from(p.replace('/', r"\")))
}
fn da_steam() -> Vec<App> {
    const FORA: [&str; 4] = ["steamworks common", "proton", "steam linux runtime", "steamvr"];
    let Some(steam) = pasta_da_steam().filter(|p| p.is_dir()) else { return vec![] };
    // A Steam pode ter jogos em vários discos
    let indice = std::fs::read_to_string(steam.join(r"steamapps\libraryfolders.vdf")).unwrap_or_default();
    let mut bibliotecas = vec![steam.clone()];
    bibliotecas.extend(valores_da_steam(&indice, "path").into_iter().map(PathBuf::from));
    let (mut vistos, mut lista) = (HashSet::new(), vec![]);
    for b in bibliotecas {
        for a in std::fs::read_dir(b.join("steamapps")).into_iter().flatten().flatten() {
            let nome = a.file_name().to_string_lossy().to_lowercase();
            if !nome.starts_with("appmanifest_") || !nome.ends_with(".acf") {
                continue;
            }
            let t = std::fs::read_to_string(a.path()).unwrap_or_default();
            let valor = |c| valores_da_steam(&t, c).into_iter().next();
            let (Some(id), Some(nome)) = (valor("appid"), valor("name")) else { continue };
            let numero = id.chars().all(|c| c.is_ascii_digit());
            if !numero || FORA.iter().any(|f| nome.to_lowercase().contains(f)) || !vistos.insert(id.clone()) {
                continue;
            }
            lista.push(App {
                capa: capa_da_steam(&steam, &id),
                icone: Some(steam.join("steam.exe").to_string_lossy().into_owned()),
                ..App::novo(nome, format!("steam://rungameid/{id}"))
            });
        }
    }
    lista
}
fn capa_da_steam(steam: &Path, id: &str) -> Option<String> {
    let guardadas = steam.join(r"appcache\librarycache");
    let antiga = guardadas.join(format!("{id}_library_600x900.jpg"));
    if antiga.is_file() {
        return Some(antiga.to_string_lossy().into_owned());
    }
    // No formato novo, uma pasta por jogo, às vezes com outra dentro
    let mut pastas = vec![guardadas.join(id)];
    while let Some(p) = pastas.pop() {
        for a in std::fs::read_dir(p).into_iter().flatten().flatten() {
            let (caminho, nome) = (a.path(), a.file_name().to_string_lossy().to_lowercase());
            if caminho.is_dir() {
                pastas.push(caminho);
            } else if nome.starts_with("library_600x900") && nome.ends_with(".jpg") {
                return Some(caminho.to_string_lossy().into_owned());
            }
        }
    }
    None
}
fn da_epic() -> Vec<App> {
    let raiz = PathBuf::from(std::env::var_os("ProgramData").unwrap_or_default());
    let pasta = raiz.join(r"Epic\EpicGamesLauncher\Data\Manifests");
    let mut lista = vec![];
    for a in std::fs::read_dir(pasta).into_iter().flatten().flatten() {
        if a.path().extension().is_none_or(|e| !e.eq_ignore_ascii_case("item")) {
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(a.path()).unwrap_or_default()).unwrap_or_default();
        let t = |c: &str| v[c].as_str().unwrap_or_default().to_string();
        let (nome, app) = (t("DisplayName"), t("AppName"));
        if nome.is_empty() || app.is_empty() {
            continue;
        }
        let exe = Path::new(&t("InstallLocation")).join(t("LaunchExecutable"));
        lista.push(App {
            icone: exe.is_file().then(|| exe.to_string_lossy().into_owned()),
            ..App::novo(nome, format!("com.epicgames.launcher://apps/{app}?action=launch&silent=true"))
        });
    }
    lista
}
/// Onde está agora o que ficava em `i` antes de a lista mudar.
pub fn onde_foi(era: &[App], i: usize, agora: &[App]) -> Option<usize> {
    let a = era.get(i)?;
    let mesmo = |b: &App| b.comando == a.comando && b.argumentos == a.argumentos;
    agora.get(i).filter(|b| mesmo(b)).map(|_| i).or_else(|| agora.iter().position(mesmo))
}
