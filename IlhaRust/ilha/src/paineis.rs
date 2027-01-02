//! O que cada painel mostra e o que acontece ao clicar.
use crate::ar::{self, Recado, Visto};
use crate::converter::{self, Situacao};
use crate::discos::{self, Disco};
use crate::evento::{Evento, NoPainel};
use crate::mixer::Mixer;
use crate::painel::{Feito, Painel, AMBIENTE, CAPA};
use crate::rapido::{self, Novidade, Saida};
use crate::recorte::Oque;
use crate::util::{self, Comando};
use crate::{celular, energia, icones, janelas, leitor, microfone, midia, modos, pareado, quem, socorro, uso};
use nucleo::alarme::{self, Alarme};
use nucleo::ar::{Pedido, EXTRAS, LATERAL, MODOS, VENTOS, VERTICAL};
use nucleo::blocos::{self, ATALHOS, BLOCOS};
use nucleo::config::Config;
use nucleo::cores::Cores;
use nucleo::jogos::{Jogos, LUGARES};
use nucleo::painel::{posicao, somar_mes, Linha};
use nucleo::pc::{Fim, Ordem, Quando};
use nucleo::uso::{Historico, PERIODOS};
use nucleo::widgets::{duracao, Clima, TempoDeTela};
use smooth_compose::{Bitmap, Gfx};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Shell::*;

const RASTROS: [(&str, &str); 4] = [("Nenhum", "Não"), ("Cometa", "Cometa"), ("Faiscas", "Faíscas"), ("Bolhas", "Bolhas")];
/// De quantas em quantas tarefas a lista rola.
const TAREFAS_NA_TELA: usize = 8;
// Números das linhas; de 100 em diante são itens de lista
const LISTA: u32 = 100;
/// Os deslizadores de brilho, de dois em dois.
const BRILHO: u32 = 40;
/// Os quatro modos, um número para cada.
const MODO: u32 = 32;
/// Os botões da música.
const MUSICA: u32 = 60;
const TODOS_OS_BRILHOS: u32 = 18;
const MICROFONE: u32 = 20;
/// Os atalhos, na ordem de `ATALHOS`.
const ATALHO: u32 = 70;
/// De dois em dois: abrir e ejetar.
const DISCO: u32 = 180;
/// Na hora de organizar: de três em três, os blocos ou os atalhos.
const ORGANIZAR: u32 = 200;
/// Há uma sessão de foco agora.
pub static EM_FOCO: AtomicBool = AtomicBool::new(false);

