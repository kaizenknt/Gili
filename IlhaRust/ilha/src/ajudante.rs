//! Quem conversa com o Explorador do Windows por nós. Pedir a ele um ícone, uma miniatura ou a lista de programas traz
//! para dentro do processo bibliotecas dele e de outros programas, que não saem mais da memória. Por isso quem pede é
//! outra cópia deste programa: ela responde por um cano, espera mais um pouco e fecha, e leva tudo com ela.
//! Se um complemento de outro programa travar no meio, quem cai é ela, e não a ilha.
use crate::midia::Capa;
use crate::{apps, icones};
use std::io::{BufRead, BufReader, Error, Read, Result, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::Debug::{SetErrorMode, SEM_FAILCRITICALERRORS};

const PEDIDO: &str = "--ajudante";
const LISTA: &str = "lista";
/// Uma imagem de 256 por 256 tem 256 KB; mais que isto é resposta estragada.
const MAIOR: usize = 16 << 20;

pub struct Ajudante {
    processo: Child,
    pergunta: Option<ChildStdin>,
    resposta: BufReader<ChildStdout>,
}
impl Ajudante {
    pub fn novo() -> Result<Ajudante> {
        let mut c = Command::new(std::env::current_exe()?);
        let c = c.arg(PEDIDO).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut processo = c.spawn()?;
        let (pergunta, resposta) = (processo.stdin.take(), processo.stdout.take());
        Ok(Ajudante {
            processo,
            pergunta,
            resposta: BufReader::new(resposta.ok_or_else(|| Error::other("sem resposta"))?),
        })
    }
    fn perguntar(&mut self, linha: String) -> Result<()> {
        let p = self.pergunta.as_mut().ok_or_else(|| Error::other("sem pergunta"))?;
        p.write_all(linha.as_bytes())?;
        p.flush()
    }
    fn numero(&mut self) -> Result<u32> {
        let mut b = [0; 4];
        self.resposta.read_exact(&mut b)?;
        Ok(u32::from_le_bytes(b))
    }
    fn bytes(&mut self, n: usize) -> Result<Vec<u8>> {
        if n > MAIOR {
            return Err(Error::other("resposta grande demais"));
        }
        let mut b = vec![0; n];
        self.resposta.read_exact(&mut b)?;
        Ok(b)
    }
    /// `Ok(None)`: ele respondeu que não há imagem. Um erro quer dizer que o ajudante caiu.
    pub fn icone(&mut self, caminho: &str, tamanho: u32, janela: isize) -> Result<Option<Capa>> {
        if caminho.contains(['\n', '\r']) {
            return Ok(None);
        }
        self.perguntar(format!("{tamanho}\t{janela}\t{caminho}\n"))?;
        let (w, h) = (self.numero()?, self.numero()?);
        if w == 0 {
            return Ok(None);
        }
        let pixels = self.bytes((w as usize).saturating_mul(h as usize).saturating_mul(4))?;
        Ok(Some(Capa { w, h, pixels }))
    }
    /// O nome e o endereço de cada programa instalado.
    pub fn programas(&mut self) -> Result<Vec<(String, String)>> {
        self.perguntar(format!("{LISTA}\n"))?;
        let n = self.numero()? as usize;
        serde_json::from_slice(&self.bytes(n)?).map_err(Error::other)
    }
}
impl Drop for Ajudante {
    fn drop(&mut self) {
        self.pergunta.take(); // sem ninguém do outro lado, ele fecha
        let _ = self.processo.wait();
    }
}

/// Se é esta a cópia que ajuda, faz o serviço inteiro. Devolve se era.
pub fn ser(argumentos: &[String]) -> bool {
    if !argumentos.iter().any(|a| a == PEDIDO) {
        return false;
    }
    unsafe {
        SetErrorMode(SEM_FAILCRITICALERRORS);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let _ = responder();
        // Sem CoUninitialize: um complemento de outro programa pode demorar nele, e o processo já vai fechar
    }
    true
}
unsafe fn responder() -> Result<()> {
    let mut saida = std::io::stdout().lock();
    for linha in std::io::stdin().lock().lines() {
        let linha = linha?;
        if linha == LISTA {
            let lista = apps::da_pasta_de_apps().unwrap_or_default();
            let t = serde_json::to_vec(&lista).unwrap_or_default();
            saida.write_all(&(t.len() as u32).to_le_bytes())?;
            saida.write_all(&t)?;
        } else {
            let mut p = linha.splitn(3, '\t');
            let tamanho = p.next().and_then(|t| t.parse().ok()).unwrap_or(48);
            let janela = p.next().and_then(|t| t.parse().ok()).unwrap_or(0);
            let c = icones::ler(p.next().unwrap_or(""), tamanho, janela).ok().filter(|c| c.w > 0);
            let (w, h) = c.as_ref().map_or((0, 0), |c| (c.w, c.h));
            saida.write_all(&w.to_le_bytes())?;
            saida.write_all(&h.to_le_bytes())?;
            if let Some(c) = c {
                saida.write_all(&c.pixels)?;
            }
        }
        saida.flush()?;
    }
    Ok(())
}
