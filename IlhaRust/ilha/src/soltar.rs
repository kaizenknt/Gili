//! Receber o que é arrastado para o dock e para a ilha: arquivos, atalhos, pastas e apps do menu Iniciar.
use crate::evento::{enviar, Evento, NoDock};
use crate::programas::sem_extensao;
use crate::util::anotar;
use nucleo::dock::ItemDock;
use std::cell::Cell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Destino {
    Dock,
    Ilha,
}
impl Destino {
    fn passando(self, sim: bool) {
        enviar(match self {
            Destino::Dock => Evento::Dock(NoDock::Arrastando(sim)),
            Destino::Ilha => Evento::Arrastando(sim),
        });
    }
}

#[implement(IDropTarget)]
struct Alvo {
    aceita: Cell<bool>,
    /// Onde o mouse estava da última vez que se contou.
    onde: Cell<(i32, i32)>,
    destino: Destino,
}
impl Alvo_Impl {
    /// Usa um efeito que quem arrasta permite: o menu Iniciar, por exemplo, não aceita "copiar".
    unsafe fn responder(&self, efeito: *mut DROPEFFECT) {
        let podem = *efeito;
        *efeito = match () {
            _ if !self.aceita.get() => DROPEFFECT_NONE,
            _ if podem.contains(DROPEFFECT_LINK) => DROPEFFECT_LINK,
            _ if podem.contains(DROPEFFECT_COPY) => DROPEFFECT_COPY,
            _ => podem,
        };
    }
}
impl IDropTarget_Impl for Alvo_Impl {
    fn DragEnter(&self, dados: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, efeito: *mut DROPEFFECT) -> Result<()> {
        let lista = unsafe { RegisterClipboardFormatW(w!("Shell IDList Array")) } as u16;
        let tem = |formato| dados.as_ref().is_some_and(|d| unsafe { d.QueryGetData(&formato_de(formato)) }.is_ok());
        self.aceita.set(tem(CF_HDROP.0) || tem(lista));
        if self.aceita.get() {
            self.destino.passando(true);
        }
        unsafe { self.responder(efeito) };
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, ponto: &POINTL, efeito: *mut DROPEFFECT) -> Result<()> {
        let agora = (ponto.x, ponto.y);
        if self.aceita.get() && self.onde.replace(agora) != agora {
            enviar(match self.destino {
                Destino::Dock => Evento::Dock(NoDock::ArrastandoEm(agora.0, agora.1)),
                Destino::Ilha => Evento::ArrastandoEm(agora.0),
            });
        }
        unsafe { self.responder(efeito) };
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.destino.passando(false);
        Ok(())
    }
    fn Drop(&self, dados: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, ponto: &POINTL, efeito: *mut DROPEFFECT) -> Result<()> {
        self.destino.passando(false);
        unsafe { self.responder(efeito) };
        if let Some(d) = dados.as_ref() {
            // Antes de voltar: depois disso, quem arrastou pode jogar os dados fora
            enviar(match self.destino {
                Destino::Dock => Evento::Dock(NoDock::Soltaram(unsafe { ler(d) }, ponto.x, ponto.y)),
                Destino::Ilha => Evento::Soltaram(unsafe { caminhos(d) }, ponto.x),
            });
        }
        Ok(())
    }
}

