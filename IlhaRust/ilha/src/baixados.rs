//! Um download que acabou de chegar à pasta Downloads. Dorme até o Windows avisar que um nome mudou nela.
use crate::evento::{enviar, Evento};
use crate::{icones, paineis};
use nucleo::baixados::chegou;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;

pub fn vigiar() {
    std::thread::spawn(|| unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let pasta = paineis::pasta_de_downloads();
        let junto = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
        let nome = HSTRING::from(pasta.as_str());
        let Ok(h) = CreateFileW(&nome, FILE_LIST_DIRECTORY.0, junto, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None) else {
            return;
        };
        let (mut b, mut n) = ([0u32; 1024], 0); // o Windows pede o alinhamento de 4 bytes
        while ReadDirectoryChangesW(h, b.as_mut_ptr() as _, 4096, false, FILE_NOTIFY_CHANGE_FILE_NAME, Some(&mut n), None, None).is_ok() {
            for novo in trocas(&b[..(n as usize / 4).min(1024)]).into_iter().filter(|t| chegou(&t.0, &t.1)).map(|t| t.1) {
                let arquivo = Path::new(&pasta).join(&novo);
                // Os navegadores também trocam nomes do que foi cancelado ou apagado logo em seguida
                if arquivo.is_file() {
                    let arquivo = arquivo.to_string_lossy().into_owned();
                    let imagem = icones::agora(&arquivo, 160);
                    enviar(Evento::Baixou(arquivo, imagem));
                }
            }
        }
        let _ = CloseHandle(h);
    });
}
/// O nome de antes e o de depois de cada arquivo renomeado (FILE_NOTIFY_INFORMATION).
fn trocas(b: &[u32]) -> Vec<(String, String)> {
    let (mut l, mut antes, mut i) = (vec![], String::new(), 0);
    while let Some([proximo, acao, tamanho]) = b.get(i..i + 3) {
        let letras = (*tamanho as usize).div_ceil(2);
        let nome: Vec<u16> = b[i + 3..].iter().flat_map(|d| [*d as u16, (d >> 16) as u16]).take(letras).collect();
        let nome = String::from_utf16_lossy(&nome);
        match FILE_ACTION(*acao) {
            FILE_ACTION_RENAMED_OLD_NAME => antes = nome,
            FILE_ACTION_RENAMED_NEW_NAME => l.push((std::mem::take(&mut antes), nome)),
            _ => {}
        }
        if *proximo == 0 {
            break;
        }
        i += *proximo as usize / 4;
    }
    l
}
