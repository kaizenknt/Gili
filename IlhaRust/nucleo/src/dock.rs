//! O dock: o que aparece, em que ordem, onde fica cada peça e com que cores.
use crate::config::Config;
use crate::cores::{banho, cor, cores, escolher_claro, paleta, tom, Sistema};
use serde::{Deserialize, Serialize};
use smooth_shapes::color::{rgb, Color};
use smooth_shapes::{rect, Rect};

// ---------------------------------------------------------------- configuração

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct ItemDock {
    pub nome: String,
    pub caminho: String,
    pub argumentos: String,
    pub glifo: String,
    /// Os apps de uma pasta. O caminho dela é só um nome interno (`pasta:1`).
    pub itens: Vec<ItemDock>,
}
const PASTA: &str = "pasta:";
impl ItemDock {
    pub fn e_pasta(&self) -> bool {
        self.caminho.starts_with(PASTA)
    }
    /// O nome para mostrar; o de uma pasta diz o que há nela.
    pub fn como_se_chama(&self) -> String {
        if !self.e_pasta() {
            return self.nome.clone();
        }
        let nomes: Vec<&str> = self.itens.iter().map(|i| i.nome.as_str()).take(2).collect();
        let resto = self.itens.len() - nomes.len();
        nomes.join(", ") + &if resto > 0 { format!(" e mais {resto}") } else { String::new() }
    }
}
/// Um programa que se pode abrir com um arquivo: um `.exe` ou um app da Loja.
pub fn e_programa(caminho: &str) -> bool {
    let c = caminho.to_lowercase();
    c.ends_with(".exe") || c.starts_with(r"shell:appsfolder\")
}
/// Um arquivo que outro programa abre. Programas e atalhos soltos no dock são para fixar.
pub fn e_documento(caminho: &str) -> bool {
    const ABREM_SOZINHOS: [&str; 7] = [".exe", ".lnk", ".url", ".bat", ".cmd", ".msi", ".appref-ms"];
    let c = caminho.to_lowercase();
    !c.starts_with("shell:") && !ABREM_SOZINHOS.iter().any(|f| c.ends_with(f))
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct WidgetDock {
    pub tipo: String,
    pub tamanho: String,
    pub lado: String,
    /// Onde fica solto na tela, em pixels. Zero e zero: ainda não foi posto em lugar nenhum.
    pub x: i32,
    pub y: i32,
    /// Os que dividem o mesmo lugar, na ordem em que aparecem depois deste. A roda do mouse troca.
    pub outros: Vec<String>,
    /// Um dos `VISUAIS`.
    pub visual: String,
}
impl Default for WidgetDock {
    fn default() -> Self {
        widget("", "M", "Depois")
    }
}
fn widget(tipo: &str, tamanho: &str, lado: &str) -> WidgetDock {
    WidgetDock {
        tipo: tipo.into(),
        tamanho: tamanho.into(),
        lado: lado.into(),
        x: 0,
        y: 0,
        outros: vec![],
        visual: String::new(),
    }
}
/// Onde um widget fica: nos lados do dock, ou solto em qualquer lugar da tela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grupo {
    Antes,
    Depois,
    Solto,
}
impl Grupo {
    pub fn nome(self) -> &'static str {
        match self {
            Grupo::Antes => "Antes",
            Grupo::Depois => "Depois",
            Grupo::Solto => "Solto",
        }
    }
}
impl WidgetDock {
    pub fn grupo(&self) -> Grupo {
        match self.lado.as_str() {
            "Antes" => Grupo::Antes,
            // Os dois cantos existiram por pouco tempo
            "Solto" | "CantoInicio" | "CantoFim" => Grupo::Solto,
            _ => Grupo::Depois,
        }
    }
    pub fn solto(&self) -> bool {
        self.grupo() == Grupo::Solto
    }
    /// Os de um programa aparecem e somem com ele: esses ficam sozinhos.
    pub fn empilhavel(&self) -> bool {
        nome_do_widget(&self.tipo).is_some() && crate::minimizados::de_endereco(&self.tipo).is_none()
    }
    /// O mesmo nome, qualquer que seja o da pilha que está à mostra.
    pub fn raiz(&self) -> &str {
        self.outros.iter().map(String::as_str).chain([self.tipo.as_str()]).min().unwrap_or_default()
    }
    /// Qual da pilha está à mostra, e quantos há.
    pub fn na_pilha(&self) -> (usize, usize) {
        let n = self.outros.len() + 1;
        let depois = self.outros.iter().position(|o| o == self.raiz()).map_or(0, |i| i + 1);
        ((n - depois) % n, n)
    }
    pub fn girar(&mut self, frente: bool) {
        if self.outros.is_empty() {
            return;
        }
        if frente {
            let novo = self.outros.remove(0);
            self.outros.push(std::mem::replace(&mut self.tipo, novo));
        } else if let Some(novo) = self.outros.pop() {
            self.outros.insert(0, std::mem::replace(&mut self.tipo, novo));
        }
    }
    /// Tira da pilha o que está à mostra. Falso: era o único.
    pub fn tirar_da_pilha(&mut self) -> bool {
        let sobra = !self.outros.is_empty();
        if sobra {
            self.tipo = self.outros.remove(0);
        }
        sobra
    }
}
/// Põe um widget (ou uma pilha) no lugar de outro; o que chegou fica à mostra.
pub fn empilhar(l: &mut Vec<WidgetDock>, de: usize, em: usize) {
    if de == em || de.max(em) >= l.len() || !l[de].empilhavel() || !l[em].empilhavel() {
        return;
    }
    let d = l[de].clone();
    let alvo = &mut l[em];
    let eram = std::mem::take(&mut alvo.outros);
    let primeiro = std::mem::replace(&mut alvo.tipo, d.tipo);
    for t in d.outros.into_iter().chain([primeiro]).chain(eram) {
        if t != alvo.tipo && !alvo.outros.contains(&t) {
            alvo.outros.push(t);
        }
    }
    l.remove(de);
}
/// O que está à mostra volta a ter um lugar só dele, logo depois da pilha.
pub fn separar(l: &mut Vec<WidgetDock>, i: usize) {
    let Some(w) = l.get_mut(i) else { return };
    let mut sozinho = WidgetDock { outros: vec![], ..w.clone() };
    if w.tirar_da_pilha() {
        (sozinho.x, sozinho.y) = (0, 0);
        l.insert(i + 1, sozinho);
    }
}
/// Do fundo de um widget solto até o desenho dele: fica da altura do dock.
pub const BORDA_DO_SOLTO: f32 = (ESPESSURA - PECA) / 2.0;
/// O das fotos é quase só a foto.
pub fn borda_do_solto(tipo: &str) -> f32 {
    if tipo == "fotos" {
        6.0
    } else {
        BORDA_DO_SOLTO
    }
}

