//! O que o Windows mostra no botão direito da barra de tarefas: os últimos arquivos de um programa e as tarefas dele
//! ("Nova janela anônima"). Só é lido quando o menu vai abrir.
use crate::apps::{texto, PASTA};
use crate::janelas::Item;
use crate::util;
use nucleo::recentes::{numero, pelo_caminho, tarefas};
use std::collections::HashMap;
use std::sync::mpsc::channel;
use std::sync::OnceLock;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Storage::EnhancedStorage::{PKEY_Link_TargetParsingPath, PKEY_Title};
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS};
use windows::Win32::UI::Shell::Common::IObjectArray;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::*;

// Números no menu do programa
const ARQUIVO: usize = 300;
const TAREFA: usize = 330;
/// Deixar a janela por cima das outras.
const TOPO: usize = 360;
const QUANTOS: u32 = 7;
/// Mais que isto o menu não espera.
const ESPERA: Duration = Duration::from_millis(350);

struct Um {
    nome: String,
    programa: String,
    argumentos: String,
}
#[derive(Default)]
pub struct Extras {
    arquivos: Vec<Um>,
    tarefas: Vec<Um>,
    /// A janela de que se fala, ou 0.
    janela: isize,
}
impl Extras {
    /// `janela`: uma do programa, ou 0.
    pub fn de(caminho: &str, janela: isize) -> Extras {
        let (envia, recebe) = channel();
        let caminho = caminho.to_string();
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
            let _ = envia.send(unsafe { ler(&caminho, janela) });
            unsafe { CoUninitialize() };
        });
        Extras {
            janela,
            ..recebe.recv_timeout(ESPERA).unwrap_or_default()
        }
    }
    /// Em cima do resto do menu.
    pub fn por(&self, itens: &mut Vec<Item>) {
        let mut novos = vec![];
        let mut grupo = |titulo, base: usize, l: &[Um]| {
            if !l.is_empty() {
                novos.push(Item::Opcao(0, titulo, false));
                novos.extend(l.iter().enumerate().map(|(i, u)| Item::Texto(base + i, u.nome.clone(), false)));
                novos.push(Item::Linha);
            }
        };
        grupo("Recentes", ARQUIVO, &self.arquivos);
        grupo("Tarefas", TAREFA, &self.tarefas);
        itens.splice(0..0, novos);
        if self.janela != 0 {
            // "Fechar" continua sendo o último
            itens.insert(itens.len() - 1, Item::Chave(TOPO, "Sempre no topo", crate::abertas::no_topo(self.janela)));
        }
    }
    pub fn escolher(&self, id: usize) {
        if id == TOPO {
            return crate::abertas::alternar_topo(self.janela);
        }
        let um = match id {
            ARQUIVO..TAREFA => self.arquivos.get(id - ARQUIVO),
            _ => id.checked_sub(TAREFA).and_then(|i| self.tarefas.get(i)),
        };
        if let Some(u) = um {
            util::executar(&u.programa, &u.argumentos, false);
        }
    }
}

/// De que arquivo é cada programa da lista do Windows, e o nome com que ele se apresenta.
fn apresentados() -> &'static HashMap<String, String> {
    static LISTA: OnceLock<HashMap<String, String>> = OnceLock::new();
    LISTA.get_or_init(|| {
        let guardada = std::fs::read_to_string(util::pasta().join(GUARDADA)).ok();
        let guardada: Option<HashMap<String, String>> = guardada.and_then(|t| serde_json::from_str(&t).ok());
        guardada
            .filter(|l| !l.is_empty())
            .unwrap_or_else(|| unsafe { ler_apresentados() }.unwrap_or_default())
    })
}
const GUARDADA: &str = "programas-do-windows.json";
const PEDIDO: &str = "--programas";

/// Percorrer a lista do Windows carrega muita coisa que nunca mais sai da memória. Por isso quem percorre é outra cópia
/// deste programa, que grava o resultado e fecha. Devolve se é esta a cópia.
pub fn ser(argumentos: &[String]) -> bool {
    if !argumentos.iter().any(|a| a == PEDIDO) {
        return false;
    }
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let lista = ler_apresentados().unwrap_or_default();
        if let Some(t) = serde_json::to_string(&lista).ok().filter(|_| !lista.is_empty()) {
            // Primeiro ao lado e depois no lugar: a ilha nunca lê pela metade
            let (novo, certo) = (util::pasta().join("programas-do-windows.novo"), util::pasta().join(GUARDADA));
            let _ = std::fs::write(&novo, t).and_then(|_| std::fs::rename(&novo, certo));
        }
        CoUninitialize();
    }
    true
}
unsafe fn ler_apresentados() -> Result<HashMap<String, String>> {
    let pasta: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
    let itens: IEnumShellItems = pasta.BindToHandler(None, &BHID_EnumItems)?;
    let mut lista = HashMap::new();
    loop {
        let mut um = [None];
        if itens.Next(&mut um, None).is_err() {
            break;
        }
        let Some(item) = um[0].take() else { break };
        let Ok(id) = item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING).map(|p| texto(p)) else {
            continue;
        };
        let alvo = item.cast::<IShellItem2>().and_then(|i| i.GetString(&PKEY_Link_TargetParsingPath));
        if let Ok(alvo) = alvo.map(|p| texto(p)) {
            // Vários atalhos podem abrir o mesmo arquivo; o primeiro costuma ser o programa em si
            lista.entry(alvo.to_lowercase()).or_insert(id);
        }
    }
    Ok(lista)
}
/// Refaz a lista com o PC parado, para o primeiro menu não esperar.
pub fn aquecer() {
    static UMA_VEZ: std::sync::Once = std::sync::Once::new();
    UMA_VEZ.call_once(|| crate::vigia::outra_copia(PEDIDO.into()));
}

