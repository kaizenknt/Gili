//! Abrir sozinha quando a pessoa entra no Windows.
//! Instalada (em C:\Windows\Ilha), quem abre é o que o instalador ou a ISO deixaram, para todos os usuários, com
//! `--ao-ligar`: a escolha desta pessoa fica no config.json e a ilha sai na hora se ela não quer. Fora dali, é uma linha
//! no registro do próprio usuário.
//! O Windows só chega a essas entradas segundos depois de mostrar a área de trabalho. Por isso há também uma tarefa da
//! pessoa (não precisa de administrador), que abre a ilha no instante em que ela entra; as outras ficam de reserva, e a
//! segunda ilha a abrir sai na hora.
use crate::util;
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Foundation::VARIANT_TRUE;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_ALL, COINIT_MULTITHREADED};
use windows::Win32::System::Registry::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;

pub const AO_LIGAR: &str = "--ao-ligar";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// O que a pessoa desligou no Gerenciador de Tarefas ou nas Configurações.
const APROVADOS: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NOME: PCWSTR = w!("Ilha");

fn instalada() -> bool {
    let eu = std::env::current_exe().unwrap_or_default().to_string_lossy().to_lowercase();
    let pasta = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join("Ilha");
    eu.starts_with(&format!("{}\\", pasta.to_string_lossy().to_lowercase()))
}
fn linha() -> String {
    format!("\"{}\" {AO_LIGAR}", std::env::current_exe().unwrap_or_default().display())
}
/// Ao entrar no Windows: é para seguir abrindo?
pub fn pode_abrir() -> bool {
    quer() && (instalada() || !barrada())
}
/// A pessoa não desligou.
fn quer() -> bool {
    let t = std::fs::read_to_string(util::pasta().join("config.json")).unwrap_or_default();
    let v: serde_json::Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).unwrap_or_default();
    v["AbrirAoLigar"].as_bool() != Some(false)
}
fn barrada() -> bool {
    let (mut dados, mut n) = ([0u8; 12], 12u32);
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(APROVADOS),
            NOME,
            RRF_RT_REG_BINARY,
            None,
            Some(dados.as_mut_ptr() as _),
            Some(&mut n),
        )
    };
    r.is_ok() && dados[0] & 1 == 1
}
pub fn ligado() -> bool {
    quer() && (instalada() || util::ler_texto(RUN, "Ilha").is_some_and(|t| t.eq_ignore_ascii_case(&linha())) && !barrada())
}
/// Devolve se deu certo.
pub fn mudar(sim: bool) -> bool {
    util::mudar_json(|v| v["AbrirAoLigar"] = sim.into());
    unsafe {
        let (run, aprovados) = (HSTRING::from(RUN), HSTRING::from(APROVADOS));
        if sim && !instalada() {
            let t: Vec<u16> = linha().encode_utf16().chain([0]).collect();
            let r = RegSetKeyValueW(HKEY_CURRENT_USER, &run, NOME, REG_SZ.0, Some(t.as_ptr() as _), t.len() as u32 * 2);
            if r.is_err() {
                util::anotar(&format!("abrir ao ligar: {:?}", r));
            }
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &aprovados, NOME);
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, &run, NOME);
        }
    }
    arrumar();
    ligado() == sim
}

/// Deixa a tarefa de acordo com a escolha da pessoa.
pub fn arrumar() {
    std::thread::spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Err(e) = arrumar_tarefa(ligado()) {
            util::anotar(&format!("tarefa de abrir ao entrar: {e}")); // fica a entrada de sempre
        }
    });
}
unsafe fn arrumar_tarefa(sim: bool) -> Result<()> {
    let servico: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_ALL)?;
    let nada = VARIANT::default();
    servico.Connect(&nada, &nada, &nada, &nada)?;
    let pasta = servico.GetFolder(&BSTR::from("\\"))?;
    let pessoa = std::env::var("USERNAME").unwrap_or_default();
    let nome = BSTR::from(format!("Ilha ao entrar ({pessoa})"));
    let atual = pasta.GetTask(&nome).ok();
    if !sim {
        return atual.map_or(Ok(()), |_| pasta.DeleteTask(&nome, 0));
    }
    let eu = std::env::current_exe().unwrap_or_default();
    let eu = trocar(&eu.to_string_lossy());
    if let Some(t) = atual {
        // Já é esta; se a pessoa a desativou no Agendador, fica como ela deixou
        if t.Xml()?.to_string().contains(&format!("<Command>{eu}</Command>")) || t.Enabled()? != VARIANT_TRUE {
            return Ok(());
        }
    }
    let dominio = std::env::var("USERDOMAIN").unwrap_or_default();
    let quem = trocar(&format!("{dominio}\\{pessoa}"));
    // A prioridade de uma tarefa comum é 7, abaixo de todos os programas; 4 é a normal
    let xml = format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Abre a ilha assim que você entra no Windows. Para desligar: botão direito na ilha, Abrir ao ligar o Windows.</Description></RegistrationInfo>
<Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{quem}</UserId></LogonTrigger></Triggers>
<Principals><Principal id="Author"><UserId>{quem}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>4</Priority></Settings>
<Actions Context="Author"><Exec><Command>{eu}</Command><Arguments>{AO_LIGAR}</Arguments></Exec></Actions>
</Task>"#
    );
    pasta.RegisterTask(&nome, &BSTR::from(xml), TASK_CREATE_OR_UPDATE.0, &nada, &nada, TASK_LOGON_INTERACTIVE_TOKEN, &nada)?;
    util::anotar("a ilha vai abrir assim que a pessoa entrar no Windows");
    Ok(())
}
fn trocar(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}
