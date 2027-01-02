//! O que está tocando (Spotify, navegador...), pela mesma porta que o Windows usa.
use crate::evento::{enviar, Evento};
use crate::util::anotar;
use nucleo::andamento::Andamento;
use smooth_compose::Bitmap;
use smooth_shapes::color::{accent, Color};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Imaging::*;
use windows::Media::Control::*;
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference, RandomAccessStreamReference};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::System::SystemInformation::GetSystemTimePreciseAsFileTime;

#[derive(Clone)]
pub struct Musica {
    pub titulo: String,
    pub artista: String,
    pub tocando: bool,
    pub capa: Option<Arc<Capa>>,
}
/// Pixels BGRA já multiplicados pela transparência.
pub struct Capa {
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u8>,
}

/// As cores da capa: ela em poucos pontos, que esticados viram um fundo desfocado, e a cor que mais aparece.
pub fn ambiente(c: &Capa) -> (Rc<Bitmap>, Option<Color>) {
    const LADO: usize = 8;
    let (w, h) = (c.w as usize, c.h as usize);
    let mut soma = [[0u32; 5]; LADO * LADO];
    let mut rgba = Vec::with_capacity(c.pixels.len());
    for (i, p) in c.pixels.chunks(4).enumerate().filter(|(_, p)| p.len() == 4) {
        let (x, y) = (i % w.max(1) * LADO / w.max(1), i / w.max(1) * LADO / h.max(1));
        let s = &mut soma[y.min(LADO - 1) * LADO + x];
        (0..4).for_each(|k| s[k] += p[k] as u32);
        s[4] += 1;
        rgba.extend([p[2], p[1], p[0], p[3]]);
    }
    let pixels = soma.iter().flat_map(|s| (0..4).map(|k| (s[k] / s[4].max(1)) as u8)).collect();
    (Bitmap::new(LADO as u32, LADO as u32, pixels), accent(&rgba))
}

/// A cor que mais aparece no papel de parede e se a parte de cima dele é clara: as barras sem fundo próprio usam. Só lê de
/// novo quando ele muda; a resposta chega como `Evento::Papel`.
pub fn olhar_papel() {
    static VISTO: Mutex<Option<std::time::SystemTime>> = Mutex::new(None);
    let arquivo = std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    let mudou = std::fs::metadata(&arquivo).and_then(|m| m.modified()).ok();
    if mudou.is_none() || std::mem::replace(&mut *VISTO.lock().unwrap_or_else(|x| x.into_inner()), mudou) == mudou {
        return;
    }
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let ler = || -> Result<Capa> {
            let f = StorageFile::GetFileFromPathAsync(&HSTRING::from(arquivo.as_path()))?.join()?;
            decodificar(&RandomAccessStreamReference::CreateFromFile(&f)?.cast()?)
        };
        match ler() {
            Ok(c) => {
                let rgba: Vec<u8> = c.pixels.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
                let em_cima = &rgba[..(c.w * (c.h / 12).max(1) * 4) as usize];
                let soma: u64 = em_cima.as_chunks::<4>().0.iter().map(|p| p[0] as u64 * 3 + p[1] as u64 * 6 + p[2] as u64).sum();
                let claro = soma / (em_cima.len() as u64 / 4 * 10).max(1) > 140;
                enviar(Evento::Papel(accent(&rgba), claro));
            }
            Err(e) => crate::util::anotar(&format!("papel de parede: {e}")),
        }
    });
}

/// Em que ponto da música estávamos quando foi lido.
#[derive(Clone, Copy)]
pub struct Tempo {
    pub ms: u64,
    pub total: u64,
    pub lido: Instant,
    pub tocando: bool,
    /// 1 é a normal; no YouTube dá para ouvir mais depressa.
    pub velocidade: f64,
}
impl Tempo {
    pub fn agora(&self) -> u64 {
        let passou = if self.tocando {
            (self.lido.elapsed().as_millis() as f64 * self.velocidade) as u64
        } else {
            0
        };
        (self.ms + passou).min(self.total)
    }
}

#[derive(PartialEq)]
pub enum Pedido {
    /// A resposta chega como `Evento::Tempo`.
    Tempo,
    /// Milissegundos desde o começo da música.
    IrPara(u64),
    /// A imagem da capa como o programa a deu, para o celular.
    Original,
    /// A capa precisa ser lida de novo, em outro tamanho (`capa_grande`).
    Capa,
    TrocouSessao,
    Mudou,
    TocarPausar,
    Proxima,
    Anterior,
}
/// Alguém está vendo o andamento ou a letra: vale saber na hora quando a pessoa pula um trecho.
static SEGUINDO: AtomicBool = AtomicBool::new(false);
pub fn seguir(sim: bool) {
    SEGUINDO.store(sim, SeqCst);
}
/// O lado menor da capa, em pixels: o dobro do maior lugar em que ela aparece. Só a tela da música pede mais.
static LADO: AtomicU32 = AtomicU32::new(144);
pub fn capa_grande(sim: bool) {
    LADO.store(if sim { 640 } else { 144 }, SeqCst);
    pedir(Pedido::Capa);
}
static PEDIDOS: OnceLock<Sender<Pedido>> = OnceLock::new();