unsafe fn ler(caminho: &str, janela: isize) -> Extras {
    let da_loja = caminho.strip_prefix(PASTA);
    if da_loja.is_none() && !caminho.to_lowercase().ends_with(".exe") {
        return Extras::default();
    }
    let mut ids: Vec<String> = vec![];
    let mut mais = |id: Option<String>| ids.extend(id.filter(|i| !i.is_empty()));
    mais(da_loja.map(String::from));
    if da_loja.is_none() {
        let da_janela = crate::abertas::endereco_da_janela(windows::Win32::Foundation::HWND(janela as _));
        mais(da_janela.and_then(|e| e.strip_prefix(PASTA).map(String::from)));
        if caminho.to_lowercase().ends_with(r"\explorer.exe") {
            mais(Some("Microsoft.Windows.Explorer".into()));
        }
        mais(apresentados().get(&caminho.to_lowercase()).cloned());
        mais(Some(pelo_caminho(caminho, pastas())));
    }
    let mut e = Extras::default();
    for id in ids {
        if e.arquivos.is_empty() {
            e.arquivos = arquivos(&id, caminho).unwrap_or_default();
        }
        if e.tarefas.is_empty() {
            e.tarefas = do_programa(&id);
        }
    }
    e
}
/// A mais funda primeiro.
fn pastas() -> &'static [(String, &'static str)] {
    static LISTA: OnceLock<Vec<(String, &'static str)>> = OnceLock::new();
    LISTA.get_or_init(|| {
        [
            (&FOLDERID_System, "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}"),
            (&FOLDERID_SystemX86, "{D65231B0-B2F1-4857-A4CE-A8E7C6EA7D27}"),
            (&FOLDERID_Windows, "{F38BF404-1D43-42F2-9305-67DE0B28FC23}"),
            (&FOLDERID_ProgramFilesX86, "{7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}"),
            (&FOLDERID_ProgramFilesX64, "{6D809377-6AF0-444B-8957-A3773F02200E}"),
        ]
        .into_iter()
        .filter_map(|(id, g)| unsafe { Some((texto(SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?), g)) })
        .collect()
    })
}
unsafe fn arquivos(id: &str, caminho: &str) -> Result<Vec<Um>> {
    let listas: IApplicationDocumentLists = CoCreateInstance(&ApplicationDocumentLists, None, CLSCTX_INPROC_SERVER)?;
    listas.SetAppID(&HSTRING::from(id))?;
    let explorador = id == "Microsoft.Windows.Explorer";
    let qual = if explorador { ADLT_FREQUENT } else { ADLT_RECENT };
    let l: IObjectArray = listas.GetList(qual, QUANTOS)?;
    let mut achados = vec![];
    for i in 0..l.GetCount()?.min(QUANTOS) {
        // Os que vêm como atalho são sites ou comandos, não arquivos
        let Ok(item) = l.GetAt::<IShellItem>(i) else { continue };
        let Ok(onde) = item.GetDisplayName(SIGDN_FILESYSPATH).map(|p| texto(p)) else {
            continue;
        };
        // Num disco de rede desligado, perguntar se existe demora
        if !onde.starts_with(r"\\") && !std::path::Path::new(&onde).exists() {
            continue;
        }
        let nome = item.GetDisplayName(SIGDN_NORMALDISPLAY).map(|p| texto(p)).unwrap_or_else(|_| onde.clone());
        // Um app da Loja não recebe o arquivo por aqui: abre no programa padrão dele
        let direto = caminho.starts_with(PASTA) || explorador;
        achados.push(Um {
            nome,
            programa: if direto { onde.clone() } else { caminho.into() },
            argumentos: if direto { String::new() } else { format!("\"{onde}\"") },
        });
    }
    Ok(achados)
}
unsafe fn do_programa(id: &str) -> Vec<Um> {
    let raiz = std::env::var("APPDATA").unwrap_or_default();
    let arquivo = format!(r"{raiz}\Microsoft\Windows\Recent\CustomDestinations\{:x}.customDestinations-ms", numero(id));
    let Ok(dados) = std::fs::read(arquivo) else { return vec![] };
    let l = tarefas(&dados).into_iter().filter_map(|i| tarefa(&dados[i..]).ok());
    l.take(QUANTOS as usize).collect()
}
unsafe fn tarefa(dados: &[u8]) -> Result<Um> {
    let atalho: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    let fluxo = SHCreateMemStream(Some(dados)).ok_or(E_FAIL)?;
    atalho.cast::<IPersistStream>()?.Load(&fluxo)?;
    let ate_o_fim = |t: &[u16]| String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())]);
    let (mut programa, mut argumentos) = ([0u16; 1024], [0u16; 2048]);
    atalho.GetPath(&mut programa, std::ptr::null_mut(), 0)?;
    atalho.GetArguments(&mut argumentos)?;
    let mut nome = atalho.cast::<IPropertyStore>()?.GetValue(&PKEY_Title)?.to_string();
    if nome.starts_with('@') {
        // Está dentro de um programa, na língua da pessoa
        let mut t = [0u16; 256];
        SHLoadIndirectString(&HSTRING::from(&nome), &mut t, None)?;
        nome = ate_o_fim(&t);
    }
    let programa = ate_o_fim(&programa);
    if nome.is_empty() || programa.is_empty() {
        return Err(E_FAIL.into()); // um separador, ou algo que só o Windows sabe abrir
    }
    Ok(Um {
        nome,
        programa,
        argumentos: ate_o_fim(&argumentos),
    })
}