/// (x, y, largura, altura), em pixels da tela.
pub type Lugar = (i32, i32, i32, i32);
/// Um widget solto perto de uma borda ou de outro se encaixa sozinho: `perto` é a partir de que distância, e `margem`,
/// o que sobra entre eles. `areas`: o monitor e a parte dele livre de barras, como (esquerda, topo, direita, fundo).
/// Longe de tudo, fica exatamente onde foi posto; só não sai do monitor.
pub fn encaixar(l: Lugar, areas: [(i32, i32, i32, i32); 2], outros: &[Lugar], perto: i32, margem: i32) -> (i32, i32) {
    let (x, y, w, h) = l;
    // De um eixo por vez: começo e tamanho dele, e as bordas; dos outros, o eixo e o atravessado
    let ajustar = |u: i32, c: i32, bordas: [(i32, i32); 2], v: i32, e: i32, vizinhos: &[(i32, i32, i32, i32)]| {
        let mut alvos: Vec<i32> = bordas.iter().flat_map(|b| [b.0 + margem, b.1 - margem - c]).collect();
        for (ou, oc, ov, oe) in vizinhos {
            // Só quem está ao lado, ou quase
            if v < ov + oe + perto && ov - perto < v + e {
                alvos.extend([ou + oc + margem, ou - margem - c, *ou, ou + oc - c]);
            }
        }
        let melhor = alvos.into_iter().filter(|a| (a - u).abs() <= perto).min_by_key(|a| (a - u).abs()).unwrap_or(u);
        let (de, ate) = bordas[0];
        melhor.min(ate - c).max(de)
    };
    let na_horizontal = areas.map(|a| (a.0, a.2));
    let na_vertical = areas.map(|a| (a.1, a.3));
    let deitados: Vec<_> = outros.iter().map(|o| (o.0, o.2, o.1, o.3)).collect();
    let em_pe: Vec<_> = outros.iter().map(|o| (o.1, o.3, o.0, o.2)).collect();
    (ajustar(x, w, na_horizontal, y, h, &deitados), ajustar(y, h, na_vertical, x, w, &em_pe))
}

/// A parte do config.json que o dock usa, e a única que ele grava.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct Dados {
    pub dock_fixados: Vec<ItemDock>,
    pub dock_iniciado: bool,
    pub dock_widgets: Vec<WidgetDock>,
    /// Os ícones viram desenhos de uma cor só em ladrilhos de vidro.
    pub dock_icones_de_vidro: bool,
    /// A pasta do widget de fotos. Vazio: Imagens.
    pub fotos_pasta: String,
    pub dock_widgets_iniciado: bool,
    /// O ícone da internet já foi posto uma vez: se a pessoa tirar, não volta sozinho.
    pub dock_internet_iniciado: bool,
    /// Os do menu Iniciar. Eram os mesmos do dock; daí em diante cada um tem a sua lista.
    pub iniciar_fixados: Vec<ItemDock>,
    pub iniciar_separado: bool,
    pub dock_posicao: String,
    /// Mini, Pequeno, Normal ou Grande.
    pub dock_tamanho: String,
    /// Sem o botão dos programas minimizados.
    pub dock_sem_bandeja: bool,
    /// Sem o número de avisos em cima dos ícones.
    pub dock_sem_avisos: bool,
    pub widget_cidade: String,
    pub modo_leve: bool,
    /// Só para saber se desligar o modo leve traz o rastro de volta.
    pub rastro_mouse: String,
}
impl Dados {
    pub fn ler(json: &str) -> Option<Dados> {
        serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()
    }
    /// Todos os fixados no dock, com os que estão em pastas.
    pub fn fixados_soltos(&self) -> Vec<&ItemDock> {
        let um = |f: &'_ ItemDock| f.e_pasta();
        self.dock_fixados
            .iter()
            .flat_map(|f| if um(f) { f.itens.iter().collect() } else { vec![f] })
            .collect()
    }
    /// Tira do dock, esteja solto ou numa pasta. Sem `argumentos`, vale qualquer um.
    pub fn desafixar(&mut self, caminho: &str, argumentos: Option<&str>) {
        let sai = |f: &ItemDock| igual(&f.caminho, caminho) && argumentos.is_none_or(|a| a == f.argumentos);
        for f in &mut self.dock_fixados {
            f.itens.retain(|i| !sai(i));
        }
        self.dock_fixados.retain(|f| !sai(f));
        self.conferir_pastas();
    }
    /// Uma pasta com um app só volta a ser o app, e uma vazia some.
    fn conferir_pastas(&mut self) {
        for f in self.dock_fixados.iter_mut().filter(|f| f.e_pasta() && f.itens.len() == 1) {
            *f = f.itens.remove(0);
        }
        self.dock_fixados.retain(|f| !f.e_pasta() || !f.itens.is_empty());
    }
    /// Solta o fixado `de` em cima do `alvo`: entra na pasta que ele é, ou os dois viram uma no lugar dele.
    pub fn juntar(&mut self, de: usize, alvo: usize) {
        let l = &mut self.dock_fixados;
        if de == alvo || de >= l.len() || alvo >= l.len() || l[de].e_pasta() {
            return;
        }
        let app = l[de].clone();
        if l[alvo].e_pasta() {
            l[alvo].itens.push(app);
        } else {
            let livre = (1..).map(|n| format!("{PASTA}{n}")).find(|c| !l.iter().any(|f| f.caminho == *c));
            l[alvo] = ItemDock {
                nome: "Pasta".into(),
                caminho: livre.unwrap_or_default(),
                glifo: "\u{E8B7}".into(),
                itens: vec![l[alvo].clone(), app],
                ..Default::default()
            };
        }
        l.remove(de);
    }
    /// O app volta para o dock, logo depois da pasta.
    pub fn tirar_da_pasta(&mut self, pasta: &str, app: &ItemDock) {
        let Some(i) = self.dock_fixados.iter().position(|f| f.caminho == pasta) else {
            return;
        };
        let itens = &mut self.dock_fixados[i].itens;
        if let Some(j) = itens.iter().position(|f| f == app) {
            let app = itens.remove(j);
            self.dock_fixados.insert(i + 1, app);
            self.conferir_pastas();
        }
    }
    pub fn desfazer_pasta(&mut self, pasta: &str) {
        if let Some(i) = self.dock_fixados.iter().position(|f| f.caminho == pasta) {
            let itens = self.dock_fixados.remove(i).itens;
            self.dock_fixados.splice(i..i, itens);
        }
    }
    /// Os que aparecem no menu Iniciar.
    pub fn no_iniciar(&self) -> Vec<ItemDock> {
        let l = if self.iniciar_separado { &self.iniciar_fixados } else { &self.dock_fixados };
        l.iter().filter(|f| f.glifo.is_empty() && !f.caminho.is_empty()).cloned().collect()
    }
    /// Uma vez só: o Iniciar começa com o que a pessoa já via nele.
    pub fn separar_o_iniciar(&mut self) {
        if !self.iniciar_separado {
            self.iniciar_fixados = self.no_iniciar();
            self.iniciar_separado = true;
        }
    }
    /// Põe ou tira do menu Iniciar, sem mexer no dock.
    pub fn fixar_no_iniciar(&mut self, item: ItemDock, sim: bool) {
        self.separar_o_iniciar();
        self.iniciar_fixados.retain(|f| !igual(&f.caminho, &item.caminho));
        if sim {
            self.iniciar_fixados.push(item);
        }
    }
}
/// O nome de um item achado na busca: sem o disco no fim e sem o ".exe".
pub fn nome_para_fixar(nome: &str, caminho: &str) -> String {
    let disco = caminho.get(..2).filter(|d| d.ends_with(':')).map(|d| format!(" ({d})"));
    let nome = disco.and_then(|d| nome.strip_suffix(&d)).unwrap_or(nome);
    match nome.len().checked_sub(4).filter(|i| *i > 0).and_then(|i| nome.split_at_checked(i)) {
        Some((antes, fim)) if fim.eq_ignore_ascii_case(".exe") => antes.into(),
        _ => nome.into(),
    }
}
/// Aplica uma mudança no arquivo inteiro, sem perder o que as outras partes do programa guardam nele.
pub fn mudar(json: &str, f: impl FnOnce(&mut Dados)) -> Option<(String, Dados)> {
    let mut tudo: serde_json::Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()?;
    let mut d: Dados = serde_json::from_value(tudo.clone()).ok()?;
    let campos = |d: &Dados| match serde_json::to_value(d) {
        Ok(serde_json::Value::Object(m)) => m,
        _ => Default::default(),
    };
    let antes = campos(&d);
    f(&mut d);
    // Só o que mudou: um campo que faltava no arquivo continua por conta de quem o criou
    let novos = campos(&d).into_iter().filter(|(k, v)| antes.get(k) != Some(v));
    tudo.as_object_mut()?.extend(novos);
    Some((serde_json::to_string_pretty(&tudo).ok()?, d))
}
/// O primeiro dock de cada pessoa já vem com alguns widgets.
pub fn widgets_iniciais() -> Vec<WidgetDock> {
    vec![
        widget("tocando", "G", "Antes"),
        widget("cpu", "P", "Depois"),
        widget("ram", "P", "Depois"),
        widget("relogio", "M", "Depois"),
    ]
}