enum Dados {
    Mixer(Option<Mixer>),
    Jogos {
        auto: bool,
        alto: bool,
        leve: bool,
        animar: bool,
        rastro: usize,
        medidor: usize,
        /// O Windows já deixa contar os quadros.
        fps: bool,
    },
    /// Os jogos vistos; com um aberto, as escolhas dele.
    Perfis {
        jogos: Jogos,
        aberto: Option<usize>,
        rolagem: usize,
    },
    Tarefas {
        lista: Vec<(String, bool)>,
        rolagem: usize,
    },
    Notas,
    Mes {
        visto: (i32, u32),
        hoje: (i32, u32, u32),
    },
    Tempo {
        hoje: TempoDeTela,
        antes: Historico,
        /// Qual de `PERIODOS`.
        periodo: usize,
        so_jogos: bool,
        /// O nome do arquivo de cada jogo já visto.
        jogos: Vec<String>,
        contando: bool,
    },
    Pasta {
        pasta: PathBuf,
        arquivos: Vec<(PathBuf, SystemTime)>,
    },
    /// O tempo, e quando o sol nasce e se põe.
    Clima(Clima, Option<(u32, u32)>),
    Rapido(Box<Rapido>),
    Responder(crate::responder::Mensagem),
    Qr(String, Option<nucleo::qr::Qr>),
    /// O que mostrar é com `converter::como_esta`.
    Converter,
    /// Enquanto existe, a ilha passa na frente dos outros programas.
    Socorro(#[allow(dead_code)] socorro::Acompanhando),
    /// Com `quem::como_esta`.
    Quem,
    /// Com `celular::como_esta`.
    Celular,
    Ar {
        visto: Visto,
        envia: Sender<Recado>,
        /// O último clique.
        clique: Option<Instant>,
        /// As outras funções estão à mostra.
        mais: bool,
        bipe: bool,
    },
    Telas(crate::telas::Estado),
    /// Desligar: qual dos três, para quando se escolher o tempo.
    Energia(usize),
    /// Com `pareado::como_esta`.
    Aparelhos,
    /// Os marcados, e se o último texto não tinha uma hora.
    Alarmes(Vec<Alarme>, bool),
}
/// A música que está tocando, para o painel da ilha.
#[derive(Clone, Default)]
pub struct Tocando {
    pub titulo: String,
    pub artista: String,
    pub tocando: bool,
    pub tempo: Option<(u64, u64)>,
    pub letra: Option<(String, String)>,
    /// Quanto a pessoa já adiantou a letra, em milissegundos.
    pub ajuste: i64,
    pub capa: Option<Rc<Bitmap>>,
    pub ambiente: Option<Rc<Bitmap>>,
}
/// O painel da ilha.
struct Rapido {
    musica: Option<Tocando>,
    /// O andamento está na mão, nesta parte da música: até soltar, vale isto.
    arrastando: Option<f32>,
    /// A lista de por onde o som sai está aberta.
    escolher_saida: bool,
    /// Um brilho para cada monitor, em vez de um só para todos.
    cada_brilho: bool,
    /// Os botões de adiantar e atrasar a letra estão à mostra.
    acertar_letra: bool,
    /// Escolhendo o que aparece: 0 são os blocos e 1 os atalhos.
    organizando: Option<usize>,
    /// A posição em `BLOCOS` e em `ATALHOS`, e se aparece.
    blocos: Vec<(usize, bool)>,
    atalhos: Vec<(usize, bool)>,
    minuto: u32,
    data: String,
    clima: Clima,
    sol: Option<(u32, u32)>,
    som: Option<Mixer>,
    saidas: Vec<Saida>,
    brilhos: Vec<(String, f32)>,
    discos: Vec<Disco>,
    wifi: Option<bool>,
    bluetooth: Option<bool>,
    escuro: bool,
    /// Qual dos modos.rs.
    modo: usize,
    mudar_brilho: Sender<(usize, f32)>,
    mudar_radio: Sender<(bool, bool)>,
}
impl Rapido {
    fn novo(cfg: &Config) -> Rapido {
        let cidade = cidade();
        let (clima, sol) = leitor::ceu(&cidade);
        let mut r = Rapido {
            musica: None,
            arrastando: None,
            escolher_saida: false,
            cada_brilho: false,
            acertar_letra: false,
            organizando: None,
            blocos: blocos::blocos(&cfg.painel_blocos),
            atalhos: blocos::atalhos(&cfg.painel_atalhos),
            minuto: 0,
            data: String::new(),
            clima,
            sol,
            som: Mixer::novo().ok(),
            saidas: rapido::saidas(),
            brilhos: vec![],
            discos: vec![],
            wifi: None,
            bluetooth: None,
            escuro: crate::tema::escuro(),
            modo: modos::qual(&cfg.modo_atual),
            mudar_brilho: rapido::brilho(),
            mudar_radio: rapido::radios(),
        };
        r.hora();
        if r.blocos.iter().any(|b| b.1 && BLOCOS[b.0].0 == "discos") {
            discos::procurar();
        }
        r
    }
    /// Devolve se o minuto virou.
    fn hora(&mut self) -> bool {
        let t = unsafe { GetLocalTime() };
        let agora = t.wHour as u32 * 60 + t.wMinute as u32;
        self.data = nucleo::texto::data(t.wDayOfWeek, t.wDay, t.wMonth);
        std::mem::replace(&mut self.minuto, agora) != agora
    }
    fn linhas(&self) -> Vec<Linha> {
        if let Some(q) = self.organizando {
            return self.organizar(q);
        }
        let mut l = vec![];
        for (i, _) in self.blocos.iter().filter(|b| b.1) {
            match BLOCOS[*i].0 {
                "musica" => self.da_musica(&mut l),
                "ceu" => l.push(Linha::Ceu {
                    id: 1,
                    minuto: self.minuto,
                    sol: self.sol.unwrap_or(nucleo::ceu::SEM_CIDADE),
                    data: self.data.clone(),
                    clima: nucleo::widgets::resumo(&self.clima),
                }),
                "ligas" => {
                    let mut ligas = vec![];
                    if let Some(sim) = self.wifi {
                        ligas.push((2, '\u{E701}', "Wi-Fi".to_string(), sim));
                    }
                    if let Some(sim) = self.bluetooth {
                        ligas.push((3, '\u{E702}', "Bluetooth".to_string(), sim));
                    }
                    ligas.push((4, '\u{E708}', "Modo escuro".to_string(), self.escuro));
                    l.push(Linha::Ligas(ligas));
                }
                "modos" => l.push(Linha::Escolha {
                    id: MODO,
                    opcoes: modos::MODOS.map(String::from).to_vec(),
                    marcada: self.modo,
                }),
                "brilho" => self.do_brilho(&mut l),
                "som" => self.do_som(&mut l),
                "discos" => l.extend(self.discos.iter().take(4).enumerate().map(|(i, d)| Linha::Disco {
                    id: DISCO + i as u32 * 2,
                    nome: d.nome.clone(),
                    livre: d.livre.clone(),
                })),
                "microfone" => {
                    if let (Some(quem), Some(nivel)) = (microfone::quem(), microfone::nivel()) {
                        let mudo = microfone::mudo();
                        let nome = format!("Microfone{}: {quem}", if mudo { " mudo" } else { "" });
                        l.push(volume(MICROFONE, '\u{E720}', nome, nivel, mudo, None));
                    }
                }
                _ => {
                    let a: Vec<_> = self.atalhos.iter().filter(|a| a.1).map(|a| self.atalho(a.0)).collect();
                    if !a.is_empty() {
                        l.push(Linha::Atalhos(a));
                    }
                }
            }
        }
        l.push(Linha::Rodape(vec![(15, '\u{E70F}'), (16, '\u{E713}')]));
        l
    }
    fn atalho(&self, i: usize) -> (u32, char, String, bool) {
        let a = &ATALHOS[i];
        (
            ATALHO + i as u32,
            a.glifo,
            a.nome.into(),
            match a.chave {
                "foco" => EM_FOCO.load(Relaxed),
                "energia" => energia::marcado().is_some() || energia::acordado().is_some(),
                _ => false,
            },
        )
    }
    fn da_musica(&self, l: &mut Vec<Linha>) {
        let Some(m) = &self.musica else { return };
        l.push(Linha::Musica {
            id: MUSICA,
            titulo: m.titulo.clone(),
            artista: m.artista.clone(),
            tocando: m.tocando,
            tempo: m.tempo.map(|(ms, total)| (self.arrastando.map_or(ms, |p| (total as f32 * p) as u64), total)),
            letra: m.letra.clone(),
        });
        if m.letra.is_some() && self.acertar_letra {
            let quanto = |sim: bool| match m.ajuste {
                a if a != 0 && (a > 0) == sim => format!(" ({:.1} s)", a.abs() as f32 / 1000.0).replace('.', ","),
                _ => String::new(),
            };
            l.push(Linha::Botoes(vec![
                (MUSICA + 5, '\u{E76B}', format!("Atrasar letra{}", quanto(false))),
                (MUSICA + 4, '\u{E76C}', format!("Adiantar letra{}", quanto(true))),
            ]));
        }
    }
    fn do_brilho(&self, l: &mut Vec<Linha>) {
        let varios = self.brilhos.len() > 1;
        if varios {
            let media = self.brilhos.iter().map(|b| b.1).sum::<f32>() / self.brilhos.len() as f32;
            l.push(volume(TODOS_OS_BRILHOS, '\u{E706}', String::new(), media, false, Some((14, self.cada_brilho))));
        }
        if !varios || self.cada_brilho {
            for (i, (nome, nivel)) in self.brilhos.iter().enumerate() {
                l.push(volume(
                    BRILHO + i as u32 * 2,
                    '\u{E706}',
                    if varios { nome.clone() } else { String::new() },
                    *nivel,
                    false,
                    None,
                ));
            }
        }
    }
    fn do_som(&self, l: &mut Vec<Linha>) {
        if let Some(m) = &self.som {
            let (nivel, mudo) = m.geral();
            let seta = (self.saidas.len() > 1).then_some((12, self.escolher_saida));
            l.push(volume(10, '\u{E767}', String::new(), nivel, mudo, seta));
        }
        for (i, s) in self.saidas.iter().enumerate().take(if self.escolher_saida { 6 } else { 0 }) {
            l.push(Linha::Item {
                id: LISTA + i as u32,
                texto: s.nome.clone(),
                direita: if s.atual { "em uso" } else { "" }.into(),
                destaque: s.atual,
            });
        }
    }
    fn organizar(&self, qual: usize) -> Vec<Linha> {
        let mut l = vec![
            Linha::Titulo("O que aparece aqui".into(), Some((15, '\u{E73E}'))),
            Linha::Escolha {
                id: 30,
                opcoes: vec!["Partes".into(), "Atalhos".into()],
                marcada: qual,
            },
        ];
        let lista = if qual == 0 { &self.blocos } else { &self.atalhos };
        l.extend(lista.iter().enumerate().map(|(i, (qual_e, ligado))| Linha::Bloco {
            id: ORGANIZAR + i as u32 * 3,
            nome: if qual == 0 { BLOCOS[*qual_e].1 } else { ATALHOS[*qual_e].nome }.into(),
            ligado: *ligado,
        }));
        l
    }
    /// Um clique na lista de organizar: liga e desliga, sobe ou desce.
    fn arrumar(&mut self, id: u32) {
        let qual = self.organizando.unwrap_or(0);
        let lista = if qual == 0 { &mut self.blocos } else { &mut self.atalhos };
        let (i, oque) = ((id / 3) as usize, id % 3);
        if i >= lista.len() {
            return;
        }
        match oque {
            0 => lista[i].1 = !lista[i].1,
            1 if i > 0 => lista.swap(i, i - 1),
            2 if i + 1 < lista.len() => lista.swap(i, i + 1),
            _ => return,
        }
        let (chave, guardar) = match qual {
            0 => ("PainelBlocos", blocos::guardar(lista, |i| BLOCOS[i].0)),
            _ => ("PainelAtalhos", blocos::guardar(lista, |i| ATALHOS[i].chave)),
        };
        util::mudar_json(|j| j[chave] = guardar.into());
    }
}
/// Os arquivos soltos e para o que eles podem virar; depois, quanto falta e o que saiu.
fn do_conversor() -> Vec<Linha> {
    let nome = |c: &str| c.rsplit('\\').next().unwrap_or(c).to_string();
    let titulo = |t: &str| Linha::Titulo(t.into(), None);
    let (arquivos, situacao) = converter::como_esta();
    let item = |id, texto: &str, direita: String, destaque| Linha::Item {
        id,
        texto: texto.into(),
        direita,
        destaque,
    };
    match situacao {
        Situacao::Escolher if arquivos.is_empty() => vec![
            titulo("Converter"),
            Linha::Nota("Arraste vídeos, músicas, imagens, PDF ou documentos até a ilha e solte em Converter.".into(), 2),
        ],
        Situacao::Escolher => {
            let quais = nucleo::converter::alvos(&arquivos);
            if quais.is_empty() {
                let porque = if arquivos.len() > 1 {
                    "Solte só arquivos do mesmo tipo: só vídeos, só imagens..."
                } else {
                    "Este tipo de arquivo não dá para converter."
                };
                return vec![titulo("Converter"), Linha::Nota(porque.into(), 2)];
            }
            let oque = match &arquivos[..] {
                [um] => nome(um),
                l => format!("{} arquivos", l.len()),
            };
            vec![
                titulo("Converter para"),
                Linha::Nota(oque, 1),
                Linha::Atalhos(quais.iter().enumerate().map(|(i, a)| (LISTA + i as u32, a.glifo, a.nome.into(), false)).collect()),
                Linha::Nota("Fica na mesma pasta, e o original não muda.".into(), 1),
            ]
        }
        Situacao::Andando { nome, feitos, total, parte } => {
            let mut l = vec![
                titulo(&if total > 1 {
                    format!("Convertendo {} de {total}", (feitos + 1).min(total))
                } else {
                    "Convertendo".into()
                }),
                Linha::Uso {
                    nome,
                    tempo: format!("{:.0}%", parte * 100.0),
                    parte,
                },
                Linha::Nota("Pode fechar: a ilha avisa quando terminar.".into(), 1),
            ];
            if converter::da_para_cancelar() {
                l.push(item(1, "Cancelar", String::new(), true));
            }
            l
        }
        Situacao::Pronto(sairam, erro) => {
            let mut l = vec![titulo(if sairam.is_empty() { "Não deu" } else { "Pronto" })];
            for (i, s) in sairam.iter().enumerate().take(5) {
                let peso = std::fs::metadata(s)
                    .ok()
                    .filter(|m| m.is_file())
                    .map_or("abrir".into(), |m| nucleo::converter::tamanho(m.len()));
                l.push(item(LISTA + i as u32, &nome(s), peso, false));
            }
            if let Some(e) = erro {
                l.push(Linha::Nota(e, 3));
            }
            if !sairam.is_empty() {
                l.push(item(2, "Abrir a pasta", String::new(), true));
            }
            l.push(item(3, "Converter para outro formato", String::new(), true));
            l
        }
    }
}
fn do_socorro() -> Vec<Linha> {
    let mut l = vec![Linha::Titulo("O que está pesando".into(), None)];
    let lista = socorro::como_esta();
    if lista.is_empty() {
        l.push(Linha::Nota("Olhando os programas abertos...".into(), 1));
        return l;
    }
    if lista.iter().any(|p| p.0.travado) {
        l[0] = Linha::Titulo("Parou de responder".into(), None);
    }
    for (i, (p, botao)) in lista.iter().enumerate() {
        l.push(Linha::Programa {
            id: LISTA + i as u32,
            caminho: p.caminho.clone(),
            nome: crate::programas::nome_do_arquivo(&p.caminho),
            detalhe: nucleo::socorro::detalhe(p),
            alerta: p.travado,
            botao: botao.to_string(),
        });
    }
    if lista.iter().any(|p| p.1 == "Forçar") {
        l.push(Linha::Nota("Forçar fecha na hora e perde o que não foi salvo.".into(), 1));
    }
    l.push(Linha::Botoes(vec![
        (1, '\u{E777}', "Reiniciar o Explorador".into()),
        (2, '\u{E9D9}', "Gerenciador".into()),
    ]));
    l
}
fn do_quem() -> Vec<Linha> {
    let e = quem::como_esta();
    let titulo = |t: &str| Linha::Titulo(t.into(), None);
    let nota = |t: &str, n| Linha::Nota(t.into(), n);
    let nome = match &e.arquivos[..] {
        [] => {
            return vec![
                titulo("Quem está usando"),
                nota("Arraste até a ilha o arquivo ou a pasta que não se deixa apagar e solte em Quem usa.", 2),
            ]
        }
        [um] => um.rsplit('\\').next().unwrap_or(um).to_string(),
        l => format!("{} arquivos", l.len()),
    };
    let mut l = vec![titulo("Quem está usando"), nota(&nome, 1)];
    match () {
        _ if e.quem.is_empty() && e.procurando => l.push(nota("Procurando...", 1)),
        _ if e.erro => l.push(nota("O Windows não soube responder. Tente de novo.", 1)),
        _ if e.quem.is_empty() => l.push(nota("Nenhum programa está usando agora. Se ainda não apagar, pode ser falta de permissão.", 2)),
        _ => {}
    }
    for (i, q) in e.quem.iter().enumerate().take(8) {
        l.push(Linha::Programa {
            id: LISTA + i as u32,
            caminho: q.caminho.clone(),
            nome: q.nome.clone(),
            detalhe: if q.botao.is_empty() {
                "É do Windows, não dá para fechar por aqui"
            } else {
                "Está com o arquivo aberto"
            }
            .into(),
            alerta: false,
            botao: q.botao.into(),
        });
    }
    if e.quem.iter().any(|q| q.botao == "Forçar") {
        l.push(nota("Forçar fecha na hora e perde o que não foi salvo.", 1));
    }
    if e.so_parte {
        l.push(nota("A pasta é grande: olhei só os primeiros 2000 arquivos.", 1));
    }
    l.push(Linha::Botoes(vec![(1, '\u{E72C}', "Procurar de novo".into())]));
    l
}
fn do_celular() -> Vec<Linha> {
    let e = celular::como_esta();
    let titulo = |t: &str| Linha::Titulo(t.into(), None);
    let nota = |t: &str, n| Linha::Nota(t.into(), n);
    if let Some(erro) = e.erro {
        return vec![titulo("Celular"), nota(erro, 2), Linha::Botoes(vec![(1, '\u{E72C}', "Tentar de novo".into())])];
    }
    let Some(q) = nucleo::qr::Qr::de(&e.endereco).filter(|_| !e.endereco.is_empty()) else {
        return vec![
            titulo("Celular"),
            nota("Ficou dez minutos sem uso e saiu do ar.", 1),
            Linha::Botoes(vec![(1, '\u{E72C}', "Abrir de novo".into())]),
        ];
    };
    let mut l = vec![titulo("Aponte a câmera do celular"), Linha::Qr(q)];
    l.push(match e.arquivos.is_empty() {
        true => nota(
            "No celular, escolha o que mandar para o PC. Para o contrário, solte um arquivo na ilha, em Celular.",
            2,
        ),
        false => nota(&celular::quantos(&e.arquivos), 1),
    });
    match e.andando {
        Some((nome, parte)) => l.push(Linha::Uso {
            nome,
            tempo: format!("{:.0}%", parte * 100.0),
            parte,
        }),
        None if !e.feito.is_empty() => l.push(nota(&e.feito, 1)),
        None => l.push(nota("Os dois precisam estar no mesmo Wi-Fi. Se o Windows perguntar, permita o acesso.", 2)),
    }
    l.push(Linha::Botoes(vec![(2, '\u{E71A}', "Parar".into()), (3, '\u{E8EA}', "Gili no celular".into())]));
    l
}
fn dos_aparelhos() -> Vec<Linha> {
    let e = pareado::como_esta();
    let mut l = vec![Linha::Titulo("Gili no celular".into(), None)];
    if let Some(erro) = e.erro {
        l.push(Linha::Nota(erro.into(), 2));
    }
    if let Some(q) = e.convite.as_deref().and_then(nucleo::qr::Qr::de) {
        l.push(Linha::Qr(q));
        l.push(Linha::Nota(
            "Aponte a câmera e toque em Parear. Depois, no iPhone: Compartilhar, Adicionar à Tela de Início.".into(),
            3,
        ));
        l.push(Linha::Nota(
            "No mesmo Wi-Fi do PC. Se o Windows perguntar, permita o acesso. O código vale por cinco minutos.".into(),
            3,
        ));
        l.push(Linha::Botoes(vec![(3, '\u{E711}', "Esconder o código".into())]));
        return l;
    }
    if e.lista.is_empty() {
        l.push(Linha::Nota(
            "Controle a música e o PC, mande links, fotos e arquivos, e veja o que copiou aqui. Não precisa instalar nada.".into(),
            3,
        ));
    }
    for (i, (nome, aqui)) in e.lista.iter().enumerate() {
        l.push(Linha::Programa {
            id: LISTA + i as u32,
            caminho: String::new(),
            nome: nome.clone(),
            detalhe: if *aqui { "Aberto agora".into() } else { "Pareado".into() },
            alerta: false,
            botao: "Remover".into(),
        });
    }
    let parear = if e.lista.is_empty() { "Parear um celular" } else { "Parear outro" };
    let mut b = vec![];
    if e.lista.len() < nucleo::pareado::MAIS {
        b.push((1, '\u{ED14}', parear.to_string()));
    }
    if e.ligado {
        b.push((2, '\u{E7E8}', "Desligar".into()));
    }
    l.push(Linha::Botoes(b));
    l
}
fn do_telas(e: &crate::telas::Estado) -> Vec<Linha> {
    let mut l = vec![Linha::Titulo("Tela".into(), Some((1, '\u{E713}')))];
    if crate::telas::testando() {
        l.push(Linha::Nota("Ficou bom? Sem resposta, volta sozinho em alguns segundos.".into(), 2));
        l.push(Linha::Botoes(vec![(2, '\u{E73E}', "Manter".into()), (3, '\u{E7A7}', "Voltar".into())]));
        return l;
    }
    if e.varios {
        l.push(Linha::Nota("Com o segundo monitor".into(), 1));
        l.push(Linha::Escolha {
            id: 10,
            opcoes: crate::telas::JEITOS.map(String::from).to_vec(),
            marcada: e.jeito.unwrap_or(usize::MAX),
        });
    }
    for (i, m) in e.monitores.iter().enumerate().take(4) {
        let nome = if e.monitores.len() > 1 {
            format!("Monitor {}", i + 1)
        } else {
            "Atualização".into()
        };
        l.push(Linha::Nota(format!("{nome}, {} x {}", m.tamanho.0, m.tamanho.1), 1));
        l.push(Linha::Escolha {
            id: LISTA + i as u32 * 10,
            opcoes: m.taxas.iter().map(|t| format!("{t} Hz")).collect(),
            marcada: m.taxas.iter().position(|t| *t == m.agora).unwrap_or(usize::MAX),
        });
    }
    l
}
const FINS: [Fim; 3] = [Fim::Desligar, Fim::Reiniciar, Fim::Suspender];
/// Daqui a quantos minutos.
const DEPOIS: [(u32, &str); 4] = [(15, "15 min"), (30, "30 min"), (60, "1 h"), (120, "2 h")];
const ACORDADO: [(u32, &str); 4] = [(60, "1 h"), (120, "2 h"), (240, "4 h"), (0, "Sempre")];
fn do_energia(fim: usize) -> Vec<Linha> {
    let mut l = vec![Linha::Titulo("Energia".into(), None)];
    match energia::marcado() {
        Some((f, hora)) => {
            l.push(Linha::Nota(format!("O PC {} às {hora}. No último minuto a ilha avisa.", f.verbo()), 2));
            l.push(Linha::Botoes(vec![(1, '\u{E711}', "Cancelar".into())]));
        }
        None => {
            l.push(Linha::Escolha {
                id: 10,
                opcoes: FINS.iter().map(|f| f.nome().into()).collect(),
                marcada: fim,
            });
            l.push(Linha::Nota("Daqui a quanto tempo".into(), 1));
            l.push(Linha::Escolha {
                id: 20,
                opcoes: DEPOIS.iter().map(|d| d.1.into()).collect(),
                marcada: usize::MAX,
            });
        }
    }
    l.push(Linha::Risco);
    let acordado = energia::acordado();
    l.push(Linha::Chave {
        id: 2,
        titulo: "Não deixar o PC dormir".into(),
        detalhe: match &acordado {
            Some(Some(h)) => format!("Até as {h}"),
            Some(None) => "Até você desligar".into(),
            None => "Nem apagar a tela".into(),
        },
        ligada: acordado.is_some(),
    });
    l.push(Linha::Escolha {
        id: 30,
        opcoes: ACORDADO.iter().map(|d| d.1.into()).collect(),
        marcada: if acordado == Some(None) { 3 } else { usize::MAX },
    });
    l
}
/// Os botões do ar-condicionado.
fn do_ar(v: &Visto, mais: bool, bipe: bool) -> Vec<Linha> {
    let de_novo = Linha::Item {
        id: 1,
        texto: "Procurar de novo".into(),
        direita: String::new(),
        destaque: true,
    };
    let simples = |t: String, linhas| vec![Linha::Titulo("Ar-condicionado".into(), None), Linha::Nota(t, linhas)];
    let (nomes, qual, e) = match v {
        Visto::Procurando => return simples("Procurando o ar na sua rede...".into(), 1),
        Visto::NaoAchei => {
            let mut l = simples(
                "Não achei. O PC e o ar precisam estar no mesmo roteador. Se o Windows perguntar sobre o firewall, permita na rede privada.".into(),
                3,
            );
            l.push(de_novo);
            return l;
        }
        Visto::Calado(porque) => {
            let mut l = simples(format!("Achei o ar, mas ele não conversa ({porque})."), 2);
            l.push(de_novo);
            return l;
        }
        Visto::Pronto { nomes, qual, e } => (nomes, *qual, e),
    };
    let mut l = vec![Linha::Titulo("Ar-condicionado".into(), Some((1, '\u{E72C}')))];
    if nomes.len() > 1 {
        l.push(Linha::Escolha {
            id: 60,
            opcoes: nomes.iter().take(4).cloned().collect(),
            marcada: qual,
        });
    }
    l.push(Linha::Chave {
        id: 2,
        titulo: if e.ligado { "Ligado" } else { "Desligado" }.into(),
        detalhe: e.ambiente.map_or(String::new(), |a| format!("Ambiente em {a}°")),
        ligada: e.ligado,
    });
    if !e.ligado {
        return l; // desligado, o resto não faz nada
    }
    l.push(Linha::Graus {
        id: 3,
        graus: format!("{}°", e.graus),
        detalhe: MODOS[e.o_modo()].1.into(),
        aceso: true,
    });
    l.push(Linha::Escolha {
        id: 10,
        opcoes: MODOS.iter().map(|m| m.1.into()).collect(),
        marcada: e.o_modo(),
    });
    l.push(Linha::Nota("Velocidade do vento".into(), 1));
    l.push(Linha::Escolha {
        id: 20,
        opcoes: VENTOS.iter().map(|m| m.1.into()).collect(),
        marcada: e.o_vento(),
    });
    l.push(Linha::Ligas(vec![
        (30, '\u{E945}', "Turbo".into(), e.turbo),
        (31, '\u{E74F}', "Silencioso".into(), e.silencioso),
        (32, '\u{E706}', "Visor aceso".into(), e.visor),
    ]));
    if mais {
        for (id, nome, opcoes, em) in [(40, "Ar para cima e para baixo", VERTICAL, e.vertical), (50, "Ar para os lados", LATERAL, e.lateral)] {
            if let Some(em) = em {
                l.push(Linha::Nota(nome.into(), 1));
                l.push(Linha::Escolha {
                    id,
                    opcoes: opcoes.iter().map(|o| o.1.into()).collect(),
                    marcada: nucleo::ar::direcao(em),
                });
            }
        }
        l.push(Linha::Nota("Outras funções".into(), 1));
        let mut botoes: Vec<_> = (EXTRAS.iter().zip(e.extras).enumerate())
            .filter_map(|(i, (x, sim))| Some((70 + i as u32, x.glifo, x.nome.to_string(), sim?)))
            .collect();
        botoes.push((79, '\u{EA8F}', "Bipe".into(), bipe));
        l.push(Linha::Atalhos(botoes));
        let falta = ar::falta();
        l.push(Linha::Nota(
            match falta {
                Some(s) => {
                    let t = unsafe { GetLocalTime() };
                    let m = (t.wHour as u64 * 3600 + t.wMinute as u64 * 60 + t.wSecond as u64 + s) / 60 % 1440;
                    format!("Desliga sozinho às {:02}:{:02}", m / 60, m % 60)
                }
                None => "Desligar sozinho".into(),
            },
            1,
        ));
        l.push(Linha::Escolha {
            id: 80,
            opcoes: SOZINHO.iter().map(|o| o.1.into()).collect(),
            // Marcado, vale o menor tempo em que ainda cabe o que falta
            marcada: falta.map_or(0, |s| SOZINHO.iter().position(|o| s <= o.0 * 60).unwrap_or(SOZINHO.len() - 1).max(1)),
        });
    }
    l.push(Linha::Item {
        id: 5,
        texto: if mais { "Menos opções" } else { "Mais opções" }.into(),
        direita: if mais { "" } else { "direção, sono, timer" }.into(),
        destaque: true,
    });
    l
}
/// Daqui a quantos minutos o ar desliga.
const SOZINHO: [(u64, &str); 5] = [(0, "Não"), (30, "30 min"), (60, "1 h"), (120, "2 h"), (240, "4 h")];
fn volume(id: u32, glifo: char, nome: String, nivel: f32, mudo: bool, seta: Option<(u32, bool)>) -> Linha {
    Linha::Volume {
        id,
        caminho: String::new(),
        glifo,
        nome,
        nivel,
        mudo,
        seta,
    }
}
pub struct Aberto {
    pub qual: Comando,
    painel: Painel,
    dados: Dados,
    icones: HashMap<String, Option<Rc<Bitmap>>>,
    /// Está no lugar da ilha, que se esconde enquanto isso.
    pub na_ilha: bool,
}
/// O que precisa de quem abriu.
pub enum Depois {
    Nada,
    Fechar,
}

/// O texto do QR code que o painel vai mostrar.
static DO_QR: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
pub fn mostrar_qr(texto: &str) {
    *DO_QR.lock().unwrap_or_else(|x| x.into_inner()) = texto.into();
    util::pedir(Comando::Qr);
}
/// Os que têm painel aqui; o resto é com o Ilha.exe.
pub fn tem(c: Comando) -> bool {
    use Comando::*;
    matches!(
        c,
        Mixer
            | Jogos
            | Tarefas
            | Notas
            | Calendario
            | TempoDeTela
            | Downloads
            | Capturas
            | Clima
            | Rapido
            | Responder
            | Alarmes
            | Qr
            | Ar
            | Converter
            | Socorro
            | Quem
            | Celular
            | Telas
            | Energia
            | Aparelhos
    )
}

fn cidade() -> String {
    crate::dock::ler_dados().map(|d| d.widget_cidade).unwrap_or_default()
}
/// O céu desta hora, com o relógio e o tempo.
fn ceu_de(clima: &Clima, sol: Option<(u32, u32)>) -> Linha {
    let t = unsafe { GetLocalTime() };
    Linha::Ceu {
        id: 1,
        minuto: t.wHour as u32 * 60 + t.wMinute as u32,
        sol: sol.unwrap_or(nucleo::ceu::SEM_CIDADE),
        data: nucleo::texto::data(t.wDayOfWeek, t.wDay, t.wMonth),
        clima: nucleo::widgets::resumo(clima),
    }
}
fn arquivo(nome: &str) -> PathBuf {
    util::pasta().join(nome)
}
fn ler(nome: &str) -> String {
    let t = std::fs::read_to_string(arquivo(nome)).unwrap_or_default();
    t.trim_start_matches('\u{feff}').to_string()
}
fn gravar(nome: &str, texto: &str) {
    let _ = std::fs::create_dir_all(util::pasta());
    if let Err(e) = std::fs::write(arquivo(nome), texto) {
        util::anotar(&format!("não gravei {nome}: {e}"));
    }
}
fn pasta_do_windows(qual: &GUID) -> PathBuf {
    unsafe {
        SHGetKnownFolderPath(qual, KF_FLAG_CREATE, None)
            .ok()
            .and_then(|p| {
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as _));
                s
            })
            .map(PathBuf::from)
            .unwrap_or_default()
    }
}
pub fn pasta_de_downloads() -> String {
    pasta_do_windows(&FOLDERID_Downloads).to_string_lossy().into_owned()
}
/// Os arquivos mais novos da pasta.
fn recentes(pasta: &PathBuf) -> Vec<(PathBuf, SystemTime)> {
    let mut l: Vec<_> = std::fs::read_dir(pasta)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|a| !a.file_name().to_string_lossy().eq_ignore_ascii_case("desktop.ini"))
        .filter_map(|a| {
            let m = a.metadata().ok()?;
            m.is_file().then_some((a.path(), m.modified().ok()?))
        })
        .collect();
    l.sort_by_key(|a| std::cmp::Reverse(a.1));
    l.truncate(7);
    l
}
fn ha_quanto(q: SystemTime) -> String {
    let min = q.elapsed().map_or(0, |d| d.as_secs() / 60);
    match min {
        0..60 => format!("há {} min", min.max(1)),
        60..1440 => format!("há {} h", min / 60),
        _ => format!("há {} dias", min / 1440).replace("há 1 dias", "ontem"),
    }
}

