//! As barras de tarefas dos estilos Retrô, Windows 7, XP, 8, 10, Ilhas, ChromeOS, Terminal e Console: medidas, cores e o lugar de cada coisa.
use crate::estilo::Barra;
use smooth_shapes::{rect, Rect};

const fn nova(altura: f32, icone: f32, botao: f32, iniciar: f32, raio: f32) -> Visual {
    Visual {
        altura,
        icone,
        botao,
        iniciar,
        raio,
        fundo: [0; 3],
        borda: 0,
        aberto: [0; 3],
        ativo: [0; 3],
        sobre: [0; 3],
        contorno: 0.0,
        risco: 0.0,
        reflexo: false,
    }
}
/// Cima, meio e base de um degradê, com a transparência na frente (AARRGGBB).
pub type Degrade = [u32; 3];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visual {
    pub altura: f32,
    pub icone: f32,
    pub botao: f32,
    pub iniciar: f32,
    pub raio: f32,
    pub fundo: Degrade,
    pub borda: u32,
    pub aberto: Degrade,
    pub ativo: Degrade,
    pub sobre: Degrade,
    /// Contorno em volta do botão de quem está aberto, ou só um risco embaixo.
    pub contorno: f32,
    pub risco: f32,
    pub reflexo: bool,
}
pub fn visual(b: Barra) -> Visual {
    let liso = |c| [c, c, c];
    match b {
        Barra::Retro => Visual {
            altura: 30.0,
            icone: 16.0,
            botao: 160.0,
            iniciar: 72.0,
            raio: 0.0,
            fundo: liso(0xFFC0C0C0),
            borda: 0xFFFFFFFF,
            aberto: liso(0xFFC0C0C0),
            ativo: liso(0xFFDFDFDF),
            sobre: liso(0xFFC0C0C0),
            contorno: 0.0,
            risco: 0.0,
            reflexo: false,
        },
        Barra::Xp => Visual {
            altura: 32.0,
            icone: 22.0,
            botao: 58.0,
            iniciar: 98.0,
            raio: 3.0,
            fundo: [0xFF3F8CF3, 0xFF245EDC, 0xFF1941A5],
            borda: 0x553F8CF3,
            aberto: [0xFF4A90F0, 0xFF3C81E8, 0xFF2F6FD8],
            ativo: [0xFF1B49A8, 0xFF1E52C1, 0xFF1B49A8],
            sobre: [0xFF6AA8FF, 0xFF5596F5, 0xFF4486EA],
            contorno: 1.0,
            risco: 0.0,
            reflexo: false,
        },
        Barra::Dez => Visual {
            altura: 40.0,
            icone: 24.0,
            botao: 48.0,
            iniciar: 48.0,
            raio: 0.0,
            fundo: liso(0xFF1F1F1F),
            borda: 0xFF76B9ED,
            aberto: liso(0),
            ativo: liso(0x33FFFFFF),
            sobre: liso(0x22FFFFFF),
            contorno: 0.0,
            risco: 2.0,
            reflexo: false,
        },
        Barra::Oito => Visual {
            altura: 40.0,
            icone: 26.0,
            botao: 58.0,
            iniciar: 48.0,
            raio: 0.0,
            fundo: liso(0xFF2B1464),
            borda: 0x33FFFFFF,
            aberto: liso(0x2AFFFFFF),
            ativo: liso(0x66FFFFFF),
            sobre: liso(0x44FFFFFF),
            contorno: 0.0,
            risco: 0.0,
            reflexo: false,
        },
        Barra::Sete => Visual {
            altura: 40.0,
            icone: 28.0,
            botao: 58.0,
            iniciar: 54.0,
            raio: 3.0,
            fundo: [0x4C9CC4EC, 0x182A5A8C, 0x40102A48], // por cima do vidro
            borda: 0x66FFFFFF,
            aberto: [0x40FFFFFF, 0x18FFFFFF, 0x28FFFFFF],
            ativo: [0x80FFFFFF, 0x38FFFFFF, 0x55FFFFFF],
            sobre: [0x60BFE4FF, 0x2890CCFF, 0x4090CCFF],
            contorno: 1.0,
            risco: 0.0,
            reflexo: true,
        },
        // As de baixo pintam o fundo do jeito delas
        Barra::Ilhas => nova(52.0, 26.0, 40.0, 38.0, 12.0),
        Barra::Prateleira => nova(48.0, 28.0, 44.0, 48.0, 22.0),
        Barra::Terminal => nova(30.0, 0.0, 0.0, 0.0, 0.0),
        Barra::Console => nova(92.0, 42.0, 58.0, 58.0, 10.0),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Peca {
    Iniciar,
    Botao(usize),
    Jogos,
    /// Os programas minimizados.
    Bandeja,
    /// O ícone da internet.
    Rede,
    Volume,
    Relogio,
    /// A faixa do canto que mostra a área de trabalho.
    Mostrar,
    /// As notificações.
    Avisos,
    /// O processador, e a memória onde cabe.
    Sistema,
    Clima,
    /// O que está tocando; clicar toca ou pausa.
    Musica,
    /// Só mostra: o nome do que está escolhido no Console.
    Nome,
}
/// `hora`: largura do texto do relógio.
pub fn dispor(b: Barra, largura: f32, botoes: usize, hora: f32) -> Vec<(Peca, Rect)> {
    let v = visual(b);
    let retro = b == Barra::Retro;
    let (y, h) = if retro { (3.0, 24.0) } else { (0.0, v.altura) };
    let mut pecas = vec![(Peca::Iniciar, rect(if retro { 2.0 } else { 0.0 }, y, v.iniciar, h))];
    let mut direita = largura - if retro { 2.0 } else { 0.0 };
    let mut tirar = |peca, w: f32, folga: f32| {
        direita -= w;
        pecas.push((peca, rect(direita, y, w, h)));
        direita -= folga;
    };
    if retro {
        // Relógio, volume e internet dividem a caixa afundada
        tirar(Peca::Relogio, hora + 16.0, 0.0);
        tirar(Peca::Volume, 24.0, 0.0);
        tirar(Peca::Rede, 24.0, 4.0);
        tirar(Peca::Jogos, 27.0, 2.0);
        tirar(Peca::Bandeja, 24.0, 4.0);
    } else {
        tirar(Peca::Mostrar, 12.0, 0.0);
        if b == Barra::Dez {
            tirar(Peca::Avisos, 44.0, 0.0);
        }
        tirar(Peca::Relogio, hora + 20.0, 0.0);
        tirar(Peca::Volume, 28.0, 0.0);
        tirar(Peca::Rede, 28.0, 0.0);
        tirar(Peca::Jogos, 28.0, 0.0);
        tirar(Peca::Bandeja, 24.0, 4.0);
    }
    let inicio = v.iniciar + if retro { 6.0 } else { 8.0 };
    let folga = if retro { 3.0 } else { 2.0 };
    if botoes > 0 {
        let cabe = (direita - inicio) / botoes as f32 - folga;
        let w = v.botao.min(cabe).max(24.0);
        pecas.extend((0..botoes).map(|i| (Peca::Botao(i), rect(inicio + i as f32 * (w + folga), y, w, h))));
    }
    pecas
}

/// Da borda da tela até as ilhas, e entre uma e outra.
const VAO: f32 = 6.0;
const ILHA: f32 = 40.0;

/// O lugar das peças nas barras novas, e o das ilhas por trás delas. `medir`: a largura de cada peça de texto; 0 quer
/// dizer que ela não aparece agora. `escolhido`: o botão maior do Console.
pub fn dispor_nova(b: Barra, largura: f32, botoes: usize, escolhido: usize, medir: &dyn Fn(Peca) -> f32) -> (Vec<(Peca, Rect)>, Vec<Rect>) {
    let v = visual(b);
    match b {
        Barra::Ilhas => ilhas(&v, largura, botoes, medir),
        Barra::Prateleira => prateleira(&v, largura, botoes, medir),
        Barra::Terminal => (terminal(&v, largura, botoes, medir), vec![]),
        _ => (console(&v, largura, botoes, escolhido, medir), vec![]),
    }
}
/// Uma do lado da outra a partir de `x`. Devolve onde terminou.
fn enfileirar(pecas: &mut Vec<(Peca, Rect)>, mut x: f32, y: f32, h: f32, lista: &[(Peca, f32)]) -> f32 {
    for (p, w) in lista.iter().filter(|l| l.1 > 0.0) {
        pecas.push((*p, rect(x, y, *w, h)));
        x += w;
    }
    x
}
fn soma(lista: &[(Peca, f32)]) -> f32 {
    lista.iter().map(|l| l.1).sum()
}
fn ilhas(v: &Visual, largura: f32, botoes: usize, medir: &dyn Fn(Peca) -> f32) -> (Vec<(Peca, Rect)>, Vec<Rect>) {
    let y = (v.altura - ILHA) / 2.0;
    let (mut pecas, mut fundos) = (vec![], vec![]);
    let com_folga = |p| Some(medir(p)).filter(|w| *w > 0.0).map_or(0.0, |w| w + 20.0);
    let grupo = |pecas: &mut Vec<_>, fundos: &mut Vec<Rect>, x: f32, lista: &[(Peca, f32)]| {
        if soma(lista) <= 0.0 {
            return x;
        }
        let fim = enfileirar(pecas, x + 4.0, y, ILHA, lista) + 4.0;
        fundos.push(rect(x, y, fim - x, ILHA));
        fim + VAO
    };
    // À esquerda, o PC e o tempo; à direita, a música e o relógio
    let mut esquerda = grupo(&mut pecas, &mut fundos, 10.0, &[(Peca::Sistema, com_folga(Peca::Sistema))]);
    let estado = [
        (Peca::Clima, com_folga(Peca::Clima)),
        (Peca::Bandeja, 26.0),
        (Peca::Jogos, 30.0),
        (Peca::Rede, 30.0),
        (Peca::Volume, 30.0),
    ];
    esquerda = grupo(&mut pecas, &mut fundos, esquerda, &estado);
    let relogio = [(Peca::Relogio, com_folga(Peca::Relogio))];
    let mut direita = largura - 10.0 - soma(&relogio) - 8.0;
    grupo(&mut pecas, &mut fundos, direita, &relogio);
    // Numa tela estreita, a música é a primeira a sair
    let musica = [(Peca::Musica, com_folga(Peca::Musica))];
    if musica[0].1 > 0.0 && direita - esquerda - musica[0].1 > 420.0 {
        direita -= VAO + soma(&musica) + 8.0;
        grupo(&mut pecas, &mut fundos, direita, &musica);
    }
    direita -= VAO;
    let cabe = (direita - esquerda - v.iniciar - 8.0) / botoes.max(1) as f32;
    let w = v.botao.min(cabe).max(8.0);
    let mut lista = vec![(Peca::Iniciar, v.iniciar)];
    lista.extend((0..botoes).map(|i| (Peca::Botao(i), w)));
    let total = soma(&lista) + 8.0;
    // No meio da tela, a não ser que um dos lados precise do espaço
    let x = ((largura - total) / 2.0).min(direita - total).max(esquerda);
    grupo(&mut pecas, &mut fundos, x, &lista);
    (pecas, fundos)
}
fn prateleira(v: &Visual, largura: f32, botoes: usize, medir: &dyn Fn(Peca) -> f32) -> (Vec<(Peca, Rect)>, Vec<Rect>) {
    let h = v.altura;
    let mut pecas = vec![(Peca::Iniciar, rect(4.0, 0.0, v.iniciar, h))];
    // A cápsula do canto, com a internet, o som e a hora
    let dentro = [(Peca::Rede, 30.0), (Peca::Volume, 30.0), (Peca::Relogio, medir(Peca::Relogio) + 18.0)];
    let x = largura - 10.0 - soma(&dentro) - 8.0;
    enfileirar(&mut pecas, x + 4.0, 0.0, h, &dentro);
    let capsula = rect(x, 7.0, soma(&dentro) + 8.0, h - 14.0);
    let fora = [(Peca::Bandeja, 28.0), (Peca::Jogos, 32.0), (Peca::Avisos, 32.0)];
    let direita = x - 6.0 - soma(&fora);
    enfileirar(&mut pecas, direita, 0.0, h, &fora);
    let esquerda = v.iniciar + 10.0;
    let w = v.botao.min((direita - 8.0 - esquerda) / botoes.max(1) as f32).max(8.0);
    let total = w * botoes as f32;
    let x = ((largura - total) / 2.0).min(direita - 8.0 - total).max(esquerda);
    let apps: Vec<_> = (0..botoes).map(|i| (Peca::Botao(i), w)).collect();
    enfileirar(&mut pecas, x, 0.0, h, &apps);
    (pecas, vec![capsula])
}
fn terminal(v: &Visual, largura: f32, botoes: usize, medir: &dyn Fn(Peca) -> f32) -> Vec<(Peca, Rect)> {
    let mut pecas = vec![];
    let com_folga = |p| (p, Some(medir(p)).filter(|w| *w > 0.0).map_or(0.0, |w| w + 14.0));
    let fim = [Peca::Sistema, Peca::Bandeja, Peca::Jogos, Peca::Rede, Peca::Volume, Peca::Relogio].map(com_folga);
    let direita = largura - 4.0 - soma(&fim);
    enfileirar(&mut pecas, direita, 0.0, v.altura, &fim);
    let x = enfileirar(&mut pecas, 4.0, 0.0, v.altura, &[com_folga(Peca::Iniciar)]);
    let mut nomes: Vec<_> = (0..botoes).map(|i| com_folga(Peca::Botao(i))).collect();
    let (quer, cabe) = (soma(&nomes), (direita - 8.0 - x).max(0.0));
    if quer > cabe {
        nomes.iter_mut().for_each(|n| n.1 *= cabe / quer); // os nomes são cortados por igual
    }
    enfileirar(&mut pecas, x, 0.0, v.altura, &nomes);
    pecas
}
/// Quanto o jogo escolhido cresce.
const ESCOLHIDO: f32 = 20.0;
fn console(v: &Visual, largura: f32, botoes: usize, escolhido: usize, medir: &dyn Fn(Peca) -> f32) -> Vec<(Peca, Rect)> {
    let mut pecas = vec![];
    let fim = [
        (Peca::Bandeja, 30.0),
        (Peca::Rede, 36.0),
        (Peca::Volume, 36.0),
        (Peca::Relogio, medir(Peca::Relogio) + 24.0),
    ];
    let direita = largura - 16.0 - soma(&fim);
    enfileirar(&mut pecas, direita, 0.0, v.altura, &fim);
    let nome = medir(Peca::Nome).min(280.0);
    let meio = |x: f32, lado: f32| rect(x, (v.altura - lado) / 2.0, lado, lado);
    pecas.push((Peca::Iniciar, meio(24.0, v.iniciar)));
    let mut x = 24.0 + v.iniciar + 14.0;
    let vao = 10.0;
    let cabe = (direita - nome - 40.0 - x - ESCOLHIDO) / botoes.max(1) as f32 - vao;
    let lado = v.botao.min(cabe).max(8.0);
    for i in 0..botoes {
        let l = if i == escolhido { lado + ESCOLHIDO } else { lado };
        pecas.push((Peca::Botao(i), meio(x, l)));
        x += l + vao;
    }
    if nome > 0.0 {
        pecas.push((Peca::Nome, rect(x + 8.0, 0.0, nome, v.altura)));
    }
    pecas
}
/// Quais folhas aparecem por trás do botão de um programa com várias janelas.
pub fn folhas(janelas: usize) -> usize {
    janelas.clamp(1, 3) - 1
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn as_novas_cabem_e_nao_se_sobrepoem() {
        let medir = |p| match p {
            Peca::Musica => 150.0,
            Peca::Nome => 200.0,
            Peca::Botao(_) => 90.0,
            _ => 44.0,
        };
        for b in [Barra::Ilhas, Barra::Prateleira, Barra::Terminal, Barra::Console] {
            for largura in [1280.0, 1920.0, 3440.0] {
                for n in [0, 1, 8, 25] {
                    let (p, fundos) = dispor_nova(b, largura, n, 0, &medir);
                    assert_eq!(p.iter().filter(|p| matches!(p.0, Peca::Botao(_))).count(), n);
                    assert!(p.iter().any(|p| p.0 == Peca::Relogio) && p.iter().any(|p| p.0 == Peca::Iniciar));
                    let mut l: Vec<Rect> = p.iter().map(|p| p.1).collect();
                    l.sort_by(|a, b| a.x.total_cmp(&b.x));
                    assert!(l.windows(2).all(|w| w[0].right() <= w[1].x + 0.1), "{b:?} {largura} {n}: {p:?}");
                    assert!(l[0].x >= 0.0 && l.last().unwrap().right() <= largura, "{b:?} {largura} {n}");
                    assert!(p.iter().all(|p| p.1.y >= 0.0 && p.1.bottom() <= visual(b).altura));
                    let mut f = fundos.clone();
                    f.sort_by(|a, b| a.x.total_cmp(&b.x));
                    assert!(f.windows(2).all(|w| w[0].right() < w[1].x), "{b:?} {largura} {n}: {f:?}");
                }
            }
        }
        // O que não tem o que mostrar não ocupa lugar
        let (p, f) = dispor_nova(Barra::Ilhas, 1920.0, 3, 0, &|p| if p == Peca::Relogio { 40.0 } else { 0.0 });
        assert!(f.len() == 3 && !p.iter().any(|p| matches!(p.0, Peca::Musica | Peca::Clima | Peca::Sistema)));
        assert_eq!((folhas(0), folhas(1), folhas(2), folhas(9)), (0, 0, 1, 2));
    }
    #[test]
    fn nada_se_sobrepoe() {
        for b in [Barra::Retro, Barra::Sete, Barra::Xp, Barra::Dez, Barra::Oito] {
            for n in [0, 1, 8, 25] {
                let p = dispor(b, 1920.0, n, 60.0);
                assert_eq!(p.iter().filter(|p| matches!(p.0, Peca::Botao(_))).count(), n);
                for (i, (a, r)) in p.iter().enumerate() {
                    assert!(r.x >= 0.0 && r.right() <= 1920.0 && r.bottom() <= visual(b).altura, "{b:?} {a:?}");
                    for (o, q) in &p[i + 1..] {
                        assert!(r.right() <= q.x + 0.01 || q.right() <= r.x + 0.01, "{b:?} {n}: {a:?} e {o:?}");
                    }
                }
            }
        }
    }
}