pub fn pedir(p: Pedido) {
    if let Some(s) = PEDIDOS.get() {
        let _ = s.send(p);
    }
}

/// Quem espera pela capa original.
static ORIGINAL: Mutex<Option<Sender<Option<Vec<u8>>>>> = Mutex::new(None);
/// A capa de agora, sem decodificar nem guardar. Espera um pouco: não chamar na thread principal.
pub fn capa_original() -> Option<Vec<u8>> {
    let (envia, recebe) = channel();
    *ORIGINAL.lock().unwrap_or_else(|x| x.into_inner()) = Some(envia);
    pedir(Pedido::Original);
    recebe.recv_timeout(Duration::from_secs(4)).ok().flatten()
}
fn ler_original(s: &Sessao) -> Result<Vec<u8>> {
    let r = s.TryGetMediaPropertiesAsync()?.join()?.Thumbnail()?.OpenReadAsync()?.join()?;
    let n = r.Size()?.min(8 << 20) as u32;
    let l = DataReader::CreateDataReader(&r)?;
    let n = l.LoadAsync(n)?.join()?;
    let mut b = vec![0u8; n as usize];
    l.ReadBytes(&mut b)?;
    Ok(b)
}

type Sessao = GlobalSystemMediaTransportControlsSession;

struct Ouvida {
    sessao: Sessao,
    propriedades: i64,
    reproducao: i64,
    linha: i64,
    andamento: Andamento,
}
impl Drop for Ouvida {
    fn drop(&mut self) {
        let _ = self.sessao.RemoveMediaPropertiesChanged(self.propriedades);
        let _ = self.sessao.RemovePlaybackInfoChanged(self.reproducao);
        let _ = self.sessao.RemoveTimelinePropertiesChanged(self.linha);
    }
}
fn ouvir(sessao: Sessao) -> Result<Ouvida> {
    let propriedades = sessao.MediaPropertiesChanged(&TypedEventHandler::new(|_, _| {
        pedir(Pedido::Mudou);
        Ok(())
    }))?;
    let reproducao = sessao.PlaybackInfoChanged(&TypedEventHandler::new(|_, _| {
        pedir(Pedido::Mudou);
        Ok(())
    }))?;
    let linha = sessao.TimelinePropertiesChanged(&TypedEventHandler::new(|_, _| {
        if SEGUINDO.load(SeqCst) {
            pedir(Pedido::Tempo);
        }
        Ok(())
    }))?;
    Ok(Ouvida {
        sessao,
        propriedades,
        reproducao,
        linha,
        andamento: Andamento::default(),
    })
}

pub fn iniciar() {
    let (envia, recebe) = channel();
    let _ = PEDIDOS.set(envia);
    thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let chamar = || GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|a| a.join());
        // Logo que a pessoa entra no Windows, o serviço disto pode ainda não estar de pé
        let mut vezes = 0;
        let gerente = loop {
            match chamar() {
                Ok(g) => break g,
                Err(e) if vezes >= 15 => return anotar(&format!("mídia indisponível: {e}")),
                Err(_) => thread::sleep(Duration::from_secs(2)),
            }
            vezes += 1;
        };
        let _ = gerente.CurrentSessionChanged(&TypedEventHandler::new(|_, _| {
            pedir(Pedido::TrocouSessao);
            Ok(())
        }));
        let mut atual: Option<Ouvida> = None;
        let mut capa: (String, Option<Arc<Capa>>) = Default::default();
        pedir(Pedido::TrocouSessao);

        while let Ok(primeiro) = recebe.recv() {
            let mut pedidos = vec![primeiro];
            if matches!(pedidos[0], Pedido::Mudou | Pedido::TrocouSessao | Pedido::Capa) {
                // Uma troca de música chega em várias partes: junta tudo numa atualização
                while let Ok(p) = recebe.recv_timeout(Duration::from_millis(60)) {
                    pedidos.push(p);
                    if pedidos.len() > 30 {
                        break;
                    }
                }
            }
            if pedidos.contains(&Pedido::TrocouSessao) {
                atual = gerente.GetCurrentSession().and_then(ouvir).ok();
            }
            if pedidos.contains(&Pedido::Capa) {
                capa = Default::default();
            }
            if pedidos.contains(&Pedido::Original) {
                if let Some(s) = ORIGINAL.lock().unwrap_or_else(|x| x.into_inner()).take() {
                    let _ = s.send(atual.as_ref().and_then(|o| ler_original(&o.sessao).ok()).filter(|b| !b.is_empty()));
                }
            }
            if let Some(o) = &mut atual {
                for p in &pedidos {
                    let _ = match p {
                        Pedido::TocarPausar => o.sessao.TryTogglePlayPauseAsync().map(drop),
                        Pedido::Proxima => o.sessao.TrySkipNextAsync().map(drop),
                        Pedido::IrPara(ms) => {
                            let foi = o.sessao.TryChangePlaybackPositionAsync(*ms as i64 * 10_000).and_then(|a| a.join());
                            if foi.as_ref().is_ok_and(|f| *f) {
                                o.andamento.pulou(agora(), *ms as i64 * 10_000);
                                // até o tocador contar onde está
                            }
                            foi.map(drop)
                        }
                        Pedido::Anterior => o.sessao.TrySkipPreviousAsync().map(drop),
                        _ => Ok(()),
                    };
                }
            }
            // Lê também a cada pausa, para não contar o tempo parado; mas só responde quando perguntam
            let tempo = atual.as_mut().and_then(|o| ler_tempo(o).ok().flatten());
            if pedidos.contains(&Pedido::Tempo) {
                enviar(Evento::Tempo(tempo));
            }
            if pedidos.iter().any(|p| matches!(p, Pedido::Mudou | Pedido::TrocouSessao | Pedido::Capa)) {
                enviar(Evento::Musica(atual.as_ref().and_then(|o| ler(&o.sessao, &mut capa).ok().flatten())));
            }
        }
    });
}