/// Antes do relógio, como no Windows; sem ele, no fim.
pub fn por_internet(l: &mut Vec<WidgetDock>) {
    if !l.iter().any(|w| w.tipo == "internet") {
        let onde = l.iter().position(|w| w.tipo == "relogio" && w.grupo() == Grupo::Depois).unwrap_or(l.len());
        l.insert(onde, widget("internet", "P", "Depois"));
    }
}
/// O que abre um app da Loja a partir de onde o programa dele está.
/// `...\WindowsApps\Nome_1.2.3_x64__autor\app.exe` vira `shell:AppsFolder\Nome_autor!App`.
pub fn endereco_do_pacote(caminho: &str) -> Option<String> {
    let depois = caminho.to_lowercase().find("\\windowsapps\\")? + "\\windowsapps\\".len();
    let pasta = caminho.get(depois..)?.split('\\').next()?;
    let (nome, autor) = (pasta.split('_').next()?, pasta.rsplit('_').next()?);
    (pasta.matches('_').count() >= 3).then(|| format!("shell:AppsFolder\\{nome}_{autor}!App"))
}
pub fn igual(a: &str, b: &str) -> bool {
    // Comparada milhares de vezes por minuto: sem acento, nem precisa copiar os textos
    a.eq_ignore_ascii_case(b) || !(a.is_ascii() && b.is_ascii()) && a.chars().flat_map(char::to_lowercase).eq(b.chars().flat_map(char::to_lowercase))
}