impl Dados {
    fn novos(c: Comando, cfg: &Config) -> Dados {
        match c {
            Comando::Jogos => {
                let json: serde_json::Value = serde_json::from_str(&ler("config.json")).unwrap_or_default();
                let rastro = json["RastroMouse"].as_str().unwrap_or("Nenhum");
                Dados::Jogos {
                    auto: cfg.modo_jogo_auto,
                    alto: leitor::alto_desempenho(),
                    leve: cfg.modo_leve,
                    animar: cfg.animar_janelas,
                    rastro: RASTROS.iter().position(|r| r.0 == rastro).unwrap_or(0),
                    medidor: LUGARES.iter().position(|l| l.0 == cfg.medidor_jogo).unwrap_or(0),
                    fps: crate::fps::liberado(),
                }
            }
            Comando::Tarefas => {
                let v: serde_json::Value = serde_json::from_str(&ler("tarefas.json")).unwrap_or_default();
                let uma = |t: &serde_json::Value| (t["Texto"].as_str().unwrap_or_default().to_string(), t["Feita"].as_bool() == Some(true));
                Dados::Tarefas {
                    lista: v.as_array().map(|l| l.iter().map(uma).collect()).unwrap_or_default(),
                    rolagem: 0,
                }
            }
            Comando::Notas => Dados::Notas,
            Comando::Calendario => {
                let t = unsafe { GetLocalTime() };
                let hoje = (t.wYear as i32, t.wMonth as u32, t.wDay as u32);
                Dados::Mes { visto: (hoje.0, hoje.1), hoje }
            }
            Comando::TempoDeTela => {
                let (hoje, antes) = uso::tudo();
                let nome = |c: &str| crate::programas::sem_extensao(c);
                Dados::Tempo {
                    hoje,
                    antes,
                    periodo: 0,
                    so_jogos: false,
                    jogos: Jogos::ler(&ler("jogos.json")).0.iter().map(|j| nome(&j.caminho)).collect(),
                    contando: cfg.tempo_de_uso || crate::dock::ler_dados().is_some_and(|d| d.dock_widgets.iter().any(|w| w.tipo == "tempo")),
                }
            }
            Comando::Downloads | Comando::Capturas => {
                let pasta = pasta_do_windows(if c == Comando::Downloads { &FOLDERID_Downloads } else { &FOLDERID_Screenshots });
                Dados::Pasta {
                    arquivos: recentes(&pasta),
                    pasta,
                }
            }
            Comando::Clima => {
                let (clima, sol) = leitor::ceu(&cidade());
                Dados::Clima(clima, sol)
            }
            Comando::Rapido => Dados::Rapido(Box::new(Rapido::novo(cfg))),
            Comando::Responder => Dados::Responder(crate::responder::pegar()),
            Comando::Qr => {
                let t = std::mem::take(&mut *DO_QR.lock().unwrap_or_else(|x| x.into_inner()));
                let q = nucleo::qr::Qr::de(&t);
                Dados::Qr(t, q)
            }
            Comando::Converter => Dados::Converter,
            Comando::Socorro => Dados::Socorro(socorro::acompanhar()),
            Comando::Quem => Dados::Quem,
            Comando::Telas => Dados::Telas(crate::telas::ler()),
            Comando::Aparelhos => Dados::Aparelhos,
            Comando::Energia => Dados::Energia(energia::marcado().map_or(0, |m| FINS.iter().position(|f| *f == m.0).unwrap_or(0))),
            Comando::Celular => {
                celular::comecar();
                Dados::Celular
            }
            Comando::Ar => Dados::Ar {
                visto: ar::ultimo().filter(|v| matches!(v, Visto::Pronto { .. })).unwrap_or(Visto::Procurando),
                envia: ar::acompanhar(),
                clique: None,
                mais: false,
                bipe: ar::com_bipe(),
            },
            Comando::Alarmes => Dados::Alarmes(crate::despertar::ler(), false),
            _ => Dados::Mixer(Mixer::novo().inspect_err(|e| util::anotar(&format!("mixer: {e}"))).ok()),
        }
    }
    fn linhas(&self, qual: Comando) -> Vec<Linha> {
        let titulo = |t: &str| Linha::Titulo(t.into(), None);
        let item = |id, texto: String, direita: String| Linha::Item {
            id,
            texto,
            direita,
            destaque: false,
        };
        let atalho = |id, texto: &str| Linha::Item {
            id,
            texto: texto.into(),
            direita: String::new(),
            destaque: true,
        };
        let chave = |id, titulo: &str, detalhe: &str, ligada| Linha::Chave {
            id,
            titulo: titulo.into(),
            detalhe: detalhe.into(),
            ligada,
        };
        match self {
            Dados::Mixer(m) => {
                let mut l = vec![Linha::Titulo("Mixer de volume".into(), Some((1, '\u{E713}')))];
                let Some(m) = m else {
                    l.push(Linha::Nota("Nenhum dispositivo de som encontrado.".into(), 1));
                    return l;
                };
                let volume = |id, caminho: &str, glifo, nome: &str, (nivel, mudo): (f32, bool)| Linha::Volume {
                    id,
                    caminho: caminho.into(),
                    glifo,
                    nome: nome.into(),
                    nivel,
                    mudo,
                    seta: None,
                };
                l.push(volume(10, "", '\u{E767}', "Geral", m.geral()));
                l.push(Linha::Risco);
                if m.apps.is_empty() {
                    l.push(Linha::Nota("Nenhum app tocando som agora.".into(), 1));
                }
                for (i, a) in m.apps.iter().enumerate().take(10) {
                    let glifo = if a.caminho.is_empty() { '\u{E7F5}' } else { '\u{E737}' };
                    l.push(volume(LISTA + i as u32 * 2, &a.caminho, glifo, &a.nome, a.volume()));
                }
                l
            }
            Dados::Jogos {
                auto,
                alto,
                leve,
                animar,
                rastro,
                medidor,
                fps,
            } => {
                let mut l = vec![
                    titulo("Jogos e desempenho"),
                    chave(1, "Modo jogo automático", "Alto desempenho sozinho nos jogos", *auto),
                    chave(2, "Alto desempenho agora", "Plano de energia no máximo", *alto),
                    chave(3, "Modo leve", "Sem rastro nem animações contínuas", *leve),
                    chave(6, "Animação das janelas", "Cada estilo abre e minimiza de um jeito", *animar),
                    Linha::Nota("FPS, uso e temperatura por cima do jogo".into(), 1),
                    Linha::Escolha {
                        id: 20,
                        opcoes: LUGARES.iter().map(|l| l.1.into()).collect(),
                        marcada: *medidor,
                    },
                ];
                if *medidor > 0 && !*fps && crate::fps::falta_entrar() {
                    l.push(Linha::Nota("FPS permitido. Falta sair da conta do Windows e entrar de novo.".into(), 2));
                } else if *medidor > 0 && !*fps {
                    l.push(Linha::Nota(
                        "Para contar o FPS, o Windows pede uma permissão, uma vez só. Depois, saia da conta e entre de novo.".into(),
                        2,
                    ));
                    l.push(atalho(7, "Permitir o FPS"));
                }
                l.extend([
                    item(8, "Perfil de cada jogo".into(), "\u{203A}".into()),
                    Linha::Nota("Rastro do mouse".into(), 1),
                    Linha::Escolha {
                        id: 10,
                        opcoes: RASTROS.iter().map(|r| r.1.into()).collect(),
                        marcada: *rastro,
                    },
                    Linha::Botoes(vec![(4, '\u{E9D9}', "Tarefas".into()), (5, '\u{E713}', "Mais opções".into())]),
                ]);
                l
            }
            Dados::Perfis { jogos, aberto: None, rolagem } => {
                let mut l = vec![Linha::Titulo("Perfil de cada jogo".into(), Some((1, '\u{E72B}')))];
                if jogos.0.is_empty() {
                    l.push(Linha::Nota(
                        "Abra um jogo em tela cheia uma vez. Depois ele aparece aqui para você escolher o que ligar nele.".into(),
                        2,
                    ));
                }
                for (i, j) in jogos.0.iter().enumerate().skip(*rolagem).take(TAREFAS_NA_TELA) {
                    l.push(item(LISTA + i as u32, j.nome.clone(), if j.proprio { "próprio" } else { "geral" }.into()));
                }
                if jogos.0.len() > TAREFAS_NA_TELA {
                    l.push(Linha::Nota(format!("{} jogos. Role para ver o resto.", jogos.0.len()), 1));
                }
                l
            }
            Dados::Perfis { jogos, aberto: Some(i), .. } => {
                let p = &jogos.0[*i];
                let mut l = vec![
                    Linha::Titulo(p.nome.clone(), Some((1, '\u{E72B}'))),
                    chave(2, "Perfil próprio", "Desligado, valem as escolhas gerais", p.proprio),
                ];
                if p.proprio {
                    l.extend([
                        chave(3, "Alto desempenho", "Liga ao abrir o jogo e volta ao sair", p.alto),
                        chave(4, "Prioridade para o jogo", "Passa na frente dos outros programas", p.prioridade),
                        Linha::Nota("FPS, uso e temperatura por cima do jogo".into(), 1),
                        Linha::Escolha {
                            id: 20,
                            opcoes: LUGARES.iter().map(|l| l.1.into()).collect(),
                            marcada: LUGARES.iter().position(|l| l.0 == p.medidor).unwrap_or(0),
                        },
                    ]);
                }
                l.push(atalho(5, "Tirar da lista"));
                l
            }
            Dados::Tarefas { lista, rolagem } => {
                let mut l = vec![titulo("Tarefas")];
                if lista.is_empty() {
                    l.push(Linha::Nota("Nenhuma tarefa. Escreva abaixo e aperte Enter.".into(), 1));
                }
                for (i, (texto, feita)) in lista.iter().enumerate().skip(*rolagem).take(TAREFAS_NA_TELA) {
                    l.push(Linha::Tarefa {
                        id: LISTA + i as u32,
                        texto: texto.clone(),
                        feita: *feita,
                    });
                }
                if lista.len() > TAREFAS_NA_TELA {
                    l.push(Linha::Nota(format!("{} tarefas. Role para ver o resto.", lista.len()), 1));
                }
                l.push(Linha::Campo(34.0));
                if lista.iter().any(|t| t.1) {
                    l.push(atalho(1, "Apagar as concluídas"));
                }
                l
            }
            Dados::Notas => vec![titulo("Notas"), Linha::Campo(240.0)],
            Dados::Mes { visto, hoje } => vec![Linha::Mes {
                id: 1,
                ano: visto.0,
                mes: visto.1,
                hoje: (*visto == (hoje.0, hoje.1)).then_some(hoje.2),
            }],
            Dados::Tempo {
                hoje,
                antes,
                periodo,
                so_jogos,
                jogos,
                contando,
            } => {
                let vale = |n: &str| !so_jogos || jogos.iter().any(|j| j.eq_ignore_ascii_case(n));
                let apps = antes.somar(hoje, PERIODOS[*periodo].1, vale);
                let total: u32 = apps.iter().map(|a| a.1).sum();
                if !*contando && total == 0 && !so_jogos && *periodo == 0 {
                    return vec![
                        titulo("Tempo de uso"),
                        Linha::Nota("Conta quantas horas você passa em cada programa e jogo. Fica só neste PC.".into(), 2),
                        chave(1, "Contar o tempo", "Dá para desligar e apagar quando quiser", false),
                    ];
                }
                let mut l = vec![
                    titulo(&format!("Tempo de uso: {}", duracao(total))),
                    Linha::Escolha {
                        id: 10,
                        opcoes: PERIODOS.iter().map(|p| p.0.into()).collect(),
                        marcada: *periodo,
                    },
                ];
                let maior = apps.first().map_or(1, |a| a.1.max(1));
                for (nome, s) in apps.iter().take(7) {
                    l.push(Linha::Uso {
                        nome: nome.clone(),
                        tempo: duracao(*s),
                        parte: *s as f32 / maior as f32,
                    });
                }
                if apps.is_empty() {
                    l.push(Linha::Nota(if *so_jogos { "Nenhum jogo neste período." } else { "Ainda sem dados." }.into(), 1));
                }
                l.push(Linha::Ligas(vec![
                    (2, '\u{E7FC}', "Só jogos".into(), *so_jogos),
                    (1, '\u{E823}', "Contar o tempo".into(), *contando),
                    (3, '\u{E74D}', "Apagar tudo".into(), false),
                ]));
                l
            }
            Dados::Pasta { arquivos, .. } => {
                let mut l = vec![titulo(if qual == Comando::Downloads { "Downloads" } else { "Capturas de tela" })];
                if arquivos.is_empty() {
                    l.push(Linha::Nota("A pasta está vazia.".into(), 1));
                }
                for (i, (a, quando)) in arquivos.iter().enumerate() {
                    let nome = a.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    l.push(item(LISTA + i as u32, nome, ha_quanto(*quando)));
                }
                l.push(atalho(1, "Abrir a pasta"));
                l
            }
            Dados::Rapido(r) => r.linhas(),
            Dados::Responder(m) => {
                let mut l = vec![titulo(&m.titulo)];
                if !m.texto.is_empty() {
                    l.push(Linha::Nota(m.texto.clone(), (m.texto.chars().count() / 48 + 1).min(4) as u8));
                }
                l.push(Linha::Campo(34.0));
                l.push(Linha::Botoes(vec![(1, '\u{E724}', "Enviar".into())]));
                l
            }
            Dados::Qr(t, Some(q)) => vec![
                titulo("Aponte a câmera do celular"),
                Linha::Qr(q.clone()),
                Linha::Nota(t.chars().take(80).collect(), 2),
            ],
            Dados::Qr(..) => vec![titulo("QR code"), Linha::Nota("O texto é grande demais para um QR code.".into(), 1)],
            Dados::Converter => do_conversor(),
            Dados::Socorro(_) => do_socorro(),
            Dados::Quem => do_quem(),
            Dados::Telas(e) => do_telas(e),
            Dados::Energia(fim) => do_energia(*fim),
            Dados::Aparelhos => dos_aparelhos(),
            Dados::Celular => do_celular(),
            Dados::Ar { visto, mais, bipe, .. } => do_ar(visto, *mais, *bipe),
            Dados::Alarmes(lista, nao_entendi) => {
                let agora = crate::despertar::agora();
                let mut l = vec![titulo("Alarmes"), Linha::Campo(34.0)];
                l.push(match nao_entendi {
                    true => Linha::Nota("Faltou a hora. Exemplo: 15:00 dentista".into(), 1),
                    false => Linha::Nota("Exemplos: 15:00 dentista, amanhã 8h academia, sexta 19h30 cinema".into(), 2),
                });
                for (i, a) in lista.iter().enumerate().take(8) {
                    let nome = if a.texto.is_empty() { "Alarme" } else { &a.texto };
                    let quando = alarme::por_extenso(a.quando, agora);
                    l.push(item(LISTA + i as u32, format!("{quando}  {nome}"), "tirar".into()));
                }
                l
            }
            Dados::Clima(clima, sol) => vec![
                ceu_de(clima, *sol),
                titulo("Cidade"),
                Linha::Campo(34.0),
                Linha::Nota("Escreva a cidade e aperte Enter. Exemplo: Campinas".into(), 1),
            ],
        }
    }
}

