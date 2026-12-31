//! Converte vídeos, músicas, imagens, PDF e documentos com o que o próprio Windows tem, sem instalar nada. O trabalho é de
//! outra cópia deste programa, que fecha no fim: os codecs não ficam na memória da ilha, e cancelar é só fechá-la.
use crate::evento::{enviar, Evento};
use crate::rapido::Novidade;
use crate::util::{self, anotar, Comando};
use nucleo::converter::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;
use windows::core::*;
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Foundation::{PropertyType, PropertyValue};
use windows::Graphics::Imaging::*;
use windows::Media::MediaProperties::*;
use windows::Media::Transcoding::{MediaTranscoder, TranscodeFailureReason};
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Threading::{GetCurrentProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS};
use windows::Win32::System::Variant::VARIANT;

const PEDIDO: &str = "--converter";

// ---------------------------------------------------------------- na ilha

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Situacao {
    #[default]
    Escolher,
    Andando {
        nome: String,
        feitos: usize,
        total: usize,
        /// Deste arquivo, de 0 a 1.
        parte: f32,
    },
    /// O que saiu, e o que não deu certo.
    Pronto(Vec<String>, Option<String>),
}
#[derive(Default)]
struct Estado {
    arquivos: Vec<String>,
    /// Para o que está convertendo.
    alvo: &'static str,
    situacao: Situacao,
    processo: Option<Child>,
    /// O arquivo pela metade, para apagar se a pessoa desistir.
    metade: Option<String>,
    /// Muda a cada conversa: a resposta de uma antiga não vale mais.
    vez: u32,
}
static ESTADO: Mutex<Option<Estado>> = Mutex::new(None);
fn com<T>(f: impl FnOnce(&mut Estado) -> T) -> T {
    f(ESTADO.lock().unwrap_or_else(|x| x.into_inner()).get_or_insert_default())
}
pub fn como_esta() -> (Vec<String>, Situacao) {
    com(|e| (e.arquivos.clone(), e.situacao.clone()))
}
/// Soltaram estes arquivos: mostra para o que dá para converter. Com uma conversão andando, mostra ela.
pub fn receber(arquivos: Vec<String>) {
    com(|e| {
        if !matches!(e.situacao, Situacao::Andando { .. }) {
            (e.arquivos, e.situacao) = (arquivos, Situacao::Escolher);
        }
    });
    util::pedir(Comando::Converter);
}
/// Volta para a escolha, com os mesmos arquivos.
pub fn de_novo() {
    com(|e| e.situacao = Situacao::Escolher);
}
/// Com o Office no meio não: ele ficaria aberto, escondido.
pub fn da_para_cancelar() -> bool {
    com(|e| e.alvo != "docx" && e.arquivos.first().and_then(|a| tipo(a)) != Some(Tipo::Documento))
}
pub fn cancelar() {
    let (processo, metade) = com(|e| {
        e.vez += 1;
        e.situacao = Situacao::Escolher;
        (e.processo.take(), e.metade.take())
    });
    std::thread::spawn(move || {
        if let Some(mut p) = processo {
            let _ = p.kill();
            let _ = p.wait();
        }
        if let Some(m) = metade {
            apagar(&m);
        }
    });
}
/// Quanto pesam juntos.
pub fn peso(arquivos: &[String]) -> String {
    tamanho(arquivos.iter().filter_map(|a| std::fs::metadata(a).ok()).map(|m| m.len()).sum())
}
fn apagar(caminho: &str) {
    let _ = if Path::new(caminho).is_dir() {
        std::fs::remove_dir_all(caminho)
    } else {
        std::fs::remove_file(caminho)
    };
}
pub fn comecar(id: &'static str) {
    let (arquivos, vez) = com(|e| {
        e.vez += 1;
        e.alvo = id;
        e.situacao = Situacao::Andando {
            nome: String::new(),
            feitos: 0,
            total: e.arquivos.len(),
            parte: 0.0,
        };
        (e.arquivos.clone(), e.vez)
    });
    std::thread::spawn(move || {
        let (mut sairam, mut erro) = (vec![], None);
        if let Err(e) = acompanhar(&arquivos, id, vez, &mut sairam, &mut erro) {
            anotar(&format!("conversor: {e}"));
            erro = Some("A conversão parou no meio.".into());
        }
        let valeu = com(|e| {
            if e.vez != vez {
                return false; // desistiram
            }
            if let Some(m) = e.metade.take() {
                apagar(&m);
            }
            e.processo = None;
            e.situacao = Situacao::Pronto(sairam.clone(), erro.clone());
            true
        });
        if valeu {
            anotar(&format!(
                "conversor: {} de {} para {id}{}",
                sairam.len(),
                arquivos.len(),
                erro.map_or(String::new(), |e| format!(" ({e})"))
            ));
            enviar(Evento::Converteu(sairam));
            enviar(Evento::Rapido(Novidade::Conversao));
        }
    });
}
/// Fala com a outra cópia até ela terminar.
fn acompanhar(arquivos: &[String], id: &str, vez: u32, sairam: &mut Vec<String>, erro: &mut Option<String>) -> std::io::Result<()> {
    let mut c = Command::new(std::env::current_exe()?);
    let mut p = c.arg(PEDIDO).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let (pergunta, resposta) = (p.stdin.take(), p.stdout.take());
    // Se desistiram antes de ela abrir, já fecha
    let sobrou = com(|e| if e.vez == vez { e.processo.replace(p) } else { Some(p) });
    if let Some(mut p) = sobrou {
        let _ = p.kill();
        let _ = p.wait();
        if com(|e| e.vez != vez) {
            return Ok(());
        }
    }
    let falta = || std::io::Error::other("sem conversa");
    pergunta
        .ok_or_else(falta)?
        .write_all(json!({"Alvo": id, "Arquivos": arquivos}).to_string().as_bytes())?;
    let mut acabou = false;
    for linha in BufReader::new(resposta.ok_or_else(falta)?).lines() {
        let v: Value = serde_json::from_str(&linha?).unwrap_or_default();
        let t = |n: &str| v[n].as_str().map(String::from);
        if let Some(s) = t("Saiu") {
            sairam.push(s);
            com(|e| {
                if e.vez == vez {
                    e.metade = None
                }
            });
        }
        if let Some(e) = t("Erro") {
            erro.get_or_insert(e);
        }
        if let Some(m) = t("Metade") {
            com(|e| {
                if e.vez == vez {
                    e.metade = Some(m)
                }
            });
        }
        if let Some(nome) = t("Nome") {
            com(|e| {
                if e.vez == vez {
                    e.situacao = Situacao::Andando {
                        nome,
                        feitos: v["Feitos"].as_u64().unwrap_or(0) as usize,
                        total: arquivos.len(),
                        parte: v["Parte"].as_f64().unwrap_or(0.0) as f32,
                    };
                }
            });
            enviar(Evento::Rapido(Novidade::Conversao));
        }
        acabou |= v["Fim"].as_bool() == Some(true);
    }
    if let Some(mut p) = com(|e| if e.vez == vez { e.processo.take() } else { None }) {
        let _ = p.wait();
    }
    if acabou {
        Ok(())
    } else {
        Err(std::io::Error::other("ela fechou antes do fim"))
    }
}

