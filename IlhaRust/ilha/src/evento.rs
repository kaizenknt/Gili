//! Tudo o que acontece vira um evento numa fila. O programa dorme até chegar um.
use crate::midia::{Capa, Musica, Tempo};
use crate::quadro::Qual;
use crate::util::Comando;
use nucleo::dock::ItemDock;
use nucleo::iniciar::App;
use nucleo::widgets::Clima;
use smooth_shapes::color::Color;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::SeqCst};
use std::sync::Mutex;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

pub enum Evento {
    MouseMexeu(i32, i32),
    MouseSaiu,
    Apertou(i32, i32),
    Soltou(i32, i32),
    Menu,
    Alarme(usize),
    Musica(Option<Musica>),
    /// Em que ponto está a música. `None` se o programa não diz.
    Tempo(Option<Tempo>),
    /// Um download terminou: o arquivo e a miniatura dele.
    Baixou(String, Option<Capa>),
    /// Uma captura de tela nova: o arquivo e a imagem reduzida.
    Captura(String, Capa),
    /// Nível de 0 a 1 e se está mudo.
    Volume(f32, bool),
    Energia,
    /// Quem usa o microfone, e se a câmera está em uso.
    Privacidade(Option<String>, bool),
    Config,
    Tema,
    Tela,
    /// A janela em uso trocou, abriu, mudou de tamanho...
    Janela,
    /// Como está a internet.
    Rede(nucleo::rede::Rede),
    Barra(NaBarra),
    Dock(NoDock),
    /// Nível e mudo, só para os widgets: ninguém mexeu no volume agora. `None` sem dispositivo de som.
    VolumeAtual(Option<(f32, bool)>),
    /// As tarefas ou as notas mudaram.
    Anotacoes,
    /// Trocar entre claro e escuro.
    ModoEscuro,
    /// O ícone perto do relógio foi clicado; `true` com o botão direito.
    Bandeja(bool),
    BandejaSumiu,
    Previa(NaPrevia),
    /// Abrir um painel (ou fechar, se já está aberto).
    Painel(Comando),
    NoPainel(NoPainel),
    /// De que arquivo é, e a imagem; `None` se ele não tem ícone.
    Icone(String, Option<Capa>),
    /// Alguém copiou alguma coisa.
    Copiou,
    /// Uma das teclas combinadas, pelo número com que foi registrada.
    Atalho(usize),
    Quadro(Qual, NoQuadro),
    /// A tecla Windows, ou o botão Iniciar do dock.
    Iniciar,
    Apps(Vec<App>),
    Jogos(Vec<App>),
    /// O que foi digitado no Iniciar, e os arquivos achados.
    Arquivos(String, Vec<App>),
    /// Outra janela veio para a frente.
    Frente(isize),
    /// O que o Windows conta às barras de tarefas.
    Shell(Shell, isize),
    /// Os ícones dos programas minimizados mudaram.
    Minimizados,
    /// A área de trabalho ou as janelas foram arrumadas; o que dizer.
    Organizou(String),
    /// Alt+Tab: 1 para a próxima janela, -1 para a de antes.
    AltTab(i32),
    AltTabSeta(u16),
    /// Soltaram o Alt, ou desistiram.
    AltTabFim(bool),
    /// Algo que o painel da ilha esperava.
    Rapido(crate::rapido::Novidade),
    /// O que foi lido na tela; vazio se nada.
    Recortou(crate::recorte::Oque, String),
    /// Caps Lock (falso) ou Num Lock (verdadeiro) foi apertado e solto.
    Trava(bool),
    /// De um celular pareado (pareado.rs).
    DoCelular(crate::pareado::Recado),
    /// Liga ou desliga o Palco das janelas (elenco.rs).
    AlternarPalco,
    /// O papel de parede, para a cortina do Palco.
    FundoDoPalco(Option<Capa>),
    /// Abre a tela da música, ou fecha se já está aberta.
    Palco,
    /// A cor do vidro, na mão de quem escolhe; verdadeiro quando soltou: aí fica guardada.
    CorDoVidro(String, bool),
    /// Um programa parou de responder: o processo dele.
    Travou(u32),
    /// Escolher um pedaço da tela.
    Recortar(crate::recorte::Oque),
    /// Um programa mandou um aviso ao Windows. `quem`: o nome com que ele se apresenta.
    Notificacao {
        quem: String,
        titulo: String,
        texto: String,
        /// Dá para responder por aqui.
        resposta: Option<nucleo::avisos::Resposta>,
        clique: Option<nucleo::avisos::Clique>,
    },
    /// A letra desta música (título e artista), vazia se não achou, e quanto a pessoa já a adiantou.
    Letra(String, String, Vec<nucleo::letra::Linha>, i64),
    /// Adiantar ou atrasar a letra que está tocando, em milissegundos.
    AjustarLetra(i64),
    /// Ir para um ponto da música, de 0 a 1.
    IrPara(f32),
    /// Marcar um alarme, do jeito que foi escrito.
    NovoAlarme(String),
    /// A lista de alarmes mudou no disco.
    Alarmes,
    /// Abrir a pasta do dock com este nome interno, que está neste lugar. Se é para abrir ao lado, e não em cima.
    AbrirPasta(String, [f32; 4], bool),
    /// O mesmo, com uma pasta de verdade do disco.
    AbrirArquivos(String, [f32; 4], bool),
    /// Começar o foco, de tantos minutos; com zero, terminar o que está valendo.
    Foco(u64),
    /// O que se mandou o PC fazer, escrevendo no Iniciar ou num painel.
    Pc(nucleo::pc::Ordem),
    /// O visual de um código terminou de ser aplicado, ou não deu.
    Visual(&'static str),
    /// A tela apagou ou o PC foi bloqueado; falso quando a pessoa volta.
    Ausente(bool),
    /// Uma janela passou a ficar por cima das outras: a ilha continua em cima dela.
    PorCima,
    /// Ligar um timer, em minutos.
    Timer(u64),
    /// O selo de algum programa pode ter mudado.
    Avisos,
    /// Os que não mandaram o ícone.
    Calados(Vec<crate::recepcao::Minimizado>),
    /// Abrir o painel deles, em cima deste lugar da tela.
    AbrirMinimizados([f32; 4]),
    /// Clicaram no relógio, que está neste lugar da tela. Se é para abrir ao lado dele, e não em cima.
    AbrirHorario([f32; 4], bool),
    /// Mudaram o perfil de um jogo.
    Perfis,
    /// Terminaram de arrastar ou esticar uma janela.
    Arrumaram,
    Minimizou(isize),
    Voltou(isize),
    /// Positivo para cima.
    Roda(i32),
    /// Algo de outro programa passa por cima da ilha.
    Arrastando(bool),
    /// E está neste ponto da tela, da esquerda para a direita.
    ArrastandoEm(i32),
    Soltaram(Vec<String>, i32),
    /// O papel de parede mudou: a cor que mais aparece, e se a parte de cima é clara.
    Papel(Option<Color>, bool),
    /// Saíram estes arquivos do conversor.
    Converteu(Vec<String>),
    /// O Windows mostrou a barra de tarefas de novo.
    BarraDeTarefas,
}
/// O que acontece numa das janelas de quadro.rs. Os pontos são dela, em pixels.
pub enum NoQuadro {
    MouseMexeu(i32, i32),
    MouseSaiu,
    Apertou(i32, i32),
    Soltou(i32, i32),
    Meio(i32, i32),
    Menu(i32, i32),
    /// Positivo para cima.
    Roda(i32),
    Alarme(usize),
    Tecla(u16),
    Letra(char),
    /// Outra janela tomou o teclado.
    Perdeu,
    /// Acertaram o relógio, ou o PC voltou de suspenso.
    Hora,
    Lugar,
    Registrar,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Abriu,
    Fechou,
    /// Trocou de nome ou de ícone.
    Mudou,
    Chamou,
}
pub enum NoPainel {
    MouseMexeu(i32, i32),
    MouseSaiu,
    Apertou(i32, i32),
    Soltou(i32, i32),
    Roda(i32),
    /// Hora de ver se clicaram fora.
    Conferir,
    /// Mais um quadro de algo que está se mexendo.
    Passo,
    Enter,
    Esc,
}
pub enum NaPrevia {
    MouseMexeu(i32, i32),
    MouseSaiu,
    Apertou(i32, i32),
    Clicou(i32, i32),
    /// Botão do meio: fecha a janela.
    Fechar(i32, i32),
    /// Positivo para cima.
    Roda(i32),
    /// O volume do programa neste caminho, e se está mudo.
    Som(String, (f32, bool)),
}
/// O que acontece no dock. Os pontos são da janela dele, em pixels.
pub enum NoDock {
    MouseMexeu(i32, i32),
    MouseSaiu,
    Apertou(i32, i32),
    Soltou(i32, i32),
    /// Alguém tomou o mouse no meio de um arrasto.
    Cancelou,
    Duplo(i32, i32),
    Meio(i32, i32),
    /// Positivo para cima.
    Roda(i32, i32, i32),
    Menu(i32, i32),
    Alarme(usize),
    Lugar,
    Registrar,
    /// Uma janela abriu, fechou, veio para a frente ou trocou de nome.
    Janelas,
    /// Uma janela está chamando.
    Chamou(isize),
    /// Algo de outro programa passa por cima do dock.
    Arrastando(bool),
    /// E está neste ponto da tela.
    ArrastandoEm(i32, i32),
    /// O que caiu no dock e em que ponto da tela.
    Soltaram(Vec<ItemDock>, i32, i32),
    Lixeira(Option<i64>),
    /// Para que cidade é a resposta, e a resposta.
    Clima(String, Clima),
    /// Os jogos de graça e as promoções. `None`: não deu para perguntar.
    Ofertas(Option<nucleo::gratis::Ofertas>),
    /// A foto seguinte do widget: o arquivo e a imagem.
    Foto(String, crate::midia::Capa),
    /// Como está o ar-condicionado. `None`: não respondeu.
    Ar(Option<nucleo::ar::Estado>),
    /// Num widget solto na tela, pela janela dele.
    Solto(isize, NoSolto),
}
impl Evento {
    /// Para o registro: o que estava acontecendo. Vazio para o que vem toda hora e não diz nada.
    pub fn nome(&self) -> String {
        match self {
            Evento::MouseMexeu(..) | Evento::MouseSaiu | Evento::Musica(_) | Evento::Tempo(_) | Evento::VolumeAtual(_) => String::new(),
            Evento::Dock(NoDock::MouseMexeu(..) | NoDock::MouseSaiu | NoDock::Solto(..)) => String::new(),
            Evento::Quadro(q, NoQuadro::MouseMexeu(..) | NoQuadro::MouseSaiu) => format!("mouse em {q:?}"),
            Evento::Quadro(q, _) => format!("{q:?}"),
            Evento::Painel(c) => format!("painel {c:?}"),
            Evento::NoPainel(_) => "dentro do painel".into(),
            Evento::Previa(_) => "miniaturas do dock".into(),
            Evento::Dock(_) => "dock".into(),
            Evento::Barra(_) => "barra".into(),
            Evento::Icone(c, _) => format!("ícone de {}", c.rsplit('\\').next().unwrap_or(c)),
            Evento::Iniciar => "Iniciar".into(),
            Evento::Apps(l) => format!("lista de {} programas", l.len()),
            Evento::Jogos(_) => "lista de jogos".into(),
            Evento::Arquivos(_, l) => format!("busca achou {} arquivos", l.len()),
            Evento::Menu => "menu da ilha".into(),
            Evento::Alarme(n) => format!("alarme {n}"),
            Evento::Janela | Evento::Frente(_) => "troca de janela".into(),
            Evento::Minimizou(_) | Evento::Voltou(_) => "animação de janela".into(),
            Evento::Minimizados | Evento::Calados(_) | Evento::AbrirMinimizados(_) => "programas minimizados".into(),
            Evento::AbrirHorario(..) => "relógio".into(),
            Evento::AltTab(_) | Evento::AltTabSeta(_) | Evento::AltTabFim(_) => "Alt+Tab".into(),
            Evento::Baixou(..) => "download".into(),
            Evento::Captura(..) => "captura de tela".into(),
            Evento::Notificacao { .. } => "notificação".into(),
            Evento::Rapido(_) => "painel rápido".into(),
            Evento::Letra(..) => "letra da música".into(),
            Evento::AbrirPasta(..) | Evento::AbrirArquivos(..) => "pasta do dock".into(),
            Evento::Recortar(_) | Evento::Recortou(..) => "recorte da tela".into(),
            Evento::Config => "configuração".into(),
            _ => "outro".into(),
        }
    }
}
/// Os pontos são da janela do widget, em pixels.
pub enum NoSolto {
    MouseMexeu(i32, i32),
    MouseSaiu,
    Apertou(i32, i32),
    Soltou(i32, i32),
    Cancelou,
    Duplo(i32, i32),
    Menu,
    Roda(i32),
    /// Os monitores mudaram.
    Tela,
}
/// O que acontece na barra de cima.
pub enum NaBarra {
    MouseMexeu(i32),
    MouseSaiu,
    Apertou(i32),
    Soltou(i32),
    Menu,
    /// A barra de tarefas ou outra barra mudou de lugar.
    Lugar,
    /// O Explorador reiniciou e esqueceu do espaço reservado.
    Registrar,
    Relogio,
    /// Hora de ler o processador e a memória.
    Medir,
}

pub const ACORDAR: u32 = WM_APP + 1;
static JANELA: AtomicIsize = AtomicIsize::new(0);
static AVISADO: AtomicBool = AtomicBool::new(false);
static FILA: Mutex<VecDeque<Evento>> = Mutex::new(VecDeque::new());

pub fn receber_em(h: HWND) {
    JANELA.store(h.0 as isize, SeqCst);
    // Um aviso mandado à janela anterior se perde com ela; sem isto ninguém mais avisaria
    AVISADO.store(false, SeqCst);
}
/// Pode ser chamado de qualquer thread.
pub fn enviar(e: Evento) {
    {
        let mut f = FILA.lock().unwrap_or_else(|x| x.into_inner());
        // Arrastar uma janela avisa centenas de vezes por segundo; um aviso na fila já basta
        if matches!((f.back(), &e), (Some(Evento::Janela), Evento::Janela)) {
            return;
        }
        f.push_back(e);
    }
    let h = JANELA.load(SeqCst);
    if h != 0 && !AVISADO.swap(true, SeqCst) {
        let _ = unsafe { PostMessageW(Some(HWND(h as _)), ACORDAR, WPARAM(0), LPARAM(0)) };
    }
}
/// Chamar antes de esvaziar a fila: o que chegar daqui em diante acorda o programa de novo.
pub fn atento() {
    AVISADO.store(false, SeqCst);
}
pub fn proximo() -> Option<Evento> {
    FILA.lock().unwrap_or_else(|x| x.into_inner()).pop_front()
}
