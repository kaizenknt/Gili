//! O desenho das peças do dock. Cada uma só é pintada de novo quando o que ela mostra muda.
use nucleo::avisos::{Andamento, Selo};
use nucleo::dock::{CoresDoDock, PECA};
use nucleo::painel::{dia_da_semana, dias_do_mes};
use nucleo::texto::mes_e_ano;
use nucleo::widgets::{Bloco, Botao, Figura, Linha, Quadro};
use smooth_compose::{Align, Bitmap, Painter, TextStyle};
use smooth_shapes::color::{rgb, Color};
use smooth_shapes::{rect, Rect};
use std::rc::Rc;

pub fn estilo(l: &Linha, align: Align, color: Color) -> TextStyle {
    TextStyle {
        size: l.tamanho,
        weight: if l.forte { 600 } else { 400 },
        align,
        color,
        wrap: false,
    }
}

pub fn iniciar(p: &Painter, c: &CoresDoDock) {
    p.fill(rect(0.0, 0.0, PECA, PECA), 12.0, c.ladrilho);
    for (x, y) in [(15.5, 15.5), (25.0, 15.5), (15.5, 25.0), (25.0, 25.0)] {
        p.fill(rect(x, y, 7.5, 7.5), 2.0, c.texto);
    }
}
pub fn bandeja(p: &Painter, c: &CoresDoDock) {
    let r = rect(6.0, 6.0, PECA - 12.0, PECA - 12.0);
    p.fill(r, 10.0, c.ladrilho);
    p.icon('\u{E70E}', r, 14.0, c.texto);
}
/// `vidro`: o ícone é um desenho de uma cor só, num ladrilho.
pub fn app(p: &Painter, c: &CoresDoDock, icone: Option<&Bitmap>, glifo: char, vidro: bool) {
    let r = rect(2.0, 2.0, 44.0, 44.0);
    match icone {
        Some(b) if vidro => {
            p.fill(r, 12.0, c.ladrilho);
            p.stroke(r, 12.0, 1.0, c.texto.alpha(0.16));
            p.image_fit(b, r.inset(8.5, 8.5), 1.0);
        }
        Some(b) => p.image_fit(b, r, 1.0),
        None => {
            p.fill(r, 11.0, c.ladrilho);
            p.icon(glifo, r, 22.0, c.texto);
        }
    }
}
/// Uma pasta: os quatro primeiros apps dela, pequenos, num ladrilho. `None`: o ícone ainda não chegou.
pub fn pasta(p: &Painter, c: &CoresDoDock, itens: &[(Option<Rc<Bitmap>>, char)], recebendo: bool) {
    let r = rect(2.0, 2.0, 44.0, 44.0);
    p.fill(r, 12.0, c.ladrilho);
    if recebendo {
        p.stroke(r, 12.0, 2.0, c.destaque);
    }
    for (i, (icone, glifo)) in itens.iter().enumerate().take(4) {
        let q = rect(r.x + 5.0 + (i % 2) as f32 * 18.0, r.y + 5.0 + (i / 2) as f32 * 18.0, 16.0, 16.0);
        match icone {
            Some(b) => p.image_fit(b, q, 1.0),
            None => p.icon(*glifo, q, 12.0, c.texto),
        }
    }
}
/// Os avisos por ler, no canto de cima do ícone. `desenho`: o que o próprio programa mandou.
pub fn selo(p: &Painter, s: Selo, desenho: Option<&Bitmap>) {
    let vermelho = rgb(0xFF3B30);
    if let (Selo::Desenho(_), Some(d)) = (s, desenho) {
        return p.image_fit(d, rect(PECA - 21.0, 0.0, 21.0, 21.0), 1.0);
    }
    let Some(texto) = s.texto() else {
        if s != Selo::Nenhum {
            p.circle(PECA - 7.0, 7.0, 5.5, vermelho);
        }
        return;
    };
    let w = (p.measure(&texto, 11.0, 600).ceil() + 9.0).max(18.0);
    let r = rect(PECA - w, 0.0, w, 18.0);
    p.fill(r, 9.0, vermelho);
    let estilo = TextStyle {
        size: 11.0,
        weight: 600,
        align: Align::Center,
        color: Color::WHITE,
        wrap: false,
    };
    p.text(&texto, r, estilo);
}
/// Quanto falta, numa barrinha embaixo do ícone.
pub fn andamento(p: &Painter, c: &CoresDoDock, a: Andamento) {
    let r = rect(5.0, PECA - 9.0, PECA - 10.0, 6.0);
    p.fill(r, 3.0, Color::BLACK.alpha(0.55));
    let dentro = r.inset(1.0, 1.0);
    let cheio = (dentro.w * a.parte as f32 / 100.0).max(dentro.h);
    p.fill(rect(dentro.x, dentro.y, cheio, dentro.h), 2.0, if a.parado { rgb(0xFFB020) } else { c.destaque });
}
/// Um ponto por janela aberta, até três; em âmbar quando uma delas está chamando.
pub fn pontos(p: &Painter, c: &CoresDoDock, quantas: usize, chamando: bool, em_pe: bool) {
    let n = quantas.min(3);
    let cor = if chamando { rgb(0xFFB020) } else { c.texto };
    let raio = if chamando { 2.6 } else { 2.0 };
    for i in 0..n {
        let u = PECA / 2.0 + (i as f32 - (n as f32 - 1.0) / 2.0) * 6.0;
        let (x, y) = if em_pe { (3.0, u) } else { (u, 3.0) };
        p.circle(x, y, raio, cor);
    }
}
pub fn etiqueta(p: &Painter, c: &CoresDoDock, texto: &str) {
    let a = p.area();
    p.fill(a, 8.0, if c.claro { rgb(0xFAFAFC) } else { rgb(0x26262A) });
    p.stroke(a, 8.0, 1.0, if c.claro { Color::BLACK.alpha(0.12) } else { Color::WHITE.alpha(0.14) });
    let cor = if c.claro { rgb(0x1C1C1E) } else { Color::WHITE };
    p.text(
        texto,
        a.inset(8.0, 0.0),
        TextStyle {
            size: 12.5,
            weight: 500,
            align: Align::Center,
            color: cor,
            wrap: false,
        },
    );
}

