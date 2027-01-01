//! O mesmo %AppData%\Ilha\config.json que a Central grava. Aqui a ilha só lê.
use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Config {
    pub ativada: bool,
    pub mostrar_midia: bool,
    pub mostrar_volume: bool,
    pub mostrar_bateria: bool,
    pub expandir_ao_passar_mouse: bool,
    pub cor_de_destaque: String,
    pub usar_cor_do_windows: bool,
    pub estilo_ilha: String,
    pub substituir_popup_volume: bool,
    pub mostrar_mic_camera: bool,
    pub mostrar_capturas: bool,
    /// Os avisos dos programas também aparecem na ilha.
    pub mostrar_notificacoes: bool,
    pub esconder_em_tela_cheia: bool,
    pub recolher_sob_janelas: bool,
    pub tamanho: String,
    pub fundo: String,
    pub animacao: String,
    pub distancia_topo: i32,
    pub monitor: i32,
    /// Onde ficam a barra, o dock e o menu Iniciar. Negativo: no mesmo da ilha.
    pub monitor_barra: i32,
    pub estilo_ativo: String,
    pub modo_leve: bool,
    pub modo_jogo_auto: bool,
    /// Onde o medidor aparece nos jogos: Nenhum, Esquerda, Ilha ou Direita.
    pub medidor_jogo: String,
    pub guardar_copiados: bool,
    pub iniciar_proprio: bool,
    /// Onde o menu da Ilha abre (nucleo::iniciar::POSICOES).
    pub iniciar_posicao: String,
    pub rastro_mouse: String,
    pub relogio_estilo: String,
    pub relogio_posicao: String,
    pub relogio_data: bool,
    pub texto_na_tela: String,
    pub animar_janelas: bool,
    /// O Alt+Tab é o nosso, com a cara do estilo.
    pub alt_tab_proprio: bool,
    /// Janelas, Carrossel, Icones ou Lista (nucleo::alternador::MODOS).
    pub alt_tab_visual: String,
    /// A letra da música na ilha: Nao, Aberta (só com ela aberta) ou Sempre.
    pub letra_da_musica: String,
    /// A capa da música gira como um disco.
    pub disco_girando: bool,
    /// O foco para a música ao começar.
    pub foco_para_musica: bool,
    /// A janela em uso no meio e as outras em miniatura na lateral.
    pub palco: bool,
    /// Um código de uso único que chega num aviso ganha um botão de copiar.
    pub mostrar_codigos: bool,
    /// Conta quanto cada programa é usado. Só neste PC.
    pub tempo_de_uso: bool,
    /// O que aparece no painel da ilha, na ordem (nucleo::blocos).
    pub painel_blocos: Vec<String>,
    pub painel_atalhos: Vec<String>,
    /// Um download que termina aparece na ilha.
    pub mostrar_downloads: bool,
    /// Sem avisos enquanto outro programa grava ou transmite a tela.
    pub silencio_ao_compartilhar: bool,
    /// Baixa e instala as versões novas sem perguntar.
    pub atualizar_sozinho: bool,
    /// Um programa que para de responder aparece na ilha, com o botão de fechar.
    pub avisar_travados: bool,
    /// Enquanto toca, o dock, as barras e o papel de parede ficam na cor da capa.
    pub musica_toma_conta: bool,
    /// A letra acende conforme é cantada.
    pub letra_por_palavra: bool,
    /// Caps Lock e Num Lock aparecem na ilha ao mudar.
    pub avisar_teclas: bool,
    /// Espaço no Explorador mostra o arquivo sem abrir.
    pub ver_com_espaco: bool,
    /// A cor do vidro da ilha, do dock, das barras e do Iniciar. Vazio: a do estilo.
    pub cor_do_vidro: String,
    /// Normal, Jogo, Estudo ou Relaxar: cada um guarda o papel de parede e a cor dele (modos.rs).
    pub modo_atual: String,
    pub paleta_ativa: String,
    /// Ícones de programas que aparecem na ilha (nucleo::minimizados::endereco).
    pub ilha_apps: Vec<String>,
    pub aparencia: Aparencia,
}
/// Como a pessoa quer o Windows.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Aparencia {
    /// Claro, Escuro ou Automatico.
    pub modo: String,
    pub hora_claro: String,
    pub hora_escuro: String,
    pub cor_automatica: bool,
    pub papel_claro: String,
    pub papel_escuro: String,
    pub ocultar_barra: bool,
}
impl Aparencia {
    /// No modo automático, se nesta hora (em minutos desde a meia-noite) o Windows deve estar claro.
    pub fn claro_agora(&self, minutos: u32) -> Option<bool> {
        if self.modo != "Automatico" {
            return None;
        }
        let ler = |h: &str, falta: u32| {
            let mut p = h.split(':').map(|n| n.trim().parse::<u32>().ok());
            match (p.next().flatten(), p.next().flatten()) {
                (Some(h), Some(m)) if h < 24 && m < 60 => h * 60 + m,
                _ => falta,
            }
        };
        let (inicio, fim) = (ler(&self.hora_claro, 7 * 60), ler(&self.hora_escuro, 19 * 60));
        Some(if inicio <= fim {
            (inicio..fim).contains(&minutos)
        } else {
            !(fim..inicio).contains(&minutos)
        })
    }
    /// O papel de parede deste modo; sem um próprio, serve o do outro.
    pub fn papel(&self, claro: bool) -> &str {
        let (este, outro) = if claro {
            (&self.papel_claro, &self.papel_escuro)
        } else {
            (&self.papel_escuro, &self.papel_claro)
        };
        if este.is_empty() {
            outro
        } else {
            este
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self {
            ativada: true,
            mostrar_midia: true,
            mostrar_volume: true,
            mostrar_bateria: true,
            expandir_ao_passar_mouse: true,
            cor_de_destaque: "#0A84FF".into(),
            usar_cor_do_windows: true,
            estilo_ilha: "Sistema".into(),
            substituir_popup_volume: true,
            mostrar_mic_camera: true,
            mostrar_capturas: true,
            mostrar_notificacoes: true,
            esconder_em_tela_cheia: true,
            recolher_sob_janelas: true,
            tamanho: "Normal".into(),
            fundo: "Preto".into(),
            animacao: "Mola".into(),
            distancia_topo: 6,
            monitor: 0,
            monitor_barra: -1,
            estilo_ativo: "Padrao".into(),
            modo_leve: false,
            modo_jogo_auto: false,
            medidor_jogo: "Nenhum".into(),
            guardar_copiados: true,
            iniciar_proprio: false,
            iniciar_posicao: "Automatico".into(),
            rastro_mouse: "Nenhum".into(),
            relogio_estilo: "Nenhum".into(),
            relogio_posicao: "Centro".into(),
            relogio_data: false,
            texto_na_tela: String::new(),
            animar_janelas: true,
            alt_tab_proprio: true,
            alt_tab_visual: "Janelas".into(),
            letra_da_musica: "Aberta".into(),
            disco_girando: true,
            foco_para_musica: true,
            palco: false,
            mostrar_downloads: true,
            silencio_ao_compartilhar: true,
            atualizar_sozinho: true,
            avisar_travados: true,
            musica_toma_conta: false,
            letra_por_palavra: true,
            avisar_teclas: true,
            ver_com_espaco: true,
            mostrar_codigos: true,
            tempo_de_uso: false,
            painel_blocos: vec![],
            painel_atalhos: vec![],
            cor_do_vidro: String::new(),
            modo_atual: String::new(),
            paleta_ativa: String::new(),
            ilha_apps: vec![],
            aparencia: Default::default(),
        }
    }
}

/// Altura da barra superior dos estilos que têm uma: a ilha fica logo abaixo.
const BARRA_SUPERIOR: f32 = crate::barra::ALTURA + 4.0;

impl Config {
    /// `None` se o arquivo está pela metade (a Central ainda gravando): quem chama fica com o que tinha.
    pub fn ler(json: &str) -> Option<Config> {
        serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()
    }
    /// O estilo mantém a barra de tarefas do Windows à mostra: o ícone perto do relógio faz sentido.
    pub fn barra_do_windows(&self) -> bool {
        self.sem_barra_propria() && !self.aparencia.ocultar_barra
    }
    /// O estilo não tem barra de tarefas nem dock: quem está embaixo é a barra do Windows.
    pub fn sem_barra_propria(&self) -> bool {
        let e = self.estilo_ativo.as_str();
        crate::estilo::barra(e).is_none() && crate::dock::forma(e, "").is_none()
    }
    /// Os monitores da ilha e da barra, entre os `n` que existem.
    pub fn monitores(&self, n: usize) -> (usize, usize) {
        let cabe = |m: i32| (m.max(0) as usize).min(n.saturating_sub(1));
        let ilha = cabe(self.monitor);
        (ilha, if self.monitor_barra < 0 { ilha } else { cabe(self.monitor_barra) })
    }
    /// As duas só diferem em chaves de ligar e desligar, que não mudam cor, tamanho nem lugar de nada.
    pub fn mesma_cara(&self, outra: &Config) -> bool {
        let chaves = Config {
            modo_leve: outra.modo_leve,
            modo_jogo_auto: outra.modo_jogo_auto,
            medidor_jogo: outra.medidor_jogo.clone(),
            guardar_copiados: outra.guardar_copiados,
            iniciar_proprio: outra.iniciar_proprio,
            iniciar_posicao: outra.iniciar_posicao.clone(),
            rastro_mouse: outra.rastro_mouse.clone(),
            animar_janelas: outra.animar_janelas,
            alt_tab_proprio: outra.alt_tab_proprio,
            alt_tab_visual: outra.alt_tab_visual.clone(),
            letra_da_musica: outra.letra_da_musica.clone(),
            disco_girando: outra.disco_girando,
            foco_para_musica: outra.foco_para_musica,
            palco: outra.palco,
            mostrar_downloads: outra.mostrar_downloads,
            silencio_ao_compartilhar: outra.silencio_ao_compartilhar,
            atualizar_sozinho: outra.atualizar_sozinho,
            avisar_travados: outra.avisar_travados,
            musica_toma_conta: outra.musica_toma_conta,
            cor_do_vidro: outra.cor_do_vidro.clone(),
            modo_atual: outra.modo_atual.clone(),
            letra_por_palavra: outra.letra_por_palavra,
            avisar_teclas: outra.avisar_teclas,
            ver_com_espaco: outra.ver_com_espaco,
            mostrar_codigos: outra.mostrar_codigos,
            tempo_de_uso: outra.tempo_de_uso,
            painel_blocos: outra.painel_blocos.clone(),
            painel_atalhos: outra.painel_atalhos.clone(),
            mostrar_notificacoes: outra.mostrar_notificacoes,
            relogio_estilo: outra.relogio_estilo.clone(),
            relogio_posicao: outra.relogio_posicao.clone(),
            relogio_data: outra.relogio_data,
            texto_na_tela: outra.texto_na_tela.clone(),
            ..self.clone()
        };
        chaves == *outra
    }
    pub fn fator(&self) -> f32 {
        match self.tamanho.as_str() {
            "Pequena" => 0.85,
            "Grande" => 1.15,
            _ => 1.0,
        }
    }
    /// `n`: quantos monitores existem. A barra de cima só empurra a ilha se está no mesmo que ela.
    pub fn topo(&self, n: usize) -> f32 {
        let (ilha, dela) = self.monitores(n);
        let barra = (crate::barra::tem_barra(&self.estilo_ativo) || crate::estilo::barra(&self.estilo_ativo).is_some_and(|b| b.em_cima())) && ilha == dela;
        self.distancia_topo.clamp(0, 40) as f32 + if barra { BARRA_SUPERIOR } else { 0.0 }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn le_o_arquivo_da_central() {
        let c = Config::ler(
            r#"{"Ativada":true,"MostrarMicCamera":false,"Tamanho":"Grande","DistanciaTopo":10,"EstiloAtivo":"Mac",
            "DockFixados":[{"Nome":"x"}],"Aparencia":{"Modo":"Claro"},"ExpandirAoPassarMouse":false,"UsarCorDoWindows":false}"#,
        )
        .unwrap();
        assert!(!c.mostrar_mic_camera && !c.expandir_ao_passar_mouse && !c.usar_cor_do_windows);
        assert_eq!((c.fator(), c.topo(1)), (1.15, 44.0));
        assert!(c.mostrar_volume, "o que falta no arquivo fica no padrão");
    }
    #[test]
    fn modo_automatico() {
        let a = |claro: &str, escuro: &str| Aparencia {
            modo: "Automatico".into(),
            hora_claro: claro.into(),
            hora_escuro: escuro.into(),
            ..Default::default()
        };
        assert_eq!(
            (a("07:00", "19:00").claro_agora(8 * 60), a("07:00", "19:00").claro_agora(20 * 60)),
            (Some(true), Some(false))
        );
        assert_eq!(
            (a("20:00", "06:30").claro_agora(23 * 60), a("20:00", "06:30").claro_agora(12 * 60)),
            (Some(true), Some(false))
        );
        assert_eq!(a("xx", "").claro_agora(8 * 60), Some(true));
        assert_eq!(Aparencia::default().claro_agora(0), None);
    }
    #[test]
    fn chaves_nao_mudam_a_cara() {
        let a = Config::default();
        let com = |f: fn(&mut Config)| {
            let mut c = a.clone();
            f(&mut c);
            c.mesma_cara(&a)
        };
        assert!(com(|c| c.rastro_mouse = "Cometa".into()) && com(|c| c.modo_leve = true));
        assert!(!com(|c| c.estilo_ativo = "Mac".into()) && !com(|c| c.distancia_topo = 9));
    }
    #[test]
    fn cada_um_no_seu_monitor() {
        let c = |monitor, monitor_barra| Config {
            monitor,
            monitor_barra,
            estilo_ativo: "Mac".into(),
            ..Default::default()
        };
        assert_eq!((c(1, -1).monitores(2), c(0, 1).monitores(2), c(3, 2).monitores(2)), ((1, 1), (0, 1), (1, 1)));
        assert_eq!(c(0, 1).monitores(1), (0, 0), "com um monitor desligado, tudo volta para o que sobrou");
        assert!(c(0, 1).topo(2) < c(0, 1).topo(1), "sem a barra em cima dela, a ilha sobe");
    }
    #[test]
    fn arquivo_pela_metade_nao_vale() {
        assert!(Config::ler("{\"Ativada\":tr").is_none());
        assert!(Config::ler("").is_none());
    }
    #[test]
    fn distancia_absurda_e_limitada() {
        assert_eq!(
            Config {
                distancia_topo: 900,
                ..Default::default()
            }
            .topo(1),
            40.0
        );
    }
}
