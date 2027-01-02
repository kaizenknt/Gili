//! O diário que o Windows mantém de cada disco NTFS: o que foi criado, apagado ou mudou de nome. Com ele, pôr uma lista
//! de arquivos em dia é reler algumas pastas, e não o disco inteiro. Não precisa de administrador: nesse caso o Windows
//! só não conta os nomes, e para nós bastam as pastas.
use std::collections::HashSet;
use windows::core::{Owned, HSTRING};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;

const SITUACAO: u32 = 0x0009_00F4; // FSCTL_QUERY_USN_JOURNAL
const LER: u32 = 0x0009_03AB; // FSCTL_READ_UNPRIVILEGED_USN_JOURNAL
/// Criado, apagado, e o nome antigo e o novo de quem mudou.
const MOTIVOS: u32 = 0x100 | 0x200 | 0x1000 | 0x2000;
/// Mais pastas que isto, reler tudo dá no mesmo.
const MUITAS: usize = 50_000;

/// Até onde o diário de um disco já foi lido.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Marca {
    pub letra: char,
    diario: u64,
    pub ponto: i64,
}
impl Marca {
    pub fn texto(&self) -> String {
        format!("{} {} {}", self.letra, self.diario, self.ponto)
    }
    pub fn de(linha: &str) -> Option<Marca> {
        let mut p = linha.split(' ');
        Some(Marca {
            letra: p.next()?.parse().ok()?,
            diario: p.next()?.parse().ok()?,
            ponto: p.next()?.parse().ok()?,
        })
    }
}
#[repr(C)]
struct Pedido {
    ponto: i64,
    motivos: u32,
    so_ao_fechar: u32,
    esperar: u64,
    quanto_esperar: u64,
    diario: u64,
    versoes: [u16; 2],
}

unsafe fn abrir(letra: char) -> Option<Owned<HANDLE>> {
    let junto = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    let raiz = HSTRING::from(format!("{letra}:\\"));
    CreateFileW(&raiz, 0, junto, None, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, None)
        .ok()
        .map(|h| Owned::new(h))
}
/// O diário, e os pontos em que ele começa e termina.
unsafe fn situacao(h: HANDLE) -> Option<(u64, i64, i64)> {
    let (mut r, mut n) = ([0u64; 10], 0);
    DeviceIoControl(h, SITUACAO, None, 0, Some(r.as_mut_ptr() as _), 80, Some(&mut n), None).ok()?;
    (n >= 24).then_some((r[0], r[1] as i64, r[2] as i64))
}
/// Nada, se este disco não tem diário.
pub fn agora(letra: char) -> Option<Marca> {
    unsafe {
        let (diario, _, ponto) = situacao(*abrir(letra)?)?;
        Some(Marca { letra, diario, ponto })
    }
}
/// As pastas em que algo entrou, saiu ou mudou de nome desde a marca, e a marca nova.
/// Nada, se o diário já não vai até lá: aí só relendo tudo.
pub fn mexidas(desde: &Marca) -> Option<(Marca, Vec<String>)> {
    unsafe {
        let h = abrir(desde.letra)?;
        let (diario, primeiro, ultimo) = situacao(*h)?;
        if diario != desde.diario || desde.ponto < primeiro || desde.ponto > ultimo {
            return None;
        }
        let (mut ponto, mut pastas) = (desde.ponto, HashSet::new());
        let mut r = vec![0u64; 8192];
        while ponto < ultimo {
            let pedido = Pedido {
                ponto,
                motivos: MOTIVOS,
                so_ao_fechar: 0,
                esperar: 0,
                quanto_esperar: 0,
                diario,
                versoes: [2, 2],
            };
            let mut n = 0;
            let tamanho = size_of::<Pedido>() as u32;
            DeviceIoControl(
                *h,
                LER,
                Some(&pedido as *const _ as _),
                tamanho,
                Some(r.as_mut_ptr() as _),
                (r.len() * 8) as u32,
                Some(&mut n),
                None,
            )
            .ok()?;
            let bytes = std::slice::from_raw_parts(r.as_ptr() as *const u8, n as usize);
            let (inicio, mut resto) = bytes.split_at_checked(8)?;
            let proximo = i64::from_le_bytes(inicio.try_into().ok()?);
            // Cada registro: o tamanho dele, a versão, o número do arquivo e o da pasta
            while resto.len() >= 24 {
                let t = u32::from_le_bytes(resto[..4].try_into().ok()?) as usize;
                pastas.insert(i64::from_le_bytes(resto[16..24].try_into().ok()?));
                resto = resto.get(t.max(24)..).unwrap_or_default();
            }
            if pastas.len() > MUITAS {
                return None;
            }
            if proximo <= ponto {
                break;
            }
            ponto = proximo;
        }
        let nomes = pastas.into_iter().filter_map(|p| caminho(*h, p)).collect();
        Some((
            Marca {
                ponto: ultimo.max(ponto),
                ..*desde
            },
            nomes,
        ))
    }
}
/// O caminho de uma pasta pelo número dela. Nada, se ela já foi apagada ou não é para nós.
unsafe fn caminho(disco: HANDLE, numero: i64) -> Option<String> {
    let qual = FILE_ID_DESCRIPTOR {
        dwSize: size_of::<FILE_ID_DESCRIPTOR>() as u32,
        Type: FileIdType,
        Anonymous: FILE_ID_DESCRIPTOR_0 { FileId: numero },
    };
    let junto = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
    let h = Owned::new(OpenFileById(disco, &qual, 0, junto, None, FILE_FLAG_BACKUP_SEMANTICS).ok()?);
    let mut nome = [0u16; 1024];
    let n = GetFinalPathNameByHandleW(*h, &mut nome, GETFINALPATHNAMEBYHANDLE_FLAGS(0)) as usize;
    let nome = String::from_utf16_lossy(nome.get(..n).filter(|n| !n.is_empty())?);
    Some(nome.strip_prefix(r"\\?\").unwrap_or(&nome).to_string())
}