/// O mesmo céu do painel da ilha, em miniatura: as cores da hora, e o sol ou a lua no caminho deles, no canto de cima.
fn ceu(p: &Painter, a: Rect, minuto: u32, sol: (u32, u32)) {
    let (topo, base) = nucleo::ceu::cores(minuto, sol);
    p.fill_gradient(a, 12.0, &[(0.0, topo), (1.0, base)], false);
    let (dia, parte) = nucleo::ceu::astro(minuto, sol);
    let cabe = a.w > PECA + 0.5;
    // Longe das letras: o canto de cima à direita, ou as beiradas no pequeno
    let (x0, x1) = (a.right() - 40.0, a.right() - 12.0);
    if !dia {
        let estrelas = if cabe {
            [(x0 - 6.0, 9.0, 0.8), (x0 + 11.0, 23.0, 0.6), (x1 - 4.0, 8.0, 0.7), (x1 + 5.0, 20.0, 0.8)]
        } else {
            [(7.0, 10.0, 0.7), (40.0, 8.0, 0.8), (42.0, 27.0, 0.6), (6.0, 30.0, 0.6)]
        };
        for (x, y, r) in estrelas {
            p.circle(x, y, r, Color::WHITE.alpha(0.7));
        }
    }
    if !cabe {
        return;
    }
    let em = |t: f32| (x0 + (x1 - x0) * t, 22.0 - 11.0 * 4.0 * t * (1.0 - t));
    for i in 0..=8 {
        let (x, y) = em(i as f32 / 8.0);
        p.circle(x, y, 0.7, Color::WHITE.alpha(0.35));
    }
    let (x, y) = em(parte);
    if dia {
        p.circle(x, y, 8.0, rgb(0xFFE08A).alpha(0.2));
        p.circle(x, y, 4.5, rgb(0xFFD15C));
    } else {
        p.circle(x, y, 6.5, Color::WHITE.alpha(0.12));
        p.circle(x, y, 4.0, rgb(0xE9ECF5));
    }
}
/// `sobre`: o botão embaixo do mouse.
/// `imagem`: a do programa, nos que mostram um.
/// `ladrilho`: a cor dele, se não é a do estilo. `pilha`: qual está à mostra, e de quantos.
pub fn widget(p: &mut Painter, c: &CoresDoDock, q: &Quadro, sobre: Option<Botao>, imagem: Option<&Bitmap>, ladrilho: Option<Color>, pilha: (usize, usize)) {
    let area = p.area();
    let pequeno = area.w <= PECA + 0.5;
    if let (Figura::Foto(_), Some(b)) = (&q.figura, imagem) {
        p.image(b, area, 12.0, 1.0);
        return marcas(p, pilha, Color::WHITE);
    }
    match q.ceu {
        Some((minuto, sol)) => ceu(p, area, minuto, sol),
        None => p.fill(
            area,
            if q.bloco.is_some() { 16.0 } else { 12.0 },
            if q.aceso { c.destaque } else { ladrilho.unwrap_or(c.ladrilho) },
        ),
    }
    let no_escuro = q.aceso || q.ceu.is_some();
    let texto = if no_escuro { Color::WHITE } else { c.texto };
    let cor = |l: &Linha| match (l.apagada, no_escuro) {
        (false, _) => texto,
        (true, false) => c.sutil,
        (true, true) => Color::WHITE.alpha(0.8),
    };
    if let Some(b) = &q.bloco {
        bloco(p, c, b, texto, if no_escuro { Color::WHITE.alpha(0.78) } else { c.sutil });
        botoes(p, c, q, sobre, texto);
        return marcas(p, pilha, texto);
    }
    p.clip(area.inset(2.0, 0.0));

    for (i, coluna) in q.colunas.iter().enumerate() {
        let w = area.w / q.colunas.len() as f32;
        linhas(p, coluna, rect(i as f32 * w, 0.0, w, area.h), Align::Center, &cor);
    }
    let (fw, fh) = match &q.figura {
        Figura::Nenhuma | Figura::Foto(_) => (0.0, 0.0),
        Figura::Icone(_, t) | Figura::Imagem(t, _) => (*t, *t),
        Figura::Anel(_, _, lado) | Figura::AnelComIcone(_, _, lado) => (*lado, *lado),
        Figura::Ponteiros(..) => (40.0, 40.0),
        Figura::Texto(l) => (p.measure(&l.texto, l.tamanho, 600).ceil(), altura(l)),
    };
    let fim = q.botoes.first().map_or(area.w - 8.0, |b| b.2.x - 4.0);
    let inicio = q.disco.map_or(12.0, |d| d.onde.right() + 7.0); // o disco é uma peça à parte
    if fw == 0.0 {
        let (r, align) = if q.botoes.is_empty() && q.disco.is_none() {
            (area.inset(4.0, 0.0), Align::Center)
        } else {
            (rect(inicio, 0.0, fim - inicio, area.h), Align::Left)
        };
        linhas(p, &q.linhas, r, align, &cor);
    } else if pequeno {
        let folga = if q.linhas.is_empty() { 0.0 } else { 1.0 };
        let y = (area.h - fh - folga - q.linhas.iter().map(altura).sum::<f32>()) / 2.0;
        figura(p, c, (&q.figura, imagem), rect((area.w - fw) / 2.0, y, fw, fh), texto);
        let embaixo = y + fh + folga;
        let h = q.linhas.iter().map(altura).sum();
        linhas(p, &q.linhas, rect(0.0, embaixo, area.w, h), Align::Center, &cor);
    } else {
        figura(p, c, (&q.figura, imagem), rect(10.0, (area.h - fh) / 2.0, fw, fh), texto);
        let x = 10.0 + fw + 8.0;
        linhas(p, &q.linhas, rect(x, 0.0, fim - x, area.h), Align::Left, &cor);
    }
    botoes(p, c, q, sobre, texto);
    p.unclip();
    marcas(p, pilha, texto);
}
fn botoes(p: &Painter, c: &CoresDoDock, q: &Quadro, sobre: Option<Botao>, texto: Color) {
    for (b, glifo, r) in &q.botoes {
        if sobre == Some(*b) {
            p.fill(*r, r.w / 2.0, c.ladrilho);
        }
        p.icon(*glifo, *r, r.w * 0.5, texto);
    }
}
/// Os widgets grandes, cada um com o desenho dele.
fn bloco(p: &Painter, c: &CoresDoDock, b: &Bloco, texto: Color, sutil: Color) {
    let a = p.area();
    let t = |size, weight, align, color| TextStyle {
        size,
        weight,
        align,
        color,
        wrap: false,
    };
    match b {
        Bloco::Aneis(l) => {
            let h = (a.h - 12.0) / l.len() as f32;
            for (i, (nome, cheio, numero)) in l.iter().enumerate() {
                let y = 8.0 + i as f32 * h;
                // Verde, azul e laranja; passando de 85%, vermelho
                let cor = if *cheio > 0.85 {
                    rgb(0xFF453A)
                } else {
                    rgb([0x30D158, 0x64A8FF, 0xFF9F0A][i % 3])
                };
                let meio = (a.cx(), y + 27.0);
                p.ring(meio.0, meio.1, 24.0, 5.0, *cheio, cor, texto.alpha(0.14));
                p.text(numero, rect(0.0, meio.1 - 9.0, a.w, 18.0), t(12.0, 600, Align::Center, texto));
                p.text(nome, rect(0.0, y + 53.0, a.w, 15.0), t(10.5, 600, Align::Center, sutil));
            }
        }
        Bloco::Relogios(l) => {
            let w = a.w / l.len() as f32;
            for (i, (nome, horas, minutos, hora, dia)) in l.iter().enumerate() {
                let (x, y) = (i as f32 * w + w / 2.0, 40.0);
                // Mostrador claro onde é dia, escuro onde é noite
                let (fundo, tinta) = if *dia { (rgb(0xF5F5F7), rgb(0x1C1C1E)) } else { (rgb(0x1C1C1E), Color::WHITE) };
                p.circle(x, y, 28.0, fundo);
                for h in 0..12 {
                    let (s, k) = (h as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
                    p.circle(x + s * 24.0, y - k * 24.0, if h % 3 == 0 { 1.3 } else { 0.7 }, tinta.alpha(0.75));
                }
                ponteiro(p, (x, y), *horas, 13.0, 2.8, tinta);
                ponteiro(p, (x, y), *minutos, 20.0, 1.8, tinta);
                p.circle(x, y, 2.4, rgb(0xFF9F0A));
                p.text(nome, rect(x - w / 2.0, 72.0, w, 16.0), t(11.5, 600, Align::Center, texto));
                p.text(hora, rect(x - w / 2.0, 88.0, w, 15.0), t(11.0, 400, Align::Center, sutil));
            }
        }
        Bloco::Clima {
            cidade,
            simbolo,
            graus,
            resto,
            horas,
        } => {
            p.text(cidade, rect(16.0, 11.0, a.w - 90.0, 18.0), t(13.0, 600, Align::Left, texto));
            p.text(graus, rect(16.0, 27.0, 100.0, 40.0), t(32.0, 300, Align::Left, texto));
            p.text(simbolo, rect(80.0, 30.0, 44.0, 34.0), t(24.0, 400, Align::Left, texto));
            p.text(resto, rect(124.0, 42.0, a.w - 140.0, 17.0), t(11.5, 400, Align::Right, sutil));
            let w = (a.w - 20.0) / horas.len().max(1) as f32;
            for (i, (hora, simbolo, graus)) in horas.iter().enumerate() {
                let x = 10.0 + i as f32 * w;
                p.text(hora, rect(x, 73.0, w, 14.0), t(10.0, 600, Align::Center, sutil));
                p.text(simbolo, rect(x, 87.0, w, 20.0), t(14.0, 400, Align::Center, texto));
                p.text(graus, rect(x, 107.0, w, 16.0), t(12.0, 600, Align::Center, texto));
            }
        }
        Bloco::Mes { ano, mes, hoje } => {
            let (ano, mes) = (*ano as i32, *mes as u32);
            p.text(&mes_e_ano(mes, ano), rect(16.0, 11.0, a.w - 32.0, 22.0), t(14.0, 600, Align::Left, texto));
            let (x, w) = (12.0, (a.w - 24.0) / 7.0);
            for (i, d) in ["D", "S", "T", "Q", "Q", "S", "S"].iter().enumerate() {
                p.text(d, rect(x + i as f32 * w, 37.0, w, 16.0), t(10.5, 600, Align::Center, sutil));
            }
            let primeiro = dia_da_semana(ano, mes, 1);
            let fileiras = (primeiro + dias_do_mes(ano, mes)).div_ceil(7);
            let h = (a.h - 64.0) / fileiras as f32;
            for dia in 1..=dias_do_mes(ano, mes) {
                let i = primeiro + dia - 1;
                let r = rect(x + (i % 7) as f32 * w, 56.0 + (i / 7) as f32 * h, w, h);
                let e_hoje = dia == *hoje as u32;
                if e_hoje {
                    p.circle(r.cx(), r.cy(), 12.5, c.destaque);
                }
                let cor = match e_hoje {
                    true if c.destaque.contrast(Color::WHITE) < 2.0 => Color::BLACK,
                    true => Color::WHITE,
                    _ if i.is_multiple_of(7) => sutil,
                    _ => texto,
                };
                p.text(&dia.to_string(), r, t(12.0, if e_hoje { 700 } else { 400 }, Align::Center, cor));
            }
        }
        Bloco::Hora(hora, data) => {
            p.text(hora, rect(0.0, 12.0, a.w, 62.0), t(54.0, 300, Align::Center, texto));
            p.text(data, rect(8.0, 76.0, a.w - 16.0, 20.0), t(13.0, 400, Align::Center, sutil));
        }
        Bloco::Musica(titulo, artista) => {
            p.text(titulo, rect(118.0, 17.0, a.w - 130.0, 22.0), t(15.0, 600, Align::Left, texto));
            p.text(artista, rect(118.0, 40.0, a.w - 130.0, 18.0), t(12.5, 400, Align::Left, sutil));
        }
    }
}
/// Um risco feito de pontos bem juntos, saindo do meio. `volta`: de 0 a 1, a partir do alto.
fn ponteiro(p: &Painter, (x, y): (f32, f32), volta: f32, comprimento: f32, grossura: f32, cor: Color) {
    let (s, k) = (volta * std::f32::consts::TAU).sin_cos();
    for i in 0..=(comprimento * 2.0) as i32 {
        let d = i as f32 / 2.0;
        p.circle(x + s * d, y - k * d, grossura / 2.0, cor);
    }
}
/// Numa pilha, um risquinho para cada um na beirada direita: o mais forte é o que está à mostra.
fn marcas(p: &Painter, (qual, quantos): (usize, usize), cor: Color) {
    if quantos < 2 {
        return;
    }
    let (a, n) = (p.area(), quantos.min(8));
    let y = a.cy() - n as f32 * 2.5;
    for i in 0..n {
        let forca = if i == qual.min(n - 1) { 0.9 } else { 0.35 };
        p.fill(rect(a.right() - 4.5, y + i as f32 * 5.0 + 0.75, 2.0, 3.5), 1.0, cor.alpha(forca));
    }
}
fn altura(l: &Linha) -> f32 {
    (l.tamanho * 1.28).round()
}
/// Uma embaixo da outra, no meio da altura.
fn linhas(p: &Painter, linhas: &[Linha], a: Rect, align: Align, cor: &dyn Fn(&Linha) -> Color) {
    let mut y = a.y + (a.h - linhas.iter().map(altura).sum::<f32>()) / 2.0;
    for l in linhas {
        p.text(&l.texto, rect(a.x, y, a.w, altura(l)), estilo(l, align, cor(l)));
        y += altura(l);
    }
}
fn figura(p: &Painter, c: &CoresDoDock, (f, imagem): (&Figura, Option<&Bitmap>), r: Rect, texto: Color) {
    let (x, y) = (r.cx(), r.cy());
    match f {
        Figura::Nenhuma | Figura::Foto(_) => {}
        Figura::Icone(glifo, t) => p.icon(*glifo, r, *t, texto),
        Figura::Imagem(t, _) => match imagem {
            Some(b) => p.image_fit(b, r, 1.0),
            None => p.icon('\u{E737}', r, *t * 0.7, texto),
        },
        Figura::Texto(l) => p.text(&l.texto, rect(r.x - 4.0, r.y, r.w + 8.0, r.h), estilo(l, Align::Center, texto)),
        Figura::Anel(cheio, dentro, lado) => {
            p.ring(x, y, lado / 2.0 - 2.0, 4.0, *cheio, c.destaque, c.ladrilho);
            let l = Linha {
                texto: dentro.clone(),
                tamanho: if dentro.chars().count() > 3 { 10.0 } else { 11.0 },
                forte: true,
                apagada: false,
            };
            p.text(dentro, r, estilo(&l, Align::Center, texto));
        }
        Figura::AnelComIcone(cheio, glifo, lado) => {
            // Pouca bateria: laranja, como na ilha
            let cor = if *cheio <= 0.2 { rgb(0xFF9F0A) } else { c.destaque };
            p.ring(x, y, lado / 2.0 - 1.5, 3.0, *cheio, cor, c.ladrilho);
            p.icon(*glifo, r, lado * 0.47, texto);
        }
        Figura::Ponteiros(horas, minutos) => {
            p.arc(x, y, 19.0, 1.5, 0.0, 1.0, c.sutil);
            for (volta, comprimento, grossura, cor) in [(horas, 11.0, 2.6, texto), (minutos, 16.0, 1.7, c.destaque)] {
                ponteiro(p, (x, y), *volta, comprimento, grossura, cor);
            }
            p.circle(x, y, 2.0, texto);
        }
    }
}
