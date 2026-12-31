//! Guarda o que está solto na área de trabalho em pastas, e põe tudo de volta se a pessoa pedir.
//!
//! Quem move é o próprio Windows (`IFileOperation`): ele pede a permissão, uma vez só, para os atalhos que os
//! instaladores põem na área de trabalho de todos os usuários.
use crate::evento::{enviar, Evento};
use crate::{janelas, soltar, util};
use nucleo::dock::igual;
use nucleo::organizar::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use windows::core::*;
use windows::Win32::Storage::FileSystem::{GetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;

static OCUPADO: AtomicBool = AtomicBool::new(false);

fn historico() -> PathBuf {
    util::pasta().join("area-de-trabalho.json")
}
fn vezes() -> Vec<Vez> {
    ler(&std::fs::read_to_string(historico()).unwrap_or_default())
}
pub fn da_para_desfazer() -> bool {
    !vezes().is_empty()
}
pub fn organizar() {
    ao_lado(|| unsafe { guardar() });
}
pub fn desfazer() {
    ao_lado(|| unsafe { devolver() });
}
fn ao_lado(f: impl FnOnce() -> Result<String> + Send + 'static) {
    if OCUPADO.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        let recado = f().unwrap_or_else(|e| {
            util::anotar(&format!("área de trabalho: {e}"));
            "Não consegui organizar".into()
        });
        util::anotar(&format!("área de trabalho: {recado}"));
        OCUPADO.store(false, SeqCst);
        enviar(Evento::Organizou(recado));
        unsafe { CoUninitialize() };
    });
}
unsafe fn conhecida(id: &GUID) -> Option<PathBuf> {
    let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
    Some(crate::apps::texto(p).into())
}
fn escrito(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

unsafe fn guardar() -> Result<String> {
    let nossa = conhecida(&FOLDERID_Desktop).ok_or(Error::from_hresult(windows::Win32::Foundation::E_FAIL))?;
    let mut vez = Vez::default();
    for onde in [Some(nossa.clone()), conhecida(&FOLDERID_PublicDesktop)].into_iter().flatten() {
        let Ok(itens) = std::fs::read_dir(&onde) else { continue };
        let itens: Vec<PathBuf> = itens.flatten().map(|i| i.path()).collect();
        // Um programa solto com as partes dele do lado só funciona junto delas
        let com_partes = itens.iter().any(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")));
        for p in itens {
            let atributos = GetFileAttributesW(&HSTRING::from(p.as_path()));
            if p.is_dir() || atributos & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM).0 != 0 {
                continue; // as pastas da pessoa ficam como estão
            }
            let nome = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let tipo = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
            if tipo == "exe" && com_partes {
                continue;
            }
            let alvo = match tipo.as_str() {
                "lnk" => soltar::alvo_do_atalho(&escrito(&p)).map(|a| a.0).unwrap_or_default(),
                "url" => endereco(&p),
                _ => String::new(),
            };
            if tipo == "lnk" && Path::new(&alvo).is_dir() {
                continue; // atalho de uma pasta
            }
            let jogo = tipo == "lnk" && !alvo.is_empty() && janelas::jogo_conhecido(&alvo);
            let Some(pasta) = pasta(&Coisa { nome: nome.clone(), alvo, jogo }) else {
                continue;
            };
            let destino = nossa.join(pasta);
            let ocupado = |n: &str| {
                let d = destino.join(n);
                d.exists() || vez.movidos.iter().any(|m| igual(&m.1, &escrito(&d)))
            };
            let nome = nome_livre(&nome, ocupado);
            vez.movidos.push((escrito(&p), escrito(&destino.join(nome))));
        }
    }
    if vez.movidos.is_empty() {
        return Ok(recado(&[], 0));
    }
    for (_, para) in &vez.movidos {
        let Some(pasta) = Path::new(para).parent() else { continue };
        if !pasta.exists() {
            std::fs::create_dir_all(pasta).map_err(|_| Error::from_thread())?;
            vez.pastas.push(escrito(pasta));
        }
    }
    // Anotado antes: se algo parar no meio, ainda dá para desfazer
    let mut todas = vezes();
    todas.push(vez.clone());
    std::fs::write(historico(), gravar(&todas)).map_err(|_| Error::from_thread())?;
    let feito = mover(&vez.movidos);

    let total = vez.movidos.len();
    vez.movidos.retain(|m| Path::new(&m.1).exists() && !Path::new(&m.0).exists());
    vez.pastas.retain(|p| std::fs::remove_dir(p).is_err()); // só apaga as que ficaram vazias
    todas.pop();
    if !vez.movidos.is_empty() {
        todas.push(vez.clone());
    }
    let _ = std::fs::write(historico(), gravar(&todas));
    trocar_no_dock(&vez.movidos);
    if let Err(e) = feito {
        util::anotar(&format!("área de trabalho: nem tudo foi movido: {e}"));
    }
    Ok(recado(&vez.movidos, total - vez.movidos.len()))
}
unsafe fn devolver() -> Result<String> {
    let mut todas = vezes();
    let Some(vez) = todas.pop() else { return Ok("Nada para desfazer".into()) };
    // O que a pessoa já tirou das pastas, ou o que voltou a existir no lugar antigo, fica como está
    let livre = |m: &&(String, String)| Path::new(&m.1).exists() && !Path::new(&m.0).exists();
    let volta: Vec<(String, String)> = vez.movidos.iter().filter(livre).map(|(de, para)| (para.clone(), de.clone())).collect();
    let feito = if volta.is_empty() { Ok(()) } else { mover(&volta) };
    let (voltaram, ficaram): (Vec<_>, Vec<_>) = volta.into_iter().partition(|m| Path::new(&m.1).exists() && !Path::new(&m.0).exists());
    trocar_no_dock(&voltaram);
    for p in &vez.pastas {
        let _ = std::fs::remove_dir(p); // só sai se estiver vazia
    }
    if !ficaram.is_empty() {
        // Dá para tentar de novo
        todas.push(Vez {
            movidos: ficaram.iter().map(|(de, para)| (para.clone(), de.clone())).collect(),
            pastas: vez.pastas,
        });
    }
    let _ = std::fs::write(historico(), gravar(&todas));
    // A pessoa pode ter recusado a permissão para alguns; os outros voltaram do mesmo jeito
    if let Err(e) = feito {
        util::anotar(&format!("área de trabalho: nem tudo voltou: {e}"));
    }
    Ok(match (voltaram.len(), ficaram.len()) {
        (0, 1..) => "O Windows não deixou mover".into(),
        (n, 0) => format!("Tudo de volta ({n})"),
        (n, 1) => format!("{n} de volta, 1 ficou na pasta"),
        (n, f) => format!("{n} de volta, {f} ficaram na pasta"),
    })
}
/// Cada par é de onde sai e onde fica, já com o nome.
unsafe fn mover(pares: &[(String, String)]) -> Result<()> {
    let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
    // Sem janelas de erro nem perguntas, menos a da permissão; e, por garantia, nunca por cima de outro arquivo
    let jeito = FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOCONFIRMMKDIR | FOF_NOERRORUI | FOF_SILENT | FOF_RENAMEONCOLLISION;
    op.SetOperationFlags(jeito | FOFX_SHOWELEVATIONPROMPT)?;
    for (de, para) in pares {
        let para = Path::new(para);
        let (Some(pasta), Some(nome)) = (para.parent(), para.file_name()) else { continue };
        let item: Result<IShellItem> = SHCreateItemFromParsingName(&HSTRING::from(de.as_str()), None);
        let destino: Result<IShellItem> = SHCreateItemFromParsingName(&HSTRING::from(pasta), None);
        if let (Ok(i), Ok(d)) = (item, destino) {
            op.MoveItem(&i, &d, &HSTRING::from(nome), None)?;
        }
    }
    op.PerformOperations()
}
/// O dock pode ter fixado um atalho que mudou de lugar.
fn trocar_no_dock(movidos: &[(String, String)]) {
    let novo = |c: &str| movidos.iter().find(|m| igual(&m.0, c)).map(|m| m.1.clone());
    let json = std::fs::read_to_string(util::pasta().join("config.json")).unwrap_or_default();
    let tem = nucleo::dock::Dados::ler(&json).is_some_and(|d| d.fixados_soltos().iter().any(|f| novo(&f.caminho).is_some()));
    if tem {
        util::mudar_config(|d| {
            let trocar = |f: &mut nucleo::dock::ItemDock| {
                if let Some(n) = novo(&f.caminho) {
                    f.caminho = n;
                }
            };
            for f in &mut d.dock_fixados {
                trocar(f);
                f.itens.iter_mut().for_each(trocar);
            }
        });
    }
}
/// O que um atalho da internet abre.
fn endereco(p: &Path) -> String {
    let texto = std::fs::read(p).unwrap_or_default();
    let texto = String::from_utf8_lossy(&texto);
    let linha = texto.lines().find_map(|l| l.trim().strip_prefix("URL="));
    linha.unwrap_or_default().to_string()
}
