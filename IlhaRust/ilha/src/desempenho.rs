//! Uso do processador, da memória e da placa de vídeo. Só é lido com o painel aberto.
use crate::temperatura::Trabalho;
use windows::core::*;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Performance::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Uso {
    pub cpu: Option<f32>,
    pub memoria: Option<f32>,
    pub gpu: Option<f32>,
    /// Da placa de vídeo, em graus.
    pub graus: Option<f32>,
}

pub struct Medidor {
    antes: Option<(u64, u64)>,
    placa: Option<Trabalho>,
    /// Só para a placa que não conta o próprio trabalho.
    consulta: PDH_HQUERY,
    contador: Option<PDH_HCOUNTER>,
}

impl Medidor {
    /// Só processador e memória.
    pub fn simples() -> Medidor {
        Medidor {
            antes: tempos(),
            placa: None,
            consulta: PDH_HQUERY::default(),
            contador: None,
        }
    }
    pub fn novo() -> Medidor {
        let mut m = Medidor {
            antes: None,
            placa: Trabalho::novo(),
            consulta: PDH_HQUERY::default(),
            contador: None,
        };
        if m.placa.is_some() {
            m.antes = tempos();
            return m;
        }
        crate::util::anotar("uso da placa de vídeo: pelos contadores do Windows");
        unsafe {
            if PdhOpenQueryW(None, 0, &mut m.consulta) == 0 {
                let mut c = PDH_HCOUNTER::default();
                if PdhAddEnglishCounterW(m.consulta, w!(r"\GPU Engine(*engtype_3D)\Utilization Percentage"), 0, &mut c) == 0 {
                    m.contador = Some(c);
                    PdhCollectQueryData(m.consulta);
                }
            }
        }
        m.antes = tempos();
        m
    }
    pub fn medir(&mut self) -> Uso {
        let agora = tempos();
        let cpu = match (self.antes, agora) {
            (Some(a), Some(b)) if b.1 > a.1 => Some(100.0 * (1.0 - (b.0 - a.0) as f32 / (b.1 - a.1) as f32)),
            _ => None,
        };
        self.antes = agora;
        let mut mem = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        let memoria = unsafe { GlobalMemoryStatusEx(&mut mem) }.is_ok().then_some(mem.dwMemoryLoad as f32);
        Uso {
            cpu,
            memoria,
            gpu: self.gpu(),
            graus: None,
        }
    }
    fn gpu(&mut self) -> Option<f32> {
        if let Some(p) = &mut self.placa {
            return p.medir();
        }
        let c = self.contador?;
        unsafe {
            if PdhCollectQueryData(self.consulta) != 0 {
                return None;
            }
            let (mut bytes, mut n) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut bytes, &mut n, None);
            if bytes == 0 {
                return None;
            }
            // O Windows devolve a lista seguida dos nomes, tudo no mesmo bloco
            let mut bloco = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (bytes as usize).div_ceil(size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>())];
            if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut bytes, &mut n, Some(bloco.as_mut_ptr())) != 0 {
                return None;
            }
            Some(
                bloco
                    .iter()
                    .take(n as usize)
                    .map(|i| i.FmtValue.Anonymous.doubleValue as f32)
                    .sum::<f32>()
                    .clamp(0.0, 100.0),
            )
        }
    }
}
impl Drop for Medidor {
    fn drop(&mut self) {
        if !self.consulta.is_invalid() {
            unsafe { PdhCloseQuery(self.consulta) };
        }
    }
}

/// Tempo parado e tempo total do processador, somando todos os núcleos.
fn tempos() -> Option<(u64, u64)> {
    let (mut parado, mut nucleo, mut usuario) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { GetSystemTimes(Some(&mut parado), Some(&mut nucleo), Some(&mut usuario)) }.ok()?;
    let v = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
    Some((v(parado), v(nucleo) + v(usuario))) // o tempo do núcleo já inclui o parado
}
