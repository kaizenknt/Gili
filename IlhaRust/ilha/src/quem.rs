//! Quem está usando um arquivo que não se deixa apagar ou mover. Quem responde é o Gerenciador de Reinicialização do Windows.
use crate::evento::{enviar, Evento};
use crate::rapido::Novidade;
use crate::util::{self, Comando};
use crate::{abertas, programas, socorro};
use std::path::Path;
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::RestartManager::*;

/// De uma pasta, olha até tantos arquivos.
const MUITOS: usize = 2000;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Quem {
    pub pid: u32,
    pub nome: String,
    pub caminho: String,
    /// Vazio: não se fecha por aqui.
    pub botao: &'static str,
}
#[derive(Clone, Default)]
pub struct Estado {
    pub arquivos: Vec<String>,
    pub procurando: bool,
    pub quem: Vec<Quem>,
    pub erro: bool,
    /// A pasta é grande demais para olhar tudo.
    pub so_parte: bool,
    vez: u32,
}
static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
fn com<T>(f: impl FnOnce(&mut Estado) -> T) -> T {
    f(ESTADO.lock().unwrap_or_else(|x| x.into_inner()).get_or_insert_default())
}
pub fn como_esta() -> Estado {
    com(|e| e.clone())
}
/// Soltaram estes arquivos.
pub fn receber(arquivos: Vec<String>) {
    com(|e| (e.arquivos, e.quem) = (arquivos, vec![]));
    procurar();
    util::pedir(Comando::Quem);
}
pub fn procurar() {
    let (arquivos, vez) = com(|e| {
        e.vez += 1;
        e.procurando = true;
        (e.arquivos.clone(), e.vez)
    });
    std::thread::spawn(move || {
        let mut l = vec![];
        for a in &arquivos {
            juntar(Path::new(a), &mut l);
        }
        let r = usando(&l);
        com(|e| {
            if e.vez == vez {
                (e.procurando, e.erro, e.so_parte) = (false, r.is_err(), l.len() >= MUITOS);
                // A quem já se pediu com jeito e continua ali, só à força
                let pediu = |pid: u32| e.quem.iter().any(|q| q.pid == pid && q.botao == "Fechando");
                e.quem = r
                    .unwrap_or_default()
                    .into_iter()
                    .map(|q| if pediu(q.pid) { Quem { botao: "Forçar", ..q } } else { q })
                    .collect();
            }
        });
        enviar(Evento::Rapido(Novidade::Mudou(Comando::Quem)));
    });
}
/// Os arquivos de uma pasta; atalhos para outras pastas não são seguidos.
fn juntar(c: &Path, l: &mut Vec<HSTRING>) {
    if l.len() >= MUITOS {
        return;
    }
    if c.is_symlink() || !c.is_dir() {
        return l.push(HSTRING::from(c.as_os_str()));
    }
    for f in std::fs::read_dir(c).into_iter().flatten().flatten() {
        juntar(&f.path(), l);
    }
}
fn usando(arquivos: &[HSTRING]) -> Result<Vec<Quem>> {
    struct Sessao(u32);
    impl Drop for Sessao {
        fn drop(&mut self) {
            let _ = unsafe { RmEndSession(self.0) };
        }
    }
    unsafe {
        let mut n = 0;
        let mut chave = [0u16; 64];
        RmStartSession(&mut n, None, PWSTR(chave.as_mut_ptr())).ok()?;
        let s = Sessao(n);
        let nomes: Vec<PCWSTR> = arquivos.iter().map(|a| PCWSTR(a.as_ptr())).collect();
        RmRegisterResources(s.0, Some(&nomes), None, None).ok()?;
        let mut achados: Vec<RM_PROCESS_INFO> = vec![];
        // Entre perguntar quantos são e buscar a lista, pode aparecer mais um
        for _ in 0..4 {
            let (mut falta, mut tem, mut motivo) = (0, achados.len() as u32, 0);
            let lugar = (!achados.is_empty()).then_some(achados.as_mut_ptr());
            match RmGetList(s.0, &mut falta, &mut tem, lugar, &mut motivo) {
                ERROR_MORE_DATA => achados.resize(falta as usize + 4, Default::default()),
                r => {
                    r.ok()?;
                    achados.truncate(tem as usize);
                    break;
                }
            }
        }
        let com_janela: Vec<u32> = abertas::listar().iter().map(|j| abertas::processo_de(j.h)).collect();
        let nossos = [std::process::id(), util::processo_principal()];
        let um = |p: &RM_PROCESS_INFO| {
            let pid = p.Process.dwProcessId;
            let caminho = programas::caminho(pid).unwrap_or_default();
            let nome = p.strAppName;
            let nome = String::from_utf16_lossy(&nome[..nome.iter().position(|c| *c == 0).unwrap_or(nome.len())]);
            Quem {
                pid,
                nome: if caminho.is_empty() { nome } else { programas::nome_do_arquivo(&caminho) },
                botao: match () {
                    _ if nossos.contains(&pid) || caminho.is_empty() || !socorro::da_para_fechar(pid) => "",
                    _ if com_janela.contains(&pid) => "Fechar",
                    _ => "Forçar",
                },
                caminho,
            }
        };
        Ok(achados.iter().filter(|p| p.Process.dwProcessId != 0).map(um).collect())
    }
}
pub fn fechar(i: usize) {
    let Some(q) = com(|e| {
        let q = e.quem.get_mut(i)?;
        let antes = q.clone();
        if !q.botao.is_empty() {
            q.botao = "Fechando";
        }
        Some(antes)
    }) else {
        return;
    };
    std::thread::spawn(move || {
        match q.botao {
            "Fechar" => socorro::pedir_para_fechar(&[q.pid]),
            "Forçar" => programas::encerrar(&[q.pid]),
            _ => return,
        }
        std::thread::sleep(std::time::Duration::from_millis(1500));
        procurar();
    });
}