fn agora() -> i64 {
    let t = unsafe { GetSystemTimePreciseAsFileTime() };
    (t.dwHighDateTime as i64) << 32 | t.dwLowDateTime as i64
}
fn ler_tempo(o: &mut Ouvida) -> Result<Option<Tempo>> {
    let t = o.sessao.GetTimelineProperties()?;
    let (inicio, fim) = (t.StartTime()?.Duration, t.EndTime()?.Duration);
    if fim - inicio < 10_000_000 {
        return Ok(None); // rádio, transmissão ao vivo ou programa que não informa
    }
    let r = o.sessao.GetPlaybackInfo()?;
    let tocando = r.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let velocidade = r.PlaybackRate().and_then(|v| v.Value()).unwrap_or(1.0);
    let dito = (t.Position()?.Duration - inicio, t.LastUpdatedTime()?.UniversalTime);
    let ms = o.andamento.seguir(agora(), dito, fim - inicio, tocando, velocidade) / 10_000;
    Ok(Some(Tempo {
        ms: ms as u64,
        total: ((fim - inicio) / 10_000) as u64,
        lido: Instant::now(),
        tocando,
        velocidade: if (0.1..=8.0).contains(&velocidade) { velocidade } else { 1.0 },
    }))
}

fn ler(s: &Sessao, guardada: &mut (String, Option<Arc<Capa>>)) -> Result<Option<Musica>> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let titulo = p.Title()?.to_string_lossy();
    if titulo.trim().is_empty() {
        return Ok(None);
    }
    let artista = p.Artist()?.to_string_lossy();
    let tocando = s.GetPlaybackInfo()?.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let chave = format!("{titulo}|{artista}");
    // Alguns programas mandam a capa um pouco depois do nome: sem capa, tenta de novo na próxima mudança
    if guardada.0 != chave || guardada.1.is_none() {
        *guardada = (chave, p.Thumbnail().and_then(|r| decodificar(&r)).ok().map(Arc::new));
    }
    Ok(Some(Musica {
        titulo,
        artista,
        tocando,
        capa: guardada.1.clone(),
    }))
}

/// Lê a capa já reduzida: o lado menor fica com `LADO` pixels.
fn decodificar(r: &IRandomAccessStreamReference) -> Result<Capa> {
    let imagem = BitmapDecoder::CreateAsync(&r.OpenReadAsync()?.join()?)?.join()?;
    let (w, h) = (imagem.PixelWidth()?.max(1), imagem.PixelHeight()?.max(1));
    let k = (LADO.load(SeqCst) as f32 / w.min(h) as f32).min(1.0);
    let (w, h) = (((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1));
    let t = BitmapTransform::new()?;
    t.SetScaledWidth(w)?;
    t.SetScaledHeight(h)?;
    t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    let dados = imagem
        .GetPixelDataTransformedAsync(
            BitmapPixelFormat::Bgra8,
            BitmapAlphaMode::Premultiplied,
            &t,
            ExifOrientationMode::IgnoreExifOrientation,
            ColorManagementMode::ColorManageToSRgb,
        )?
        .join()?;
    let pixels = dados.DetachPixelData()?.to_vec();
    if pixels.len() != (w * h * 4) as usize {
        return Err(Error::empty());
    }
    Ok(Capa { w, h, pixels })
}