impl Aberto {
    /// `topo`: distância do topo da tela até a ilha. `ilha`: o tamanho e o raio dela, se está no monitor do mouse.
    #[allow(clippy::too_many_arguments)]
    pub fn novo(
        qual: Comando,
        gfx: &Rc<Gfx>,
        cfg: &Config,
        cores: &Cores,
        transparente: bool,
        topo: f32,
        ilha: Option<(f32, f32, f32)>,
        musica: Option<Tocando>,
    ) -> Result<Aberto> {
        let mut dados = Dados::novos(qual, cfg);
        if let Dados::Rapido(r) = &mut dados {
            r.musica = musica.clone();
        }
        let largura = match qual {
            Comando::Rapido => 380.0, // a mesma da ilha aberta, que cresce até virar ele
            Comando::Mixer => 360.0,
            Comando::Calendario => 262.0,
            Comando::Downloads | Comando::Capturas | Comando::Notas | Comando::Responder | Comando::Alarmes | Comando::Ar | Comando::Converter => 340.0,
            Comando::Socorro | Comando::Quem => 380.0,
            Comando::Clima | Comando::Telas | Comando::Energia | Comando::Aparelhos => 380.0,
            _ => 308.0,
        };
        let mouse = janelas::mouse();
        let (tela, area) = janelas::tela_em(mouse);
        let k = tela.escala;
        let linhas = dados.linhas(qual);
        // Estes vêm de um arquivo solto na ilha ou das teclas: o mouse pode estar em qualquer lugar
        let sempre = matches!(qual, Comando::Socorro | Comando::Quem | Comando::Celular);
        let na_ilha = sempre
            || matches!(
                qual,
                Comando::Mixer
                    | Comando::Rapido
                    | Comando::Responder
                    | Comando::Alarmes
                    | Comando::Qr
                    | Comando::Ar
                    | Comando::Converter
                    | Comando::Telas
                    | Comando::Energia
                    | Comando::Aparelhos
            ) && mouse.1 < (area.1 + area.3) / 2;
        let painel = Painel::novo(gfx, cores, transparente, k, largura, linhas, |tamanho| {
            let em_cima = sempre || mouse.1 < (area.1 + area.3) / 2;
            let (mut x, mut y) = posicao(mouse, tamanho, area, (8.0 * k) as i32);
            if na_ilha {
                // No lugar da ilha, no meio
                x = (tela.area.0 + tela.area.2 - tamanho.0) / 2;
                y = tela.area.1 + (topo * k) as i32;
            }
            ((x, y), !em_cima)
        })?;
        let mut a = Aberto {
            qual,
            painel,
            dados,
            icones: HashMap::new(),
            na_ilha: na_ilha && ilha.is_some(),
        };
        a.painel.parado = cfg.modo_leve;
        a.painel.com_disco = cfg.disco_girando;
        a.por_capa(&musica);
        a.pedir_icones();
        a.painel.pintar(&a.icones)?;
        let de = ilha.filter(|_| a.na_ilha);
        a.painel.mostrar(de)?;
        match qual {
            Comando::Alarmes => a.painel.abrir_campo(false, "", w!("15:00 dentista"))?,
            Comando::Tarefas => a.painel.abrir_campo(false, "", w!("Nova tarefa"))?,
            Comando::Responder => a.painel.abrir_campo(false, "", w!("Escreva a resposta e aperte Enter"))?,
            Comando::Notas => a.painel.abrir_campo(true, &ler("notas.txt").replace("\r\n", "\n").replace('\n', "\r\n"), w!(""))?,
            Comando::Clima => {
                let cidade = cidade();
                a.painel.abrir_campo(false, &cidade, w!("Cidade"))?;
            }
            _ => {}
        }
        Ok(a)
    }
    fn por_capa(&mut self, m: &Option<Tocando>) {
        for (nome, imagem) in [
            (CAPA, m.as_ref().and_then(|m| m.capa.clone())),
            (AMBIENTE, m.as_ref().and_then(|m| m.ambiente.clone())),
        ] {
            self.icones.insert(nome.into(), imagem);
        }
    }
    /// A música andou, trocou ou parou.
    pub fn musica(&mut self, m: Option<Tocando>) -> Result<()> {
        let Dados::Rapido(r) = &mut self.dados else { return Ok(()) };
        r.musica = m.clone();
        self.por_capa(&m);
        self.refazer()
    }
    fn pedir_icones(&mut self) {
        let programas: Vec<String> = match self.dados {
            Dados::Socorro(_) => socorro::como_esta().into_iter().map(|p| p.0.caminho).collect(),
            Dados::Quem => quem::como_esta().quem.into_iter().map(|q| q.caminho).collect(),
            _ => vec![],
        };
        for c in programas.into_iter().filter(|c| !c.is_empty()) {
            if !self.icones.contains_key(&c) {
                self.icones.insert(c.clone(), None);
                icones::pedir(c, 64);
            }
        }
        if let Dados::Mixer(Some(m)) = &self.dados {
            for a in m.apps.iter().filter(|a| !a.caminho.is_empty()) {
                if self.icones.insert(a.caminho.clone(), None).is_none() {
                    icones::pedir(a.caminho.clone(), 64);
                }
            }
        }
    }
    pub fn icone(&mut self, caminho: &str, imagem: &Option<Rc<Bitmap>>) -> Result<()> {
        match self.icones.get_mut(caminho) {
            Some(i) => {
                *i = imagem.clone();
                self.painel.pintar(&self.icones)
            }
            None => Ok(()),
        }
    }
    /// Os dados mudaram.
    pub fn canto(&mut self, c: Option<crate::vivo::Canto>) {
        self.painel.cantada = c;
    }
    pub fn refazer(&mut self) -> Result<()> {
        let linhas = self.dados.linhas(self.qual);
        self.painel.trocar(linhas, &self.icones)
    }
    /// Mostra o volume?
    pub fn com_som(&self) -> bool {
        matches!(self.qual, Comando::Mixer | Comando::Rapido)
    }
    /// Uma das threads do painel da ilha respondeu.
    pub fn novidade(&mut self, n: Novidade) -> Result<()> {
        if let (Dados::Converter, Novidade::Conversao) = (&self.dados, &n) {
            return self.refazer();
        }
        if let Novidade::Mudou(qual) = n {
            if qual != self.qual {
                return Ok(());
            }
            if let Dados::Telas(e) = &mut self.dados {
                *e = crate::telas::ler();
            }
            self.pedir_icones();
            return self.refazer();
        }
        if let (Dados::Clima(clima, sol), Novidade::Ceu(c, s)) = (&mut self.dados, &n) {
            (*clima, *sol) = (c.clone(), *s);
            return self.refazer();
        }
        if let (Dados::Ar { visto: v, clique, .. }, Novidade::Ar(novo)) = (&mut self.dados, &n) {
            // Quem ainda está clicando não vê o número voltar para trás
            let clicando = matches!(novo, Visto::Pronto { .. }) && clique.is_some_and(|q| q.elapsed() < Duration::from_millis(900));
            if v == novo || clicando {
                return Ok(());
            }
            *v = novo.clone();
            return self.refazer();
        }
        let Dados::Rapido(r) = &mut self.dados else { return Ok(()) };
        match n {
            Novidade::Ar(_) | Novidade::Conversao | Novidade::Mudou(_) => return Ok(()),
            Novidade::Brilho(b) => r.brilhos = b,
            Novidade::Discos(d) if d == r.discos => return Ok(()),
            Novidade::Discos(d) => r.discos = d,
            Novidade::Radios(w, b) => (r.wifi, r.bluetooth) = (w, b),
            Novidade::Ceu(c, s) => (r.clima, r.sol) = (c, s),
        }
        self.refazer()
    }