// ---------------------------------------------------------------- na outra cópia

/// Se é esta a cópia que converte, faz o serviço inteiro. Devolve se era.
pub fn ser(argumentos: &[String]) -> bool {
    if !argumentos.iter().any(|a| a == PEDIDO) {
        return false;
    }
    unsafe {
        let _ = SetPriorityClass(GetCurrentProcess(), BELOW_NORMAL_PRIORITY_CLASS); // um jogo aberto vem antes
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let mut t = String::new();
    let _ = std::io::stdin().read_to_string(&mut t);
    let v: Value = serde_json::from_str(&t).unwrap_or_default();
    let arquivos: Vec<String> = v["Arquivos"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(String::from)).collect();
    if let Some(a) = v["Alvo"].as_str().and_then(|id| achar(&arquivos, id)) {
        converter(&arquivos, a);
    }
    true
}
/// Conta uma coisa para a ilha. Se ela fechou, não há para quem converter.
fn contar(v: Value, metade: Option<&str>) {
    let mut s = std::io::stdout().lock();
    if writeln!(s, "{v}").and_then(|_| s.flush()).is_err() {
        if let Some(m) = metade {
            apagar(m);
        }
        std::process::exit(0);
    }
}
fn existe(c: &str) -> bool {
    Path::new(c).exists()
}
type Feito<T> = std::result::Result<T, String>;

fn converter(arquivos: &[String], a: &Alvo) {
    let nome = |c: &str| c.rsplit('\\').next().unwrap_or(c).to_string();
    let grupos: Vec<&[String]> = if junta(arquivos, a) { vec![arquivos] } else { arquivos.chunks(1).collect() };
    for (i, g) in grupos.iter().enumerate() {
        let primeiro = &g[0];
        let paginas = tipo(primeiro) == Some(Tipo::Pdf) && a.id != "docx";
        let saida = if paginas {
            pasta_das_paginas(primeiro, existe)
        } else {
            saida(primeiro, a, existe)
        };
        // Ao lado, com o mesmo fim: há programas que só gravam se o nome terminar certo
        let (pasta, so_nome) = saida.rsplit_once('\\').unwrap_or(("", &saida));
        let metade = format!("{pasta}\\~{}-{so_nome}", std::process::id());
        contar(json!({"Metade": metade}), None);
        let andar = |parte: f64| contar(json!({"Nome": nome(primeiro), "Feitos": i, "Parte": parte}), Some(&metade));
        andar(0.0);
        let r = match tipo(primeiro) {
            Some(Tipo::Video | Tipo::Audio) => midia(primeiro, &metade, a, &andar),
            Some(Tipo::Imagem) => imagens(g, &metade, a, &andar),
            Some(Tipo::Pdf) if paginas => folhas(primeiro, &metade, a, &andar),
            _ => documento(primeiro, &metade, a),
        };
        let r = r.and_then(|_| std::fs::rename(&metade, &saida).map_err(|e| format!("não gravei ({e})")));
        match r {
            Ok(()) => contar(json!({"Saiu": saida}), None),
            Err(e) => {
                apagar(&metade);
                contar(json!({"Erro": format!("{}: {e}", nome(primeiro))}), None);
            }
        }
    }
    contar(json!({"Fim": true}), None);
}
fn sem(oque: &'static str) -> impl Fn(Error) -> String {
    move |e| format!("{oque} ({:#010X})", e.code().0)
}

// ---- vídeo e música

fn perfil(fonte: &MediaEncodingProfile, a: &Alvo, hevc: bool, segundos: f64) -> Feito<(MediaEncodingProfile, u32)> {
    let falhou = sem("o Windows não aceitou o formato");
    let de_som = |p: Result<MediaEncodingProfile>, bits: u32| p.map(|p| (p, bits)).map_err(&falhou);
    match a.id {
        "mp3" => {
            let p = MediaEncodingProfile::CreateMp3(AudioEncodingQuality::High);
            let _ = p.as_ref().ok().and_then(|p| p.Audio().ok()).map(|s| s.SetBitrate(320_000));
            return de_som(p, 320_000);
        }
        "m4a" => return de_som(MediaEncodingProfile::CreateM4a(AudioEncodingQuality::High), SOM),
        "wav" => return de_som(MediaEncodingProfile::CreateWav(AudioEncodingQuality::High), 1_411_200),
        "flac" => return de_som(MediaEncodingProfile::CreateFlac(AudioEncodingQuality::High), 900_000),
        _ => {}
    }
    let v = fonte.Video().map_err(|_| "não achei vídeo neste arquivo".to_string())?;
    let q = v.FrameRate().and_then(|q| Ok((q.Numerator()?, q.Denominator()?))).unwrap_or((0, 0));
    let de = Video {
        w: v.Width().unwrap_or(0),
        h: v.Height().unwrap_or(0),
        quadros: q,
        bits: v.Bitrate().unwrap_or(0),
    };
    if de.w == 0 || de.h == 0 {
        return Err("o Windows não tem o codec deste vídeo".into());
    }
    let Some(fica) = video(a.id, de, segundos) else {
        return Err(if segundos > 0.0 {
            "é comprido demais para caber em 10 MB"
        } else {
            "não consegui ler a duração"
        }
        .into());
    };
    let com_som = fonte.Audio().is_ok();
    let som = if a.id == "10mb" { SOM_APERTADO } else { SOM };
    let montar = || -> Result<MediaEncodingProfile> {
        let base = VideoEncodingQuality::HD1080p;
        let p = if hevc {
            MediaEncodingProfile::CreateHevc(base)?
        } else {
            MediaEncodingProfile::CreateMp4(base)?
        };
        let v = p.Video()?;
        v.SetWidth(fica.w)?;
        v.SetHeight(fica.h)?;
        v.SetBitrate(fica.bits)?;
        v.FrameRate()?.SetNumerator(fica.quadros.0)?;
        v.FrameRate()?.SetDenominator(fica.quadros.1)?;
        if com_som {
            p.Audio()?.SetBitrate(som)?;
        } else {
            p.SetAudio(None)?;
        }
        Ok(p)
    };
    Ok((montar().map_err(&falhou)?, fica.bits + if com_som { som } else { 0 }))
}
fn duracao(f: &StorageFile, tem_video: bool) -> f64 {
    let ler = || -> Result<f64> {
        let p = f.Properties()?;
        let d = if tem_video {
            p.GetVideoPropertiesAsync()?.join()?.Duration()?
        } else {
            p.GetMusicPropertiesAsync()?.join()?.Duration()?
        };
        Ok(d.Duration as f64 / 1e7)
    };
    ler().unwrap_or(0.0)
}
fn midia(de: &str, para: &str, a: &Alvo, andar: &dyn Fn(f64)) -> Feito<()> {
    let abrir = |c: &str| StorageFile::GetFileFromPathAsync(&HSTRING::from(c)).and_then(|f| f.join());
    let origem = abrir(de).map_err(sem("não consegui abrir"))?;
    let fonte = MediaEncodingProfile::CreateFromFileAsync(&origem).and_then(|p| p.join());
    let fonte = fonte.map_err(sem("o Windows não abre este formato"))?;
    let segundos = duracao(&origem, tipo(de) == Some(Tipo::Video));
    // O leve tenta o formato novo; sem ele no PC, vai o comum
    let tentativas: &[bool] = if a.id == "leve" { &[true, false] } else { &[false] };
    let mut erro = String::new();
    for hevc in tentativas {
        let (perfil, bits) = perfil(&fonte, a, *hevc, segundos)?;
        std::fs::File::create(para).map_err(|e| format!("não consigo gravar nesta pasta ({e})"))?;
        let destino = abrir(para).map_err(sem("não consegui gravar"))?;
        match transcodificar(&origem, &destino, &perfil, &|| {
            let ja = std::fs::File::open(para).and_then(|f| f.metadata()).map_or(0, |m| m.len());
            let tudo = bits as f64 / 8.0 * segundos;
            andar(if tudo > 0.0 { (ja as f64 / tudo).min(0.98) } else { 0.0 });
        }) {
            Ok(()) => return Ok(()),
            Err(e) => erro = e,
        }
    }
    Err(erro)
}
fn transcodificar(de: &StorageFile, para: &StorageFile, perfil: &MediaEncodingProfile, andar: &dyn Fn()) -> Feito<()> {
    let falhou = sem("a conversão falhou");
    let t = MediaTranscoder::new().map_err(&falhou)?;
    let _ = t.SetHardwareAccelerationEnabled(true);
    let r = t.PrepareFileTranscodeAsync(de, para, perfil).and_then(|r| r.join()).map_err(&falhou)?;
    if !r.CanTranscode().unwrap_or(false) {
        return Err(match r.FailureReason() {
            Ok(TranscodeFailureReason::CodecNotFound) => "o Windows não tem o codec deste arquivo",
            Ok(TranscodeFailureReason::InvalidProfile) => "o Windows não aceitou o formato",
            _ => "o Windows não converte este arquivo",
        }
        .into());
    }
    let acao = r.TranscodeAsync().map_err(&falhou)?;
    while acao.Status().map_err(&falhou)?.0 == 0 {
        std::thread::sleep(Duration::from_millis(300));
        andar();
    }
    acao.GetResults().map_err(&falhou)
}

// ---- imagens

struct Imagem {
    w: u32,
    h: u32,
    /// BGRA, com a transparência à parte.
    pontos: Vec<u8>,
}
fn abrir_imagem(caminho: &str, lado: u32) -> Result<Imagem> {
    let f = StorageFile::GetFileFromPathAsync(&HSTRING::from(caminho))?.join()?;
    let d = BitmapDecoder::CreateAsync(&f.OpenReadAsync()?.join()?)?.join()?;
    let (w, h) = (d.PixelWidth()?, d.PixelHeight()?);
    let (sw, sh) = reduzir(w, h, lado);
    let t = BitmapTransform::new()?;
    t.SetScaledWidth(sw)?;
    t.SetScaledHeight(sh)?;
    t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    let p = d.GetPixelDataTransformedAsync(
        BitmapPixelFormat::Bgra8,
        BitmapAlphaMode::Straight,
        &t,
        ExifOrientationMode::RespectExifOrientation,
        ColorManagementMode::ColorManageToSRgb,
    )?;
    let pontos = p.join()?.DetachPixelData()?.to_vec();
    // A foto do celular vem deitada, com um recado dizendo que é em pé
    let deitada = w != h && d.OrientedPixelWidth()? == h;
    let (w, h) = if deitada { (sh, sw) } else { (sw, sh) };
    if pontos.len() != w as usize * h as usize * 4 {
        return Err(E_UNEXPECTED.into());
    }
    Ok(Imagem { w, h, pontos })
}
fn gravar_imagem(i: &Imagem, jpg: bool, qualidade: f32) -> Result<Vec<u8>> {
    let s = InMemoryRandomAccessStream::new()?;
    let e = if jpg {
        let o = BitmapPropertySet::new()?;
        let q = BitmapTypedValue::Create(&PropertyValue::CreateSingle(qualidade)?, PropertyType::Single)?;
        o.Insert(h!("ImageQuality"), &q)?;
        BitmapEncoder::CreateWithEncodingOptionsAsync(BitmapEncoder::JpegEncoderId()?, &s, &o)?.join()?
    } else {
        BitmapEncoder::CreateAsync(BitmapEncoder::PngEncoderId()?, &s)?.join()?
    };
    let alfa = if jpg { BitmapAlphaMode::Ignore } else { BitmapAlphaMode::Straight };
    e.SetPixelData(BitmapPixelFormat::Bgra8, alfa, i.w, i.h, 96.0, 96.0, &i.pontos)?;
    e.FlushAsync()?.join()?;
    let n = s.Size()? as u32;
    let l = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
    l.LoadAsync(n)?.join()?;
    let mut b = vec![0; n as usize];
    l.ReadBytes(&mut b)?;
    Ok(b)
}
fn imagens(de: &[String], para: &str, a: &Alvo, andar: &dyn Fn(f64)) -> Feito<()> {
    let lado = match a.id {
        "menor" => MENOR,
        "ico" => 256,
        _ => u32::MAX,
    };
    let ler = |c: &str| abrir_imagem(c, lado).map_err(sem("o Windows não abre esta imagem"));
    let gravar = |mut i: Imagem, jpg, q| {
        if jpg {
            sobre_branco(&mut i.pontos);
        }
        gravar_imagem(&i, jpg, q).map_err(sem("não consegui gravar a imagem")).map(|b| (b, i.w, i.h))
    };
    let b = match a.id {
        "pdf" => {
            let mut l = vec![];
            for (n, c) in de.iter().enumerate() {
                l.push(gravar(ler(c)?, true, 0.92)?);
                andar((n + 1) as f64 / de.len() as f64);
            }
            pdf(&l)
        }
        "ico" => {
            let i = ler(&de[0])?;
            let (pontos, l) = no_quadrado(&i.pontos, i.w, i.h);
            ico(&gravar(Imagem { w: l, h: l, pontos }, false, 1.0)?.0, l)
        }
        "png" => gravar(ler(&de[0])?, false, 1.0)?.0,
        "menor" => gravar(ler(&de[0])?, true, 0.82)?.0,
        _ => gravar(ler(&de[0])?, true, 0.94)?.0,
    };
    std::fs::write(para, b).map_err(|e| format!("não consigo gravar nesta pasta ({e})"))
}
/// Cada página do PDF vira uma imagem, numa pasta.
fn folhas(de: &str, para: &str, a: &Alvo, andar: &dyn Fn(f64)) -> Feito<()> {
    let falhou = sem("não consegui abrir o PDF");
    let abrir = || -> Result<PdfDocument> { PdfDocument::LoadFromFileAsync(&StorageFile::GetFileFromPathAsync(&HSTRING::from(de))?.join()?)?.join() };
    let d = abrir().map_err(|e| {
        if e.code() == HRESULT::from_win32(ERROR_WRONG_PASSWORD.0) {
            "o PDF tem senha".into()
        } else {
            falhou(e)
        }
    })?;
    let quantas = d.PageCount().map_err(&falhou)?;
    std::fs::create_dir(para).map_err(|e| format!("não consigo gravar nesta pasta ({e})"))?;
    for n in 0..quantas {
        let uma = || -> Result<Vec<u8>> {
            let p = d.GetPage(n)?;
            let t = p.Size()?;
            let o = PdfPageRenderOptions::new()?;
            // Duas vezes e meia o tamanho da tela: letra pequena continua lisa
            let k = 2.5f32.min(8000.0 / t.Width.max(t.Height).max(1.0));
            o.SetDestinationWidth((t.Width * k) as u32)?;
            o.SetDestinationHeight((t.Height * k) as u32)?;
            let jpg = a.id == "jpg";
            o.SetBitmapEncoderId(if jpg { BitmapEncoder::JpegEncoderId()? } else { BitmapEncoder::PngEncoderId()? })?;
            let s = InMemoryRandomAccessStream::new()?;
            p.RenderWithOptionsToStreamAsync(&s, &o)?.join()?;
            let n = s.Size()? as u32;
            let l = DataReader::CreateDataReader(&s.GetInputStreamAt(0)?)?;
            l.LoadAsync(n)?.join()?;
            let mut b = vec![0; n as usize];
            l.ReadBytes(&mut b)?;
            Ok(b)
        };
        let b = uma().map_err(sem("não consegui desenhar uma página"))?;
        let casas = quantas.to_string().len();
        std::fs::write(format!("{para}\\{:0casas$}.{}", n + 1, a.fim), b).map_err(|e| format!("não gravei uma página ({e})"))?;
        andar((n + 1) as f64 / quantas as f64);
    }
    Ok(())
}

// ---- documentos, pelo Word, Excel e PowerPoint, ou pelo LibreOffice

struct Objeto(IDispatch);
impl Objeto {
    unsafe fn abrir(programa: &str) -> Result<Objeto> {
        let id = CLSIDFromProgID(&HSTRING::from(programa))?;
        CoCreateInstance(&id, None, CLSCTX_LOCAL_SERVER).map(Objeto)
    }
    unsafe fn fazer(&self, nome: &str, como: DISPATCH_FLAGS, mut com: Vec<VARIANT>) -> Result<VARIANT> {
        let nome = HSTRING::from(nome);
        let mut id = 0;
        self.0.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(nome.as_ptr()), 1, 0, &mut id)?;
        com.reverse(); // o Windows lê de trás para a frente
        let mut valor = DISPID_PROPERTYPUT;
        let mut p = DISPPARAMS {
            rgvarg: com.as_mut_ptr(),
            cArgs: com.len() as u32,
            ..Default::default()
        };
        if como == DISPATCH_PROPERTYPUT {
            (p.rgdispidNamedArgs, p.cNamedArgs) = (&mut valor, 1);
        }
        let mut r = VARIANT::default();
        self.0.Invoke(id, &GUID::zeroed(), 0, como, &p, Some(&mut r), None, None)?;
        Ok(r)
    }
    unsafe fn chamar(&self, nome: &str, com: Vec<VARIANT>) -> Result<VARIANT> {
        self.fazer(nome, DISPATCH_METHOD, com)
    }
    unsafe fn por(&self, nome: &str, v: VARIANT) -> Result<()> {
        self.fazer(nome, DISPATCH_PROPERTYPUT, vec![v]).map(drop)
    }
    unsafe fn pegar(&self, nome: &str) -> Result<Objeto> {
        IDispatch::try_from(&self.fazer(nome, DISPATCH_PROPERTYGET, vec![])?).map(Objeto)
    }
}
/// O programa do Office que abre este tipo.
fn do_office(fim: &str) -> &'static str {
    match fim {
        "xlsx" | "xls" | "ods" | "csv" => "Excel.Application",
        "pptx" | "ppt" | "odp" => "PowerPoint.Application",
        _ => "Word.Application",
    }
}
unsafe fn pelo_office(app: &Objeto, de: &str, para: &str, a: &Alvo) -> Result<()> {
    // Macros de um arquivo que veio de fora não rodam
    app.por("AutomationSecurity", 3.into())?;
    // Com uma senha qualquer, um arquivo protegido dá erro em vez de ficar perguntando numa janela que ninguém vê
    match do_office(&fim(de)) {
        "Excel.Application" => {
            app.por("DisplayAlerts", false.into())?;
            let livros = app.pegar("Workbooks")?;
            let d = livros.chamar("Open", vec![de.into(), 0.into(), true.into(), 5.into(), "-".into()])?;
            let d = Objeto(IDispatch::try_from(&d)?);
            let r = d.chamar("ExportAsFixedFormat", vec![0.into(), para.into()]);
            let _ = d.chamar("Close", vec![false.into()]);
            r.map(drop)
        }
        "PowerPoint.Application" => {
            let d = app.pegar("Presentations")?.chamar("Open", vec![de.into(), (-1).into(), 0.into(), 0.into()])?;
            let d = Objeto(IDispatch::try_from(&d)?);
            let r = d.chamar("SaveAs", vec![para.into(), 32.into()]);
            let _ = d.chamar("Close", vec![]);
            r.map(drop)
        }
        _ => {
            app.por("DisplayAlerts", 0.into())?;
            let d = app
                .pegar("Documents")?
                .chamar("Open", vec![de.into(), false.into(), true.into(), false.into(), "-".into()])?;
            let d = Objeto(IDispatch::try_from(&d)?);
            let r = match a.id {
                "docx" => d.chamar("SaveAs2", vec![para.into(), 16.into()]),
                _ => d.chamar("ExportAsFixedFormat", vec![para.into(), 17.into()]),
            };
            let _ = d.chamar("Close", vec![0.into()]);
            r.map(drop)
        }
    }
}
fn documento(de: &str, para: &str, a: &Alvo) -> Feito<()> {
    let programa = if a.id == "docx" { "Word.Application" } else { do_office(&fim(de)) };
    if let Ok(app) = unsafe { Objeto::abrir(programa) } {
        // O PowerPoint é um só: se a pessoa está com ele aberto, é o dela, e não se fecha
        let vazio = |o: Result<Objeto>| unsafe { o.and_then(|o| i32::try_from(&o.fazer("Count", DISPATCH_PROPERTYGET, vec![])?)) }.unwrap_or(1) == 0;
        let nosso = programa != "PowerPoint.Application" || vazio(unsafe { app.pegar("Presentations") });
        let r = unsafe { pelo_office(&app, de, para, a) };
        if nosso {
            let _ = unsafe { app.chamar("Quit", vec![]) };
        }
        return r.map_err(sem("o Office não conseguiu converter"));
    }
    let soffice = ["ProgramFiles", "ProgramFiles(x86)"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .map(|p| format!(r"{p}\LibreOffice\program\soffice.exe"))
        .find(|p| existe(p));
    let Some(soffice) = soffice.filter(|_| a.id == "pdf") else {
        return Err(match a.id {
            "docx" => "para virar Word, o PC precisa ter o Word instalado",
            _ => "para isto, o PC precisa ter o Office ou o LibreOffice instalado",
        }
        .into());
    };
    // Ele escolhe o nome, então grava numa pasta só nossa
    let pasta = std::env::temp_dir().join(format!("ilha-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&pasta);
    let mut c = Command::new(soffice);
    let foi = c
        .args(["--headless", "--norestore", "--convert-to", "pdf", "--outdir"])
        .arg(&pasta)
        .arg(de)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .status();
    let saiu = std::fs::read_dir(&pasta).ok().and_then(|mut l| l.next()?.ok()).map(|a| a.path());
    let r = match (foi, saiu) {
        (Ok(_), Some(p)) => std::fs::copy(p, para).map(drop).map_err(|e| format!("não gravei ({e})")),
        _ => Err("o LibreOffice não conseguiu converter".into()),
    };
    let _ = std::fs::remove_dir_all(&pasta);
    r
}