// ---------------------------------------------------------------- forma de cada estilo

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lado {
    #[default]
    Embaixo,
    Esquerda,
    Direita,
}
impl Lado {
    pub fn em_pe(self) -> bool {
        self != Lado::Embaixo
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Forma {
    pub lado: Lado,
    /// Some sozinho e volta ao encostar o mouse na borda.
    pub oculto: bool,
    pub raio: f32,
    /// Encostado na borda da tela, de ponta a ponta, com as peças a partir do começo.
    pub colado: bool,
    cor: Option<Color>,
    texto_escuro: bool,
}
pub fn forma(estilo: &str, posicao: &str) -> Option<Forma> {
    let f = |oculto, raio, cor: Option<(u32, f32)>, texto_escuro| {
        Some(Forma {
            lado: match posicao {
                "Esquerda" => Lado::Esquerda,
                "Direita" => Lado::Direita,
                _ => Lado::Embaixo,
            },
            oculto,
            raio,
            colado: false,
            cor: cor.map(|c| rgb(c.0).alpha(c.1)),
            texto_escuro,
        })
    };
    match estilo {
        "Mac" => f(false, 22.0, None, false),
        "Minimal" => f(true, 14.0, Some((0xFFFFFF, 0.90)), true),
        "Terminal" => f(true, 0.0, Some((0x000000, 0.95)), false),
        "IlhaTotal" => f(true, 24.0, Some((0x14141C, 0.72)), false),
        "Ubuntu" => f(false, 10.0, Some((0x2C001E, 0.90)), false).map(|f| Forma {
            lado: Lado::Esquerda,
            colado: true,
            raio: 0.0,
            ..f
        }),
        "Zen" => f(true, 16.0, Some((0x101014, 0.60)), false),
        _ => None,
    }
}

/// As cores das barras que têm vidro ou seguem o claro e o escuro. As outras têm as delas em `tarefas::visual`.
pub fn cores_da_barra_de_baixo(b: crate::estilo::Barra, c: &Config, s: Sistema) -> CoresDoDock {
    use crate::estilo::Barra::*;
    let (cor, texto_escuro) = match b {
        Prateleira => (Some(rgb(0xF1F3F8).alpha(0.88)), true),
        Sete => (Some(rgb(0x3E6E9E).alpha(0.55)), false),
        Terminal => (Some(rgb(0x000000)), false),
        Console => (Some(rgb(0x0B132B).alpha(0.90)), false),
        _ => (None, false),
    };
    let f = Forma {
        lado: Lado::Embaixo,
        oculto: false,
        raio: 0.0,
        colado: false,
        cor,
        texto_escuro,
    };
    cores_do_dock(c, s, f)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoresDoDock {
    pub claro: bool,
    pub fundo: Color,
    pub borda: Color,
    pub texto: Color,
    pub sutil: Color,
    pub ladrilho: Color,
    pub destaque: Color,
}
pub fn cores_do_dock(c: &Config, s: Sistema, f: Forma) -> CoresDoDock {
    let destaque = cores(c, s).destaque;
    let grafite = rgb(0x1C1C1E);
    let (claro, fundo, borda, texto, ladrilho) = match (paleta(c), f.cor) {
        (Some(p), _) => (p.1, rgb(p.2).alpha(0.85), destaque.alpha(0.4), rgb(p.4), rgb(p.4).alpha(0.14)),
        // Dock branco no modo escuro ficaria fora do lugar: usa o escuro de sempre
        (None, Some(_)) if f.texto_escuro && !escolher_claro(c, s) => (false, rgb(0x202022).alpha(0.86), destaque.alpha(0.33), Color::WHITE, Color::WHITE.alpha(0.18)),
        (None, Some(cor)) if f.texto_escuro => (true, cor, destaque.alpha(0.33), grafite, Color::BLACK.alpha(0.08)),
        (None, Some(cor)) => (false, cor, destaque.alpha(0.33), Color::WHITE, Color::WHITE.alpha(0.18)),
        (None, None) if escolher_claro(c, s) => (true, rgb(0xF5F5F7).alpha(0.72), Color::BLACK.alpha(0.13), grafite, Color::BLACK.alpha(0.08)),
        (None, None) => (false, rgb(0x202022).alpha(0.62), Color::WHITE.alpha(0.2), Color::WHITE, Color::WHITE.alpha(0.2)),
    };
    let (fundo, borda) = banho(c, s).map_or((fundo, borda), |m| (tom(m, claro).alpha(fundo.a), destaque.alpha(0.4)));
    let fundo = if s.transparencia { fundo } else { fundo.alpha(1.0) };
    CoresDoDock {
        claro,
        fundo,
        borda,
        texto,
        sutil: texto.alpha(0.65),
        ladrilho,
        destaque,
    }
}

/// A aparência de um widget só: o nome no arquivo e o dos menus. Uma cor é guardada como `#RRGGBB`.
pub const VISUAIS: [(&str, &str); 12] = [
    ("", "Igual ao estilo"),
    ("Claro", "Vidro claro"),
    ("Escuro", "Vidro escuro"),
    ("Transparente", "Transparente"),
    ("Destaque", "Cor de destaque"),
    ("#0A64D6", "Azul"),
    ("#0B7A75", "Turquesa"),
    ("#1F8A3B", "Verde"),
    ("#E0A100", "Amarelo"),
    ("#D9541E", "Laranja"),
    ("#D63384", "Rosa"),
    ("#7B3FE4", "Roxo"),
];
/// As cores de um widget com aparência própria: `fundo` é o do vidro, quando ele está solto na tela. Devolve também a
/// cor do ladrilho dentro do dock. `None`: segue o estilo.
pub fn cores_do_widget(c: &CoresDoDock, visual: &str) -> Option<(CoresDoDock, Color)> {
    let (grafite, preto) = (rgb(0x1C1C1E), rgb(0x101014));
    let (claro, fundo, ladrilho) = match visual {
        "" => return None,
        "Claro" => (true, Color::WHITE.alpha(0.62), Color::WHITE.alpha(0.88)),
        "Escuro" => (false, preto.alpha(0.58), preto.alpha(0.82)),
        "Transparente" => (c.claro, c.fundo.alpha(0.08), c.fundo.alpha(0.0)),
        v => {
            let k = if v == "Destaque" { c.destaque } else { cor(v)? };
            (k.contrast(Color::WHITE) < 2.6, k.alpha(0.86), k)
        }
    };
    let propria = visual == "Destaque" || visual.starts_with('#');
    let texto = match visual {
        "Transparente" => c.texto,
        _ if claro => grafite,
        _ => Color::WHITE,
    };
    let novas = CoresDoDock {
        claro,
        fundo,
        borda: texto.alpha(if visual == "Transparente" { 0.12 } else { 0.2 }),
        texto,
        sutil: texto.alpha(0.72),
        ladrilho: texto.alpha(0.16),
        // Um anel azul num fundo azul não se vê
        destaque: if propria { texto } else { c.destaque },
    };
    Some((novas, ladrilho))
}

// ---------------------------------------------------------------- medidas

/// Lado de um ícone e de um widget pequeno.
pub const PECA: f32 = 48.0;
/// Da borda da tela até o fundo do dock.
pub const MARGEM: f32 = 6.0;
/// Espessura do dock e o que o Windows reserva para ele.
pub const ESPESSURA: f32 = 70.0;
pub const RESERVA: f32 = ESPESSURA + MARGEM;
/// Da borda da tela até os pontinhos de "aberto" e até os ícones.
pub const PONTOS: f32 = MARGEM + 6.0;
pub const ICONES: f32 = MARGEM + 15.0;
/// Quanto o ícone cresce embaixo do mouse.
pub const AMPLIAR: f32 = 1.32;

/// A faixa da janela do dock, em unidades dele. `u` anda ao longo da borda da tela e `d` se afasta dela.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Faixa {
    pub lado: Lado,
    pub w: f32,
    pub h: f32,
    /// Onde o dock começa.
    pub inicio: f32,
}
impl Faixa {
    /// Com o dock no meio da borda.
    pub fn nova(lado: Lado, w: f32, h: f32, comprimento: f32) -> Faixa {
        let borda = if lado.em_pe() { h } else { w };
        Faixa {
            lado,
            w,
            h,
            inicio: (borda - comprimento) / 2.0,
        }
    }
    /// Encostado na borda e a partir do começo dela, se couber.
    pub fn colada(self, comprimento: f32) -> Faixa {
        let borda = if self.lado.em_pe() { self.h } else { self.w };
        Faixa {
            inicio: ((borda - comprimento) / 2.0).min(MARGEM),
            ..self
        }
    }
    /// O fundo dele: solto da borda, ou colado nela de ponta a ponta.
    pub fn fundo(&self, comprimento: f32, colado: bool) -> Rect {
        if !colado {
            return self.lugar(0.0, comprimento, MARGEM, ESPESSURA);
        }
        let borda = if self.lado.em_pe() { self.h } else { self.w };
        self.lugar(-self.inicio, borda, 0.0, RESERVA)
    }
    pub fn lugar(&self, u: f32, comprimento: f32, d: f32, espessura: f32) -> Rect {
        let u = self.inicio + u;
        match self.lado {
            Lado::Embaixo => rect(u, self.h - d - espessura, comprimento, espessura),
            Lado::Esquerda => rect(d, u, espessura, comprimento),
            Lado::Direita => rect(self.w - d - espessura, u, espessura, comprimento),
        }
    }
    /// Onde um ponto da janela cai: ao longo do dock e distância da borda da tela.
    pub fn ponto(&self, x: f32, y: f32) -> (f32, f32) {
        match self.lado {
            Lado::Embaixo => (x - self.inicio, self.h - y),
            Lado::Esquerda => (y - self.inicio, x),
            Lado::Direita => (y - self.inicio, self.w - x),
        }
    }
}
/// O nome no arquivo, o nome nos menus e quanto o dock inteiro cresce ou encolhe.
pub const TAMANHOS: [(&str, &str, f32); 4] = [
    ("Mini", "Mini", 0.62),
    ("Pequeno", "Pequeno", 0.8),
    ("Normal", "Normal", 1.0),
    ("Grande", "Grande", 1.18),
];
impl Dados {
    pub fn fator(&self) -> f32 {
        TAMANHOS.iter().find(|t| t.0 == self.dock_tamanho).map_or(1.0, |t| t.2)
    }
}
/// Diminui o dock inteiro quando ele não cabe na borda da tela.
pub fn encolher(borda: f32, comprimento: f32) -> f32 {
    ((borda - 16.0) / comprimento.max(1.0)).clamp(0.4, 1.0)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Peca {
    Widget(usize),
    Separador,
    Iniciar,
    /// Os programas minimizados perto do relógio.
    Bandeja,
    Fixado(usize),
    /// Programa aberto que não está fixado, e app da Loja (cada janela é uma peça).
    Aberto(usize),
    Loja(usize),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Vaga {
    pub peca: Peca,
    /// Começo e tamanho ao longo do dock, contando do começo dele.
    pub inicio: f32,
    pub tamanho: f32,
}
impl Vaga {
    pub fn meio(&self) -> f32 {
        self.inicio + self.tamanho / 2.0
    }
}

pub fn largura_do_widget(tamanho: &str, em_pe: bool) -> f32 {
    match tamanho {
        _ if em_pe => PECA,
        "P" => PECA,
        "G" => 196.0,
        _ => 116.0,
    }
}

/// Solto na tela, este widget pode ser um bloco grande, com um desenho só dele?
pub fn tem_bloco(tipo: &str) -> bool {
    matches!(tipo, "tocando" | "sistema" | "mundo" | "clima" | "calendario" | "relogio")
}
/// Largura e altura do desenho. Solto na tela, o de fotos é grande; no dock todos têm a mesma altura.
pub fn medidas_do_widget(tipo: &str, tamanho: &str, em_pe: bool, solto: bool) -> (f32, f32) {
    match (tipo, tamanho) {
        ("tocando", "X") if solto => (316.0, 116.0),
        ("sistema", "X") if solto => (96.0, 236.0),
        ("mundo", "X") if solto => (316.0, 112.0),
        ("clima", "X") if solto => (316.0, 132.0),
        ("calendario", "X") if solto => (236.0, 236.0),
        ("relogio", "X") if solto => (236.0, 112.0),
        ("fotos", "P") if solto => (132.0, 132.0),
        ("fotos", "G") if solto => (384.0, 256.0),
        ("fotos", _) if solto => (240.0, 160.0),
        _ => (largura_do_widget(tamanho, em_pe), PECA),
    }
}

/// Widgets à esquerda, apps no meio, widgets à direita. Devolve também o comprimento do dock. `sumidos`: os tipos dos
/// widgets que agora não têm o que mostrar.
pub fn dispor(d: &Dados, abertos: usize, loja: usize, em_pe: bool, sumidos: &[String]) -> (Vec<Vaga>, f32) {
    let conhecidos = |grupo: Grupo| {
        let lista = d.dock_widgets.iter().enumerate();
        lista
            .filter(move |(_, w)| w.grupo() == grupo && nome_do_widget(&w.tipo).is_some() && !sumidos.contains(&w.tipo))
            .map(|(i, _)| Peca::Widget(i))
    };
    let mut pecas: Vec<Peca> = conhecidos(Grupo::Antes).collect();
    if !pecas.is_empty() {
        pecas.push(Peca::Separador);
    }
    pecas.extend([Peca::Iniciar, Peca::Separador]);
    pecas.extend((0..d.dock_fixados.len()).map(Peca::Fixado));
    if abertos + loja > 0 {
        pecas.push(Peca::Separador);
    }
    pecas.extend((0..abertos).map(Peca::Aberto));
    pecas.extend((0..loja).map(Peca::Loja));
    let depois: Vec<Peca> = conhecidos(Grupo::Depois).collect();
    if !depois.is_empty() {
        pecas.push(Peca::Separador);
        pecas.extend(depois);
    }
    if !d.dock_sem_bandeja {
        if !matches!(pecas.last(), Some(Peca::Widget(_) | Peca::Separador)) {
            pecas.push(Peca::Separador);
        }
        pecas.push(Peca::Bandeja);
    }

    let mut u = 11.0;
    let vagas = pecas
        .into_iter()
        .map(|peca| {
            let (tamanho, folga) = match &peca {
                Peca::Separador => (1.0, 6.0),
                Peca::Widget(i) => (largura_do_widget(&d.dock_widgets[*i].tamanho, em_pe), 3.0),
                _ => (PECA, 3.0),
            };
            let v = Vaga {
                peca,
                inicio: u + folga,
                tamanho,
            };
            u += tamanho + folga * 2.0;
            v
        })
        .collect();
    (vagas, u + 11.0)
}

/// Em que posição o que está em `ponto` cai entre estas vagas.
pub fn posicao_em<'a>(vagas: impl Iterator<Item = &'a Vaga>, ponto: f32) -> usize {
    vagas.filter(|v| v.meio() < ponto).count()
}

/// Onde um widget arrastado cai: de que lado dos apps e em que posição entre os widgets daquele lado.
pub fn destino_do_widget(vagas: &[Vaga], d: &Dados, arrastado: usize, ponto: f32) -> (Grupo, usize) {
    let e_app = |v: &&Vaga| !matches!(v.peca, Peca::Widget(_) | Peca::Separador);
    let inicio = vagas.iter().find(e_app).map_or(0.0, |v| v.inicio);
    let fim = vagas.iter().rev().find(e_app).map_or(0.0, |v| v.inicio + v.tamanho);
    let grupo = if ponto < (inicio + fim) / 2.0 { Grupo::Antes } else { Grupo::Depois };
    let outros = vagas
        .iter()
        .filter(|v| matches!(v.peca, Peca::Widget(i) if i != arrastado && d.dock_widgets[i].grupo() == grupo));
    (grupo, posicao_em(outros, ponto))
}

pub fn mover<T>(lista: &mut Vec<T>, de: usize, para: usize) {
    if de < lista.len() {
        let x = lista.remove(de);
        lista.insert(para.min(lista.len()), x);
    }
}
/// `posicao` conta só os widgets daquele lado que estão à vista; aqui ela vira o lugar na lista inteira.
pub fn soltar_widget(lista: &mut Vec<WidgetDock>, de: usize, grupo: Grupo, posicao: usize, sumidos: &[String]) {
    if de >= lista.len() {
        return;
    }
    let mut w = lista.remove(de);
    w.lado = grupo.nome().into();
    let onde = lista
        .iter()
        .enumerate()
        .filter(|(_, o)| o.grupo() == grupo && !sumidos.contains(&o.tipo))
        .nth(posicao)
        .map_or(lista.len(), |(i, _)| i);
    lista.insert(onde, w);
}
/// O vizinho do mesmo lado, para "Mover para antes" e "Mover para depois".
pub fn vizinho(lista: &[WidgetDock], i: usize, frente: bool) -> Option<usize> {
    let mesmo = |j: &usize| lista[*j].grupo() == lista[i].grupo();
    if frente {
        (i + 1..lista.len()).find(mesmo)
    } else {
        (0..i).rev().find(mesmo)
    }
}

/// Tamanho de cada janela na prévia que abre em cima do dock, e as medidas do painel dela.
pub const PREVIA: (f32, f32) = (208.0, 150.0);
pub const TITULO_DA_PREVIA: f32 = 28.0;
/// A faixa do volume, embaixo das janelas, quando o programa está usando o som.
pub const SOM_DA_PREVIA: f32 = 36.0;
/// O botão que silencia e a trilha, num painel deste tamanho.
pub fn som_da_previa((w, h): (f32, f32)) -> (Rect, Rect) {
    let y = h - SOM_DA_PREVIA;
    (rect(10.0, y, 28.0, 28.0), rect(46.0, y + 11.5, w - 46.0 - 52.0, 5.0))
}
/// O painel e o lugar de cada janela dentro dele, uma ao lado da outra (ou embaixo, com o dock em pé).
/// `cabe`: quanto há de tela nesse sentido; as que não couberem ficam de fora.
pub fn previas(quantas: usize, em_pe: bool, cabe: f32) -> ((f32, f32), Vec<Rect>) {
    const FOLGA: f32 = 8.0;
    let (w, h) = PREVIA;
    let passo = if em_pe { h } else { w } + FOLGA;
    let n = quantas.min(((cabe - FOLGA) / passo).max(1.0) as usize).max(1);
    let lugar = |i: usize| {
        let u = FOLGA + i as f32 * passo;
        if em_pe {
            rect(FOLGA, u, w, h)
        } else {
            rect(u, FOLGA, w, h)
        }
    };
    let longo = FOLGA + n as f32 * passo;
    let painel = if em_pe { (w + 2.0 * FOLGA, longo) } else { (longo, h + 2.0 * FOLGA) };
    (painel, (0..n).map(lugar).collect())
}

/// Os widgets que existem, com o nome que aparece na dica.
pub fn nome_do_widget(tipo: &str) -> Option<&'static str> {
    Some(match tipo {
        "relogio" => "Relógio digital",
        "analogico" => "Relógio de ponteiros",
        "data" => "Data",
        "mundo" => "Relógio mundial",
        "pomodoro" => "Pomodoro",
        "cronometro" => "Cronômetro",
        "tarefas" => "Tarefas",
        "notas" => "Notas",
        "calendario" => "Calendário",
        "tempo" => "Tempo de tela",
        "cpu" => "Processador",
        "ram" => "Memória",
        "sistema" => "Sistema",
        "rede" => "Velocidade da rede",
        "internet" => "Internet",
        "bateria" => "Bateria",
        "escuro" => "Modo escuro",
        "desempenho" => "Alto desempenho",
        "leve" => "Modo leve",
        "busca" => "Pesquisar",
        "downloads" => "Downloads",
        "capturas" => "Capturas de tela",
        "lixeira" => "Lixeira",
        "tocando" => "Tocando agora",
        "volume" => "Volume",
        "fotos" => "Fotos",
        "clima" => "Clima",
        "gratis" => "Jogos grátis",
        "ar" => "Ar-condicionado",
        t if crate::minimizados::de_endereco(t).is_some() => "Programa",
        _ => return None,
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn dados() -> Dados {
        Dados {
            dock_fixados: ["a", "b", "c"]
                .map(|c| ItemDock {
                    caminho: c.into(),
                    ..Default::default()
                })
                .to_vec(),
            dock_widgets: vec![
                widget("tocando", "G", "Antes"),
                widget("cpu", "P", "Depois"),
                widget("inventado", "P", "Depois"),
                widget("relogio", "M", "Depois"),
            ],
            ..Default::default()
        }
    }
    #[test]
    fn mesmo_caminho() {
        assert!(igual(r"C:\Ação\É.exe", r"c:\AÇÃO\é.EXE") && igual("A", "a"));
        assert!(!igual("a", "ab") && !igual("ação", "acao") && !igual("x.exe", "y.exe"));
    }
    #[test]
    fn pastas_do_dock() {
        let nomes = |d: &Dados| {
            let um = |f: &ItemDock| {
                if f.e_pasta() {
                    format!("[{}]", f.itens.iter().map(|i| i.caminho.as_str()).collect::<String>())
                } else {
                    f.caminho.clone()
                }
            };
            d.dock_fixados.iter().map(um).collect::<Vec<_>>().join(" ")
        };
        let mut d = dados();
        d.juntar(2, 0);
        assert_eq!(nomes(&d), "[ac] b");
        d.juntar(1, 0);
        assert_eq!((nomes(&d).as_str(), d.fixados_soltos().len()), ("[acb]", 3));
        assert!(d.no_iniciar().is_empty(), "a pasta não vai para o Iniciar");
        d.juntar(0, 0);
        let c = d.dock_fixados[0].itens[1].clone();
        d.tirar_da_pasta("pasta:1", &c);
        assert_eq!(nomes(&d), "[ab] c");
        let mut e = d.clone();
        e.desafixar("A", None);
        assert_eq!(nomes(&e), "b c", "com um só, a pasta se desfaz");
        e.juntar(0, 1);
        assert_eq!(nomes(&e), "[cb]");
        d.juntar(0, 1);
        assert_eq!(nomes(&d), "[ab] c", "pasta não entra em nada");
        d.desfazer_pasta("pasta:1");
        assert_eq!(nomes(&d), "a b c");
        // Vai e volta do arquivo
        d.juntar(0, 1);
        let j = serde_json::to_string(&d).unwrap();
        assert_eq!(Dados::ler(&j).unwrap().dock_fixados, d.dock_fixados);
        let item = |n: &str| ItemDock {
            nome: n.into(),
            ..Default::default()
        };
        let p = ItemDock {
            caminho: "pasta:9".into(),
            itens: vec![item("X"), item("Y"), item("Z")],
            ..Default::default()
        };
        assert_eq!((p.como_se_chama().as_str(), item("X").como_se_chama().as_str()), ("X, Y e mais 1", "X"));
    }
    #[test]
    fn vagas_em_ordem_e_sem_encostar() {
        for em_pe in [false, true] {
            let (v, total) = dispor(&dados(), 2, 1, em_pe, &[]);
            assert!(v.windows(2).all(|p| p[0].inicio + p[0].tamanho < p[1].inicio));
            let fim = v.last().unwrap();
            assert_eq!(fim.inicio + fim.tamanho + 3.0 + 11.0, total);
            assert_eq!(v[0].peca, Peca::Widget(0));
            assert_eq!(v.iter().filter(|x| x.peca == Peca::Separador).count(), 4);
            assert!(!v.iter().any(|x| x.peca == Peca::Widget(2)), "widget desconhecido não ocupa lugar");
        }
    }
    #[test]
    fn app_da_loja() {
        let c = r"C:\Program Files\WindowsApps\5319275A.WhatsAppDesktop_2.2584.3.0_x64__cv1g1gvanyjgm\WhatsApp.Root.exe";
        assert_eq!(endereco_do_pacote(c).as_deref(), Some(r"shell:AppsFolder\5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"));
        assert!(endereco_do_pacote(r"C:\Windows\explorer.exe").is_none() && endereco_do_pacote(r"C:\Program Files\WindowsApps\x\a.exe").is_none());
    }
    #[test]
    fn dock_so_com_o_essencial() {
        let (v, _) = dispor(&Dados::default(), 0, 0, false, &[]);
        assert_eq!(v.iter().map(|x| x.peca.clone()).collect::<Vec<_>>(), [Peca::Iniciar, Peca::Separador, Peca::Bandeja]);
    }
    #[test]
    fn soltar_app_no_meio_dos_outros() {
        let (v, _) = dispor(&dados(), 0, 0, false, &[]);
        let outros = || v.iter().filter(|x| matches!(x.peca, Peca::Fixado(i) if i != 0));
        let meio = |i| v.iter().find(|x| x.peca == Peca::Fixado(i)).unwrap().meio();
        assert_eq!(posicao_em(outros(), meio(0)), 0);
        assert_eq!(posicao_em(outros(), meio(1) + 1.0), 1);
        assert_eq!(posicao_em(outros(), 9999.0), 2);
        let mut l = vec!['a', 'b', 'c'];
        mover(&mut l, 0, 2);
        assert_eq!(l, ['b', 'c', 'a']);
        mover(&mut l, 2, 0);
        assert_eq!(l, ['a', 'b', 'c']);
        mover(&mut l, 9, 0);
        assert_eq!(l.len(), 3);
    }
    #[test]
    fn widget_troca_de_lado_e_de_ordem() {
        let d = dados();
        let (v, total) = dispor(&d, 0, 0, false, &[]);
        assert_eq!(destino_do_widget(&v, &d, 1, 0.0), (Grupo::Antes, 0));
        assert_eq!(destino_do_widget(&v, &d, 0, total), (Grupo::Depois, 2));
        let tipos = |l: &[WidgetDock]| l.iter().map(|w| w.tipo.clone() + &w.lado[..1]).collect::<Vec<_>>();
        let mut l = d.dock_widgets.clone();
        l.remove(2);
        soltar_widget(&mut l, 1, Grupo::Antes, 0, &[]);
        assert_eq!(tipos(&l), ["cpuA", "tocandoA", "relogioD"]);
        soltar_widget(&mut l, 1, Grupo::Depois, 1, &[]);
        assert_eq!(tipos(&l), ["cpuA", "relogioD", "tocandoD"]);
        assert_eq!((vizinho(&l, 0, true), vizinho(&l, 1, true), vizinho(&l, 2, false)), (None, Some(2), Some(1)));
    }
    #[test]
    fn widget_solto_se_encaixa_so_perto() {
        let tela = (0, 0, 1920, 1080);
        let e = |x, y, outros: &[Lugar]| encaixar((x, y, 138, 70), [tela, (0, 0, 1920, 1004)], outros, 22, 6);
        assert_eq!(e(700, 400, &[]), (700, 400), "no meio da tela, onde foi solto");
        assert_eq!(e(15, 20, &[]), (6, 6));
        assert_eq!(e(1770, 1000, &[]), (1920 - 6 - 138, 1080 - 6 - 70));
        assert_eq!(e(700, 935, &[]), (700, 1004 - 6 - 70), "em cima da barra");
        assert_eq!(e(-500, 3000, &[]), (0, 1010), "não sai da tela");
        // Do lado de outro: encosta com a folga e alinha
        assert_eq!(e(450, 408, &[(300, 400, 138, 70)]), (444, 400));
        assert_eq!(e(450, 700, &[(300, 400, 138, 70)]), (450, 700), "longe do outro, não puxa");
        // Outro monitor, à esquerda
        assert_eq!(encaixar((-1910, 10, 70, 70), [(-1920, 0, 0, 1080); 2], &[], 22, 6), (-1914, 6));
    }
    #[test]
    fn internet_entra_uma_vez_antes_do_relogio() {
        let mut l = widgets_iniciais();
        por_internet(&mut l);
        por_internet(&mut l);
        assert_eq!(
            l.iter().map(|w| w.tipo.as_str()).collect::<Vec<_>>(),
            ["tocando", "cpu", "ram", "internet", "relogio"]
        );
        let mut l = vec![];
        por_internet(&mut l);
        assert_eq!(l.len(), 1);
    }
    #[test]
    fn iniciar_tem_a_propria_lista() {
        let mut d = dados();
        let item = |c: &str| ItemDock {
            caminho: c.into(),
            ..Default::default()
        };
        let caminhos = |d: &Dados| d.no_iniciar().into_iter().map(|f| f.caminho).collect::<Vec<_>>();
        d.dock_fixados = vec![item("a"), item("b")];
        assert_eq!(caminhos(&d), ["a", "b"], "antes de separar, o que já aparecia");
        d.fixar_no_iniciar(item("c"), true);
        assert_eq!((caminhos(&d), d.dock_fixados.len()), (vec!["a".into(), "b".into(), "c".into()], 2));
        d.fixar_no_iniciar(item("A"), false);
        d.dock_fixados.push(item("d"));
        assert_eq!(caminhos(&d), ["b", "c"], "tirar de um não tira do outro");
        d.fixar_no_iniciar(item("b"), false);
        d.fixar_no_iniciar(item("c"), false);
        assert!(caminhos(&d).is_empty(), "vazio continua vazio");
        assert_eq!(nome_para_fixar("eldenring.exe (D:)", r"D:\Jogos\eldenring.exe"), "eldenring");
        assert_eq!(nome_para_fixar("Notas (casa)", r"C:\Notas (casa)"), "Notas (casa)");
    }
    #[test]
    fn solto_sai_do_dock() {
        let mut d = dados();
        d.dock_widgets[3].lado = Grupo::Solto.nome().into();
        let (v, _) = dispor(&d, 0, 0, false, &[]);
        assert!(!v.iter().any(|x| x.peca == Peca::Widget(3)) && d.dock_widgets[3].solto());
        assert_eq!(vizinho(&d.dock_widgets, 1, true), Some(2));
    }
    #[test]
    fn gravar_nao_perde_o_resto() {
        let (json, d) = mudar(
            r#"{"Ativada":false,"Aparencia":{"Modo":"Claro"},"DockFixados":[{"Nome":"x","Caminho":"C:\\x.exe"}],"DockPosicao":"Direita"}"#,
            |d| {
                d.dock_fixados.push(ItemDock {
                    caminho: "b".into(),
                    ..Default::default()
                })
            },
        )
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!((v["Ativada"].as_bool(), v["Aparencia"]["Modo"].as_str()), (Some(false), Some("Claro")));
        assert_eq!(
            (v["DockFixados"][0]["Caminho"].as_str(), v["DockPosicao"].as_str()),
            (Some("C:\\x.exe"), Some("Direita"))
        );
        assert_eq!((d.dock_fixados.len(), v["DockFixados"].as_array().unwrap().len()), (2, 2));
        assert!(mudar("{\"Ativ", |_| ()).is_none(), "arquivo pela metade não é regravado");
    }
    #[test]
    fn faixa_nos_tres_lados() {
        for (lado, w, h) in [(Lado::Embaixo, 1000.0, 140.0), (Lado::Esquerda, 380.0, 1000.0), (Lado::Direita, 380.0, 1000.0)] {
            let f = Faixa::nova(lado, w, h, 600.0);
            assert_eq!(f.inicio, 200.0);
            let r = f.lugar(10.0, 48.0, ICONES, 48.0);
            let (u, d) = f.ponto(r.cx(), r.cy());
            assert_eq!((u, d), (34.0, ICONES + 24.0));
        }
        assert_eq!((encolher(1920.0, 600.0), encolher(516.0, 1000.0)), (1.0, 0.5));
    }
    #[test]
    fn previas_cabem_no_painel() {
        for em_pe in [false, true] {
            let ((w, h), l) = previas(20, em_pe, 900.0);
            assert!(l.len() >= 4 && l.len() < 20);
            assert!(l.iter().all(|r| r.right() + 8.0 <= w + 0.1 && r.bottom() + 8.0 <= h + 0.1));
            assert!(if em_pe { h } else { w } <= 900.0);
        }
    }
    #[test]
    fn pilha_de_widgets() {
        let mut l = vec![widget("cpu", "P", "Depois"), widget("ram", "P", "Depois"), widget("clima", "M", "Solto")];
        empilhar(&mut l, 1, 0);
        assert_eq!((l.len(), l[0].tipo.as_str(), l[0].raiz(), l[0].na_pilha()), (2, "ram", "cpu", (1, 2)));
        empilhar(&mut l, 0, 1);
        assert_eq!((l.len(), l[0].tipo.as_str(), l[0].outros.len(), l[0].solto()), (1, "ram", 2, true));
        let (mut vistos, raiz) = (vec![], l[0].raiz().to_string());
        for _ in 0..3 {
            l[0].girar(true);
            vistos.push(l[0].na_pilha().0);
            assert_eq!(l[0].raiz(), raiz);
        }
        vistos.sort();
        assert_eq!((vistos, l[0].tipo.as_str()), (vec![0, 1, 2], "ram"), "dá a volta inteira");
        l[0].girar(true);
        l[0].girar(false);
        assert_eq!(l[0].tipo, "ram");
        separar(&mut l, 0);
        assert_eq!((l.len(), l[1].tipo.as_str(), l[0].outros.len()), (2, "ram", 1));
        separar(&mut l, 1);
        assert_eq!(l.len(), 2, "sozinho não tem o que separar");
        l.push(widget("app:C:\\a.exe|1", "P", "Depois"));
        empilhar(&mut l, 2, 0);
        empilhar(&mut l, 0, 0);
        empilhar(&mut l, 0, 9);
        assert_eq!(l.len(), 3, "programa não entra em pilha");
    }
    #[test]
    fn widget_com_cor_propria_continua_legivel() {
        let s = Sistema {
            claro: false,
            destaque: None,
            transparencia: true,
            musica: None,
        };
        let c = cores_do_dock(&Config::default(), s, forma("Mac", "").unwrap());
        for (v, nome) in VISUAIS.iter().filter(|v| !matches!(v.0, "" | "Transparente")) {
            let (n, ladrilho) = cores_do_widget(&c, v).unwrap();
            assert!(n.texto.contrast(ladrilho.alpha(1.0)) >= 3.0, "{nome}: {}", n.texto.contrast(ladrilho));
        }
        assert!(cores_do_widget(&c, "").is_none() && cores_do_widget(&c, "#xyz").is_none());
    }
    #[test]
    fn dock_branco_acompanha_o_modo_escuro() {
        let f = forma("Minimal", "").unwrap();
        let s = |claro| Sistema {
            claro,
            destaque: None,
            transparencia: true,
            musica: None,
        };
        assert!(cores_do_dock(&Config::default(), s(true), f).claro);
        assert!(!cores_do_dock(&Config::default(), s(false), f).claro);
    }
    #[test]
    fn formas() {
        assert_eq!(forma("Ubuntu", "Direita").unwrap().lado, Lado::Esquerda);
        assert_eq!(forma("Mac", "Direita").unwrap().lado, Lado::Direita);
        assert!(forma("Zen", "").unwrap().oculto && forma("Padrao", "").is_none() && forma("Sete", "").is_none());
    }
}
