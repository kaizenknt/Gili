//! O ícone lido direto do arquivo em que ele está.
//!
//! Quando se pede a imagem ao Windows (`IShellItemImageFactory`), ele guarda cada uma, em 256 px, até o programa fechar.
//! Aqui ele só diz *onde* o ícone está; ler, escolher o tamanho e reduzir é por nossa conta, e nada fica guardado.
//! Os apps da Loja ficam de fora: neles o Windows escolhe a versão certa para o tema claro ou escuro.
//!
//! Adaptado do Lumbak (crates/platform/src/icons.rs), https://github.com/Joansitoh/lumbak
//!
//! MIT License. Copyright (c) 2026 Joansitoh and lumbak contributors
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
//! copies of the Software, and to permit persons to whom the Software is
//! furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
//! SOFTWARE.
use crate::midia::Capa;
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::EnhancedStorage::PKEY_Link_TargetParsingPath;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::UI::Shell::*;

/// How an .ico file starts.
const ICO: [u8; 4] = [0, 0, 1, 0];
const RT_ICON: PCWSTR = PCWSTR(3 as _);
const RT_GROUP_ICON: PCWSTR = PCWSTR(14 as _);
/// Uma imagem é lida inteira; maior que isto não é um ícone.
const MAIOR: u64 = 16 << 20;

/// `px`: o lado maior; menor só quando o arquivo não tem um desse tamanho. `None`: não achou, e quem chamou tenta de
/// outro jeito. Precisa de COM na thread.
pub fn icone(caminho: &str, px: u32) -> Option<Capa> {
    if px == 0 || caminho.contains('!') {
        return None;
    }
    if ["exe", "dll", "ico"].contains(&extension(caminho).as_str()) && Path::new(caminho).is_absolute() {
        return file_icon(caminho, 0, px);
    }
    shell_icon(caminho, px)
}

