//! O ícone perto do relógio do Windows, nos estilos que mantêm a barra de tarefas normal.
use crate::evento::{enviar, Evento};
use crate::reserva;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const AVISO: u32 = WM_APP + 2;

pub struct Bandeja {
    pub janela: HWND,
    icone: HICON,
}

unsafe extern "system" fn janela(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        AVISO => match l.0 as u32 & 0xFFFF {
            WM_LBUTTONUP => enviar(Evento::Bandeja(false)),
            WM_RBUTTONUP => enviar(Evento::Bandeja(true)),
            _ => {}
        },
        // O Explorador reiniciou: o ícone precisa ser posto de novo
        _ if reserva::explorador_reiniciou(m) => enviar(Evento::BandejaSumiu),
        _ => return DefWindowProcW(h, m, w, l),
    }
    LRESULT(0)
}

impl Bandeja {
    pub fn nova() -> Result<Bandeja> {
        unsafe {
            let instancia = GetModuleHandleW(None)?;
            let classe = w!("Ilha.Bandeja");
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(janela),
                hInstance: instancia.into(),
                lpszClassName: classe,
                ..Default::default()
            });
            let janela = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                classe,
                w!("Ilha (bandeja)"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instancia.into()),
                None,
            )?;
            // O ícone é o do Ilha.exe, que fica na mesma pasta
            let mut icone = HICON::default();
            if let Ok(eu) = std::env::current_exe() {
                let caminho = HSTRING::from(eu.with_file_name("Ilha.exe").as_os_str());
                let _ = SHDefExtractIconW(&caminho, 0, 0, None, Some(&mut icone), 32 << 16 | 32);
            }
            let b = Bandeja { janela, icone };
            b.mostrar();
            Ok(b)
        }
    }
    fn dados(&self) -> NOTIFYICONDATAW {
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.janela,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: AVISO,
            hIcon: if self.icone.is_invalid() {
                unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default()
            } else {
                self.icone
            },
            ..Default::default()
        };
        for (d, c) in d.szTip.iter_mut().zip("Ilha: jogos e desempenho".encode_utf16()) {
            *d = c;
        }
        d
    }
    pub fn mostrar(&self) {
        let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &self.dados()) };
    }
}
impl Drop for Bandeja {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.dados());
            let _ = DestroyWindow(self.janela);
            if !self.icone.is_invalid() {
                let _ = DestroyIcon(self.icone);
            }
        }
    }
}