fn formato_de(formato: u16) -> FORMATETC {
    FORMATETC {
        cfFormat: formato,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

/// Liga o arrastar numa janela.
pub fn aceitar(h: HWND, destino: Destino) {
    unsafe {
        // Rodando como administrador, o Windows barra o jeito moderno vindo de programas comuns; o antigo pode ser liberado
        const COPIA: u32 = 0x0049; // WM_COPYGLOBALDATA, que os cabeçalhos do Windows não trazem
        let administrador = IsUserAnAdmin().as_bool();
        if administrador {
            for m in [WM_DROPFILES, WM_COPYDATA, COPIA] {
                let _ = ChangeWindowMessageFilterEx(h, m, MSGFLT_ALLOW, None);
            }
        }
        let alvo: IDropTarget = Alvo {
            aceita: Cell::new(false),
            onde: Cell::default(),
            destino,
        }
        .into();
        let registro = if administrador { Err(E_ACCESSDENIED.into()) } else { RegisterDragDrop(h, &alvo) };
        if let (Err(e), Destino::Dock) = (registro, destino) {
            anotar(&format!("arrastar para o dock pelo jeito antigo ({e})"));
            DragAcceptFiles(h, true);
        }
    }
}
pub fn recusar(h: HWND) {
    let _ = unsafe { RevokeDragDrop(h) };
}

unsafe fn ler(dados: &IDataObject) -> Vec<ItemDock> {
    let itens = pela_lista(dados).unwrap_or_default();
    if !itens.is_empty() {
        return itens;
    }
    com_a_lista(dados, |d| arquivos_de(d)).unwrap_or_default()
}
/// Com o nome que o Windows mostra. Serve também para os apps da Loja, que não são arquivos.
unsafe fn pela_lista(dados: &IDataObject) -> Result<Vec<ItemDock>> {
    const APPS: &str = "::{4234D49B-0245-4DF3-B780-3893943456E1}\\";
    let lista: IShellItemArray = SHCreateShellItemArrayFromDataObject(dados)?;
    let mut itens = vec![];
    for i in 0..lista.GetCount()?.min(50) {
        let item = lista.GetItemAt(i)?;
        let nome = |tipo| -> Option<String> {
            let t = item.GetDisplayName(tipo).ok()?;
            let s = t.to_string().ok();
            CoTaskMemFree(Some(t.0 as _));
            s.filter(|s| !s.is_empty())
        };
        let mostrado = nome(SIGDN_NORMALDISPLAY).unwrap_or_default();
        if let Some(arquivo) = nome(SIGDN_FILESYSPATH) {
            itens.push(resolver(arquivo, Some(mostrado)));
        } else if let Some(endereco) = nome(SIGDN_DESKTOPABSOLUTEPARSING) {
            let app = endereco.get(..APPS.len()).is_some_and(|c| c.eq_ignore_ascii_case(APPS));
            itens.push(ItemDock {
                nome: mostrado,
                caminho: if app { format!(r"shell:AppsFolder\{}", &endereco[APPS.len()..]) } else { endereco },
                ..Default::default()
            });
        }
    }
    Ok(itens)
}
/// O jeito antigo (WM_DROPFILES): os arquivos e onde caíram, na janela.
pub unsafe fn pelo_jeito_antigo(d: HDROP) -> (Vec<ItemDock>, i32, i32) {
    let mut p = POINT::default();
    let _ = DragQueryPoint(d, &mut p);
    let itens = arquivos_de(d);
    DragFinish(d);
    (itens, p.x, p.y)
}
unsafe fn arquivos_de(d: HDROP) -> Vec<ItemDock> {
    nomes_de(d).into_iter().map(|c| resolver(c, None)).collect()
}
unsafe fn nomes_de(d: HDROP) -> Vec<String> {
    let quantos = DragQueryFileW(d, u32::MAX, None).min(50);
    (0..quantos)
        .map(|i| {
            let mut t = vec![0u16; DragQueryFileW(d, i, None) as usize + 1];
            let n = DragQueryFileW(d, i, Some(&mut t)) as usize;
            String::from_utf16_lossy(&t[..n])
        })
        .collect()
}
/// Só os arquivos, como estão: na gaveta um atalho continua sendo atalho.
unsafe fn caminhos(dados: &IDataObject) -> Vec<String> {
    com_a_lista(dados, |d| nomes_de(d)).unwrap_or_default()
}
unsafe fn com_a_lista<T>(dados: &IDataObject, f: impl Fn(HDROP) -> T) -> Option<T> {
    let mut meio = dados.GetData(&formato_de(CF_HDROP.0)).ok()?;
    let memoria = meio.u.hGlobal;
    let arquivos = HDROP(GlobalLock(memoria));
    let r = (!arquivos.is_invalid()).then(|| f(arquivos));
    let _ = GlobalUnlock(memoria);
    ReleaseStgMedium(&mut meio);
    r
}

/// Atalhos viram o programa de verdade; o resto é fixado como está.
fn resolver(caminho: String, nome: Option<String>) -> ItemDock {
    let minusculo = caminho.to_lowercase();
    let nome = nome.filter(|n| !n.is_empty());
    if minusculo.ends_with(".lnk") {
        let nome = nome.unwrap_or_else(|| sem_extensao(&caminho));
        let alvo = unsafe { alvo_do_atalho(&caminho) }.ok().filter(|a| std::path::Path::new(&a.0).is_file());
        let (caminho, argumentos) = alvo.unwrap_or((caminho, String::new())); // atalho de app da Loja: abre o próprio atalho
        return ItemDock {
            nome,
            caminho,
            argumentos,
            ..Default::default()
        };
    }
    let nome = if minusculo.ends_with(".exe") {
        crate::programas::nome_do_arquivo(&caminho)
    } else {
        nome.unwrap_or_else(|| sem_extensao(&caminho))
    };
    ItemDock {
        nome,
        caminho,
        ..Default::default()
    }
}
pub unsafe fn alvo_do_atalho(caminho: &str) -> Result<(String, String)> {
    let atalho: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    atalho.cast::<IPersistFile>()?.Load(&HSTRING::from(caminho), STGM_READ)?;
    let texto = |t: &[u16]| String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())]);
    let (mut alvo, mut argumentos) = ([0u16; 1024], [0u16; 1024]);
    atalho.GetPath(&mut alvo, std::ptr::null_mut(), 0)?;
    atalho.GetArguments(&mut argumentos)?;
    Ok((texto(&alvo), texto(&argumentos)))
}