fn extension(path: &str) -> String {
    Path::new(path).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

fn until_nul(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}

/// Whatever the shell can name: where it says the icon is, else its target's, else its file type's.
fn shell_icon(name: &str, px: u32) -> Option<Capa> {
    let item: IShellItem2 = unsafe { SHCreateItemFromParsingName(&HSTRING::from(name), None) }.ok()?;
    if let Some(i) = location(&item).and_then(|(file, index)| file_icon(&file, index, px)) {
        return Some(i);
    }
    let target = unsafe {
        item.GetString(&PKEY_Link_TargetParsingPath).ok().and_then(|p| {
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            s.filter(|s| !s.is_empty())
        })
    };
    let file = target.as_deref().unwrap_or(name);
    file_icon(file, 0, px).or_else(|| {
        let (file, index) = type_location(file)?;
        file_icon(&file, index, px)
    })
}

fn location(item: &IShellItem2) -> Option<(String, i32)> {
    let (mut buf, mut index, mut flags) = ([0u16; 1024], 0, 0);
    unsafe {
        let x: IExtractIconW = item.BindToHandler(None, &BHID_SFUIObject).ok()?;
        x.GetIconLocation(GIL_FORSHELL, &mut buf, &mut index, &mut flags).ok()?;
    }
    let mut file = until_nul(&buf);
    if file.starts_with("file:") {
        // Links to the web and to Steam's games.
        let mut len = buf.len() as u32;
        let mut out = [0u16; 1024];
        unsafe { PathCreateFromUrlW(&HSTRING::from(&file), PWSTR(out.as_mut_ptr()), &mut len, 0) }.ok()?;
        file = until_nul(&out);
    }
    // "Not a file name" still names the program; its index is then the shell's own number, not one of the file's.
    Some((file, if flags & GIL_NOTFILENAME != 0 { 0 } else { index }))
}

/// Where the icon of `file`'s type is: by its extension, or by the scheme of a link.
fn type_location(file: &str) -> Option<(String, i32)> {
    match file.split_once("://") {
        Some((scheme, _)) => kind_location(scheme),
        None => kind_location(&format!(".{}", Path::new(file).extension()?.to_string_lossy())),
    }
}

fn kind_location(kind: &str) -> Option<(String, i32)> {
    let (mut buf, mut len) = ([0u16; 1024], 1024);
    unsafe {
        AssocQueryStringW(
            ASSOCF_INIT_IGNOREUNKNOWN,
            ASSOCSTR_DEFAULTICON,
            &HSTRING::from(kind),
            None,
            Some(PWSTR(buf.as_mut_ptr())),
            &mut len,
        )
    }
    .ok()
    .ok()?;
    let s = until_nul(&buf);
    if s.starts_with('@') {
        return Some((indirect(&s)?, 0)); // a packaged app's picture
    }
    Some(match s.rsplit_once(',') {
        Some((f, i)) => (f.trim_matches('"').to_string(), i.trim().parse().unwrap_or(0)),
        None => (s.trim_matches('"').to_string(), 0),
    })
}

/// `@{package?ms-resource://...}` -> the file `resources.pri` has for this screen and language.
fn indirect(reference: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    unsafe { SHLoadIndirectString(&HSTRING::from(reference), &mut buf, None) }.ok()?;
    Some(until_nul(&buf))
}

/// Icon `index` of `file`: the nth, or the one with id `-index`. A picture has one.
fn file_icon(file: &str, index: i32, px: u32) -> Option<Capa> {
    use std::io::Read;
    let file = expand(file);
    let mut head = [0u8; 4];
    std::fs::File::open(&file).ok()?.read_exact(&mut head).ok()?;
    if !head.starts_with(b"MZ") {
        // By content: Windows Installer keeps its shortcuts' icons as .ico files named .exe.
        return if head == ICO || ["png", "jpg", "jpeg", "bmp", "gif", "webp"].contains(&extension(&file).as_str()) {
            let cabe = std::fs::metadata(&file).ok()?.len() <= MAIOR;
            decode(&cabe.then(|| std::fs::read(&file).ok())??, px)
        } else {
            None
        };
    }
    // The icons of Windows' own files are in a .mun apart since Windows 10 1903; the loader goes there by itself.
    group_icon(&file, index, px)
}

/// `%windir%\x` -> `C:\Windows\x`.
fn expand(path: &str) -> String {
    let mut parts = path.split('%');
    let mut out = parts.next().unwrap_or_default().to_string();
    while let Some(name) = parts.next() {
        match (std::env::var(name), parts.next()) {
            (Ok(v), Some(rest)) => out.extend([v.as_str(), rest]),
            _ => return path.to_string(), // a % that is part of a name
        }
    }
    out
}

/// A file mapped to read its resources, for as long as this lives.
struct Module(HMODULE);

impl Drop for Module {
    fn drop(&mut self) {
        _ = unsafe { FreeLibrary(self.0) };
    }
}

impl Module {
    fn resource(&self, name: PCWSTR, kind: PCWSTR) -> Option<&[u8]> {
        unsafe {
            let r = FindResourceW(Some(self.0), name, kind);
            if r.is_invalid() {
                return None;
            }
            let (data, len) = (LockResource(LoadResource(Some(self.0), r).ok()?), SizeofResource(Some(self.0), r));
            (!data.is_null()).then(|| std::slice::from_raw_parts(data as *const u8, len as usize))
        }
    }

    /// The name of the nth icon group; `Err` holds a name that is text.
    fn nth_group(&self, n: usize) -> Option<std::result::Result<u16, Vec<u16>>> {
        type Find = (usize, Option<std::result::Result<u16, Vec<u16>>>);
        unsafe extern "system" fn each(_: HMODULE, _: PCWSTR, name: PCWSTR, find: isize) -> BOOL {
            let (left, found) = unsafe { &mut *(find as *mut Find) };
            if *left == 0 {
                let id = name.0 as usize;
                *found = Some(if id >> 16 == 0 {
                    Ok(id as u16)
                } else {
                    Err(unsafe { name.as_wide() }.iter().copied().chain([0]).collect())
                });
                return false.into();
            }
            *left -= 1;
            true.into()
        }
        let mut find: Find = (n, None);
        _ = unsafe { EnumResourceNamesW(Some(self.0), RT_GROUP_ICON, Some(each), &raw mut find as isize) };
        find.1
    }
}

fn group_icon(file: &str, index: i32, px: u32) -> Option<Capa> {
    let m = Module(unsafe { LoadLibraryExW(&HSTRING::from(file), None, LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE) }.ok()?);
    let name = if index < 0 {
        Ok(index.unsigned_abs() as u16)
    } else {
        m.nth_group(index as usize)?
    };
    let name = match &name {
        Ok(id) => PCWSTR(*id as usize as _),
        Err(text) => PCWSTR(text.as_ptr()),
    };
    // GRPICONDIR: 6 bytes, then entries of 14: an .ico's, with the image's id where that one has its offset.
    let dir = m.resource(name, RT_GROUP_ICON)?;
    let e = best_entry(dir, 14, px)?;
    let image = m.resource(PCWSTR(u16::from_le_bytes([e[12], e[13]]) as usize as _), RT_ICON)?;
    decode_image(e, image, px)
}

/// The entry of an icon directory to show at `px`: of those big enough the one with most colours, then the smallest;
/// else the biggest.
fn best_entry(dir: &[u8], size: usize, px: u32) -> Option<&[u8]> {
    let count = u16::from_le_bytes([*dir.get(4)?, *dir.get(5)?]) as usize;
    dir[6..].chunks_exact(size).take(count).min_by_key(|e| {
        let w = if e[0] == 0 { 256 } else { e[0] as u32 };
        // Some editors leave the depth at 0: with no palette either, it is a full colour one.
        let bits = match u16::from_le_bytes([e[6], e[7]]) {
            0 if e[2] == 0 => 32,
            b => b as u32,
        };
        if w >= px {
            (false, u32::MAX - bits, w)
        } else {
            (true, u32::MAX - w, u32::MAX - bits)
        }
    })
}

/// One image of an icon group or an .ico, as an .ico with only that one.
fn decode_image(entry: &[u8], image: &[u8], px: u32) -> Option<Capa> {
    if image.starts_with(b"\x89PNG") {
        return pixels(image, px);
    }
    let mut ico = vec![0, 0, 1, 0, 1, 0];
    ico.extend(&entry[..8]);
    ico.extend((image.len() as u32).to_le_bytes());
    ico.extend(22u32.to_le_bytes());
    ico.extend(image);
    pixels(&ico, px)
}

/// A whole picture file. Of an .ico, the best image in it.
fn decode(file: &[u8], px: u32) -> Option<Capa> {
    if !file.starts_with(&ICO) {
        return pixels(file, px);
    }
    let e = best_entry(file, 16, px)?;
    let at = |i: usize| u32::from_le_bytes(e[i..i + 4].try_into().unwrap()) as usize;
    decode_image(e, file.get(at(12)..at(12).checked_add(at(8))?)?, px)
}

/// Lida pelo Windows (WIC) e reduzida, se for maior que `px`.
fn pixels(arquivo: &[u8], px: u32) -> Option<Capa> {
    unsafe {
        let wic = crate::icones::fabrica().ok()?;
        let entrada = wic.CreateStream().ok()?;
        entrada.InitializeFromMemory(arquivo).ok()?;
        let leitor = wic.CreateDecoderFromStream(&entrada, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?;
        // A transparência entra antes de reduzir: a cor do que não se vê não pode vazar para as bordas
        let imagem = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &leitor.GetFrame(0).ok()?).ok()?;
        crate::icones::ate(&wic, &imagem, px).ok()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn escolhe_o_melhor_tamanho() {
        let um = |lado: u8, bits: u8| [lado, lado, 0, 0, 1, 0, bits, 0, 0, 0, 0, 0, 1, 0];
        let mut d = vec![0, 0, 1, 0, 3, 0];
        [um(16, 32), um(48, 32), um(0, 32)].iter().for_each(|e| d.extend(e));
        assert_eq!([16, 40, 96].map(|px| best_entry(&d, 14, px).unwrap()[0]), [16, 48, 0]);
    }
}