    pub fn tratar(&mut self, e: NoPainel) -> Result<Depois> {
        match e {
            NoPainel::Conferir => {
                let virou = match &mut self.dados {
                    Dados::Rapido(r) => r.hora(),
                    _ => false,
                };
                if virou {
                    self.refazer()?;
                }
                return Ok(if self.painel.clicou_fora() { Depois::Fechar } else { Depois::Nada });
            }
            NoPainel::Passo => {
                self.painel.passo(&self.icones)?;
                return Ok(Depois::Nada);
            }
            NoPainel::Esc => return Ok(Depois::Fechar),
            NoPainel::Enter => return self.enter(),
            NoPainel::Roda(q) => {
                let com_som = self.com_som();
                let lista = match &mut self.dados {
                    Dados::Tarefas { lista, rolagem } => Some((lista.len(), rolagem)),
                    Dados::Perfis { jogos, aberto: None, rolagem } => Some((jogos.0.len(), rolagem)),
                    _ => None,
                };
                if lista.is_none() && com_som {
                    crate::som::mudar(q as f32 / 120.0 * 0.04); // a resposta refaz o painel
                    return Ok(Depois::Nada);
                }
                if let Some((quantos, rolagem)) = lista {
                    let ultimo = quantos.saturating_sub(TAREFAS_NA_TELA);
                    *rolagem = if q > 0 { rolagem.saturating_sub(1) } else { (*rolagem + 1).min(ultimo) };
                    self.refazer()?;
                }
                return Ok(Depois::Nada);
            }
            _ => {}
        }
        let (feito, pintar) = self.painel.tratar(&e);
        match feito {
            Some(Feito::Clicou(id)) => {
                if let Depois::Fechar = self.clicar(id) {
                    return Ok(Depois::Fechar);
                }
                self.refazer()?;
            }
            Some(Feito::Deslizou(id, nivel)) => {
                if let Dados::Mixer(Some(m)) = &self.dados {
                    match id {
                        10 => m.mudar_geral(nivel),
                        _ => {
                            if let Some(a) = m.apps.get((id.saturating_sub(LISTA) / 2) as usize) {
                                a.mudar(nivel);
                            }
                        }
                    }
                }
                if let Dados::Rapido(r) = &mut self.dados {
                    match (id, &r.som) {
                        (10, Some(m)) => m.mudar_geral(nivel),
                        (MICROFONE, _) => microfone::mudar(nivel),
                        (TODOS_OS_BRILHOS, _) => {
                            for (i, b) in r.brilhos.iter_mut().enumerate() {
                                b.1 = nivel;
                                let _ = r.mudar_brilho.send((i, nivel));
                            }
                        }
                        (BRILHO.., _) => {
                            let i = ((id - BRILHO) / 2) as usize;
                            if let Some(b) = r.brilhos.get_mut(i) {
                                b.1 = nivel;
                                let _ = r.mudar_brilho.send((i, nivel));
                            }
                        }
                        _ => {}
                    }
                }
                self.refazer()?;
            }
            Some(Feito::Arrastando(parte)) => {
                if let Dados::Rapido(r) = &mut self.dados {
                    r.arrastando = Some(parte);
                }
                self.refazer()?;
            }
            Some(Feito::Pular(parte)) => {
                if let Dados::Rapido(r) = &mut self.dados {
                    r.arrastando = None;
                    if let Some(t) = r.musica.as_mut().and_then(|m| m.tempo.as_mut()) {
                        t.0 = (t.1 as f32 * parte) as u64;
                    }
                }
                crate::evento::enviar(Evento::IrPara(parte));
                self.refazer()?;
            }
            None if pintar => self.painel.pintar(&self.icones)?,
            None => {}
        }
        Ok(Depois::Nada)
    }
    fn clicar(&mut self, id: u32) -> Depois {
        if let Dados::Responder(_) = &self.dados {
            return self.enter().unwrap_or(Depois::Fechar);
        }
        let na_lista = id.checked_sub(LISTA).map(|i| i as usize);
        let mut voltar = false;
        match &mut self.dados {
            Dados::Mixer(m) => match (id, m) {
                (1, _) => {
                    util::executar("ms-settings:apps-volume", "", false);
                    return Depois::Fechar;
                }
                (11, Some(m)) => m.silenciar_geral(),
                (_, Some(m)) => {
                    if let Some(a) = na_lista.and_then(|i| m.apps.get(i / 2)) {
                        a.silenciar();
                    }
                }
                _ => {}
            },
            Dados::Jogos {
                auto,
                alto,
                leve,
                animar,
                rastro,
                medidor,
                ..
            } => match id {
                1 => {
                    *auto = !*auto;
                    let v = *auto;
                    util::mudar_json(|j| j["ModoJogoAuto"] = v.into());
                }
                6 => {
                    *animar = !*animar;
                    let v = *animar;
                    util::mudar_json(|j| j["AnimarJanelas"] = v.into());
                }
                7 => {
                    crate::fps::liberar();
                    return Depois::Fechar;
                }
                8 => {
                    let jogos = Jogos::ler(&ler("jogos.json"));
                    self.dados = Dados::Perfis { jogos, aberto: None, rolagem: 0 };
                }
                20..=23 => {
                    *medidor = (id - 20) as usize;
                    let v = LUGARES[*medidor].0;
                    util::mudar_json(|j| j["MedidorJogo"] = v.into());
                }
                2 => *alto = leitor::definir_plano(!*alto),
                3 => {
                    *leve = !*leve;
                    let v = *leve;
                    util::mudar_json(|j| j["ModoLeve"] = v.into());
                }
                4 | 5 => {
                    if id == 4 {
                        util::executar("taskmgr.exe", "", false);
                    } else {
                        util::abrir_central("jogos");
                    }
                    return Depois::Fechar;
                }
                _ => {
                    *rastro = (id.saturating_sub(10) as usize).min(RASTROS.len() - 1);
                    let v = RASTROS[*rastro].0;
                    util::mudar_json(|j| j["RastroMouse"] = v.into());
                }
            },
            Dados::Perfis {
                jogos, aberto: aberto @ None, ..
            } => match na_lista {
                Some(i) if i < jogos.0.len() => *aberto = Some(i),
                _ => voltar = true,
            },
            Dados::Perfis { jogos, aberto, .. } => {
                let i = aberto.unwrap_or(0);
                match id {
                    1 => {
                        *aberto = None;
                        return Depois::Nada;
                    }
                    2 => jogos.alternar(i, &crate::ler_config().unwrap_or_default()),
                    3 => jogos.0[i].alto = !jogos.0[i].alto,
                    4 => jogos.0[i].prioridade = !jogos.0[i].prioridade,
                    20..=23 => jogos.0[i].medidor = LUGARES[(id - 20) as usize].0.into(),
                    _ => {
                        jogos.0.remove(i);
                        *aberto = None;
                    }
                }
                gravar("jogos.json", &jogos.gravar());
                crate::evento::enviar(crate::evento::Evento::Perfis);
            }
            Dados::Tarefas { lista, rolagem } => {
                match na_lista {
                    Some(i) => {
                        if let Some(t) = lista.get_mut(i) {
                            t.1 = !t.1;
                        }
                    }
                    None => {
                        lista.retain(|t| !t.1);
                        *rolagem = 0;
                    }
                }
                gravar_tarefas(lista);
            }
            Dados::Mes { visto, .. } => *visto = somar_mes(*visto, if id == 1 { -1 } else { 1 }),
            Dados::Pasta { pasta, arquivos } => {
                let alvo = na_lista.and_then(|i| arquivos.get(i)).map_or(&*pasta, |a| &a.0);
                util::executar(&alvo.to_string_lossy(), "", false);
                return Depois::Fechar;
            }
            Dados::Rapido(r) => match id {
                // Já mostra; a resposta de verdade chega em seguida
                2 | 3 => {
                    let qual = if id == 3 { &mut r.bluetooth } else { &mut r.wifi };
                    let ligar = !qual.unwrap_or(false);
                    *qual = Some(ligar);
                    let _ = r.mudar_radio.send((id == 3, ligar));
                }
                11 => {
                    if let Some(m) = &r.som {
                        m.silenciar_geral();
                    }
                }
                12 => r.escolher_saida = !r.escolher_saida,
                14 => r.cada_brilho = !r.cada_brilho,
                15 => r.organizando = if r.organizando.is_none() { Some(0) } else { None },
                16 => {
                    util::pedir(Comando::CentralIlha);
                    return Depois::Fechar;
                }
                21 => drop(microfone::alternar()),
                30 | 31 => r.organizando = Some((id - 30) as usize),
                66 => r.acertar_letra = !r.acertar_letra,
                MODO..36 => {
                    r.modo = (id - MODO) as usize;
                    modos::trocar(r.modo);
                }
                ORGANIZAR.. => r.arrumar(id - ORGANIZAR),
                DISCO.. => {
                    let i = id - DISCO;
                    if let Some(d) = r.discos.get(i as usize / 2) {
                        match i % 2 {
                            0 => util::executar(&d.letra, "", false),
                            _ => discos::ejetar(d.clone()),
                        }
                    }
                    return Depois::Fechar;
                }
                MUSICA => midia::pedir(midia::Pedido::Anterior),
                61 => midia::pedir(midia::Pedido::TocarPausar),
                62 => midia::pedir(midia::Pedido::Proxima),
                64 => crate::evento::enviar(Evento::AjustarLetra(nucleo::letra::PASSO)),
                65 => crate::evento::enviar(Evento::AjustarLetra(-nucleo::letra::PASSO)),
                1 | 4 => {
                    match id {
                        1 => util::pedir(Comando::Clima),
                        _ => crate::evento::enviar(Evento::ModoEscuro),
                    }
                    return Depois::Fechar;
                }
                ATALHO..LISTA => {
                    match ATALHOS.get((id - ATALHO) as usize).map_or("", |a| a.chave) {
                        // Com o foco ligado, termina
                        "foco" => crate::evento::enviar(Evento::Foco(nucleo::foco::DURACOES[1].0 as u64)),
                        "alarmes" => util::pedir(Comando::Alarmes),
                        "texto" => crate::evento::enviar(Evento::Recortar(Oque::Texto)),
                        "cor" => crate::evento::enviar(Evento::Recortar(Oque::Cor)),
                        "ar" => util::pedir(Comando::Ar),
                        "telas" => util::pedir(Comando::Telas),
                        "anotar" => crate::evento::enviar(Evento::Atalho(janelas::TECLA_ANOTAR)),
                        "galeria" => crate::galeria::abrir(),
                        "energia" => util::pedir(Comando::Energia),
                        "mixer" => util::pedir(Comando::Mixer),
                        "tempo" => util::pedir(Comando::TempoDeTela),
                        "jogos" => util::pedir(Comando::Jogos),
                        "copiados" => crate::evento::enviar(Evento::Atalho(janelas::TECLA_GAVETA)),
                        "redes" => util::executar("ms-availablenetworks:", "", false),
                        "aparelhos" => util::executar("ms-settings:bluetooth", "", false),
                        _ => {}
                    }
                    return Depois::Fechar;
                }
                _ => {
                    if let Some(s) = na_lista.and_then(|i| r.saidas.get(i)) {
                        rapido::usar_saida(&s.id);
                        r.saidas = rapido::saidas();
                        r.som = Mixer::novo().ok(); // o volume agora é o da outra
                    }
                }
            },
            Dados::Converter => {
                let (arquivos, situacao) = converter::como_esta();
                match (situacao, na_lista) {
                    (Situacao::Escolher, Some(i)) => {
                        if let Some(a) = nucleo::converter::alvos(&arquivos).get(i) {
                            converter::comecar(a.id);
                        }
                    }
                    (Situacao::Andando { .. }, _) => converter::cancelar(),
                    (Situacao::Pronto(sairam, _), Some(i)) => {
                        if let Some(s) = sairam.get(i) {
                            util::executar(s, "", false);
                        }
                        return Depois::Fechar;
                    }
                    (Situacao::Pronto(sairam, _), None) if id == 2 => {
                        if let Some(s) = sairam.last() {
                            util::executar("explorer.exe", &format!("/select,\"{s}\""), false);
                        }
                        return Depois::Fechar;
                    }
                    (Situacao::Pronto(..), _) => converter::de_novo(),
                    _ => {}
                }
            }
            Dados::Socorro(_) => match (id, na_lista) {
                (_, Some(i)) => socorro::fechar(i),
                (1, _) => {
                    socorro::reiniciar_o_explorador();
                    return Depois::Fechar;
                }
                _ => {
                    util::executar("taskmgr.exe", "", false);
                    return Depois::Fechar;
                }
            },
            Dados::Telas(e) => match (id, na_lista) {
                (_, Some(i)) => {
                    if let Some((m, t)) = e.monitores.get(i / 10).and_then(|m| Some((m, *m.taxas.get(i % 10)?))) {
                        crate::telas::experimentar(m, t);
                    }
                }
                (1, _) => {
                    util::executar("ms-settings:display", "", false);
                    return Depois::Fechar;
                }
                (2 | 3, _) => crate::telas::responder(id == 2),
                _ => {
                    crate::telas::por_jeito((id.saturating_sub(10)) as usize);
                    return Depois::Fechar;
                }
            },
            Dados::Energia(fim) => {
                let i = (id % 10) as usize;
                let ordem = match id {
                    1 => Ordem::Desistir,
                    2 if energia::acordado().is_some() => Ordem::PodeDormir,
                    2 => Ordem::Acordado(None),
                    10..=12 => {
                        *fim = i;
                        return Depois::Nada;
                    }
                    20..=23 => Ordem::Acabar(FINS[(*fim).min(2)], Quando::Em(DEPOIS[i].0)),
                    _ => Ordem::Acordado(Some(ACORDADO[i.min(3)].0).filter(|m| *m > 0)),
                };
                crate::evento::enviar(Evento::Pc(ordem));
                return Depois::Fechar; // a ilha diz o que ficou marcado
            }
            Dados::Quem => match na_lista {
                Some(i) => quem::fechar(i),
                None => quem::procurar(),
            },
            Dados::Aparelhos => match (id, na_lista) {
                (_, Some(i)) => pareado::cancelar(i),
                (1, _) => pareado::parear(),
                (2, _) => pareado::desligar(),
                _ => pareado::esconder_codigo(),
            },
            Dados::Celular => match id {
                1 => celular::comecar(),
                3 => {
                    celular::parar();
                    util::pedir(Comando::Aparelhos);
                    return Depois::Nada;
                }
                _ => {
                    celular::parar();
                    return Depois::Fechar;
                }
            },
            Dados::Ar {
                visto,
                envia,
                clique,
                mais,
                bipe,
            } => {
                let i = (id % 10) as usize;
                let recado = match (&mut *visto, id) {
                    (Visto::Pronto { .. }, 5) => {
                        *mais = !*mais;
                        return Depois::Nada;
                    }
                    (Visto::Pronto { .. }, 79) => {
                        *bipe = !*bipe;
                        ar::por_bipe(*bipe);
                        return Depois::Nada;
                    }
                    (Visto::Pronto { .. }, 80..=84) => {
                        ar::desligar_em(Some(SOZINHO[i].0).filter(|m| *m > 0));
                        return Depois::Nada;
                    }
                    (Visto::Pronto { qual, .. }, 60..=69) => {
                        *qual = i;
                        Recado::Trocar(i)
                    }
                    (Visto::Pronto { e, .. }, 2..) => {
                        let p = match id {
                            2 => Pedido::Ligar(!e.ligado),
                            3 | 4 => Pedido::Graus(e.graus + if id == 4 { 1 } else { -1 }),
                            10..=14 => Pedido::Modo(MODOS[i].0),
                            20..=25 => Pedido::Vento(VENTOS[i].0),
                            30 => Pedido::Turbo(!e.turbo),
                            31 => Pedido::Silencioso(!e.silencioso),
                            32 => Pedido::Visor(!e.visor),
                            40..=44 => Pedido::Vertical(VERTICAL[i].0),
                            50..=54 => Pedido::Lateral(LATERAL[i].0),
                            70..=75 => Pedido::Extra(i, e.extras[i] != Some(true)),
                            _ => return Depois::Nada,
                        };
                        if p == Pedido::Ligar(false) && ar::falta().is_some() {
                            ar::desligar_em(None); // já desligou
                        }
                        *clique = Some(Instant::now());
                        p.aplicar(e); // já mostra; a resposta de verdade chega em seguida
                        Recado::Mudar(p)
                    }
                    _ => {
                        *visto = Visto::Procurando;
                        Recado::Procurar
                    }
                };
                let _ = envia.send(recado);
            }
            Dados::Alarmes(lista, _) => {
                if let Some(i) = na_lista.filter(|i| *i < lista.len()) {
                    lista.remove(i);
                    crate::despertar::gravar(lista);
                }
            }
            Dados::Tempo {
                hoje,
                antes,
                periodo,
                so_jogos,
                contando,
                ..
            } => match id {
                1 => {
                    *contando = !*contando;
                    let v = *contando;
                    util::mudar_json(|j| j["TempoDeUso"] = v.into());
                }
                2 => *so_jogos = !*so_jogos,
                3 => {
                    uso::apagar();
                    (*hoje, *antes) = uso::tudo();
                }
                _ => *periodo = (id.saturating_sub(10) as usize).min(PERIODOS.len() - 1),
            },
            Dados::Notas | Dados::Clima(..) | Dados::Responder(_) | Dados::Qr(..) => {}
        }
        if voltar {
            self.dados = Dados::novos(Comando::Jogos, &crate::ler_config().unwrap_or_default());
        }
        Depois::Nada
    }
    fn enter(&mut self) -> Result<Depois> {
        let Some(c) = &self.painel.campo else { return Ok(Depois::Nada) };
        let texto = c.ler().trim().to_string();
        match &mut self.dados {
            Dados::Tarefas { lista, rolagem } if !texto.is_empty() => {
                lista.push((texto, false));
                *rolagem = lista.len().saturating_sub(TAREFAS_NA_TELA); // mostra a que acabou de entrar
                gravar_tarefas(lista);
                c.limpar();
                self.refazer()?;
                Ok(Depois::Nada)
            }
            Dados::Alarmes(lista, nao_entendi) if !texto.is_empty() => {
                match alarme::entender(&texto, crate::despertar::agora()) {
                    Some(a) => {
                        *lista = crate::despertar::marcar(a);
                        *nao_entendi = false;
                        c.limpar();
                    }
                    None => *nao_entendi = true,
                }
                self.refazer()?;
                Ok(Depois::Nada)
            }
            Dados::Responder(m) if !texto.is_empty() => {
                crate::responder::enviar_resposta(std::mem::take(m), texto);
                Ok(Depois::Fechar)
            }
            Dados::Clima(..) => {
                util::mudar_config(|d| d.widget_cidade = texto); // o dock percebe e busca
                Ok(Depois::Fechar)
            }
            _ => Ok(Depois::Nada),
        }
    }
}
impl Aberto {
    fn guardar(&self) {
        if let (Dados::Notas, Some(c)) = (&self.dados, &self.painel.campo) {
            gravar("notas.txt", &c.ler());
        }
    }
    /// Começa a sumir. Quem chamou guarda por um instante e depois solta.
    pub fn despedir(&mut self) -> Result<()> {
        self.guardar();
        self.painel.despedir()
    }
}
impl Drop for Aberto {
    fn drop(&mut self) {
        self.guardar();
    }
}
fn gravar_tarefas(lista: &[(String, bool)]) {
    let v: Vec<_> = lista.iter().map(|(t, f)| serde_json::json!({"Texto": t, "Feita": f})).collect();
    gravar("tarefas.json", &serde_json::Value::from(v).to_string());
}
