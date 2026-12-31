//! FPS, uso e temperatura num cantinho por cima do jogo. Só existe com um jogo na frente e atualiza uma vez por segundo.
//! É uma janela comum, por onde os cliques passam: nada é colocado dentro do jogo.
use crate::desempenho;
use crate::evento::NoQuadro;
use crate::fps::Fps;
use crate::janelas::Tela;
use crate::quadro::{Quadro, Qual};
use crate::temperatura::Placas;
use crate::util;
use nucleo::jogos::medidor;
use smooth_compose::{Align, Gfx, TextStyle};
use smooth_shapes::color::Color;
use smooth_shapes::rect;
use std::rc::Rc;
use windows::core::*;

pub struct MedidorDoJogo {
    q: Quadro,
    gfx: Rc<Gfx>,
    pub tela: Tela,
    pub onde: String,
    pub processo: u32,
    destaque: Color,
    fps: Option<Fps>,
    placas: Placas,
    uso: desempenho::Medidor,
    pintado: Vec<(&'static str, String)>,
}
const ALTURA: f32 = 28.0;

impl MedidorDoJogo {
    pub fn novo(gfx: &Rc<Gfx>, tela: Tela, onde: &str, processo: u32, destaque: Color) -> Result<MedidorDoJogo> {
        let fps = Fps::novo().inspect_err(|e| util::anotar(&format!("FPS: {e}"))).ok();
        let mut m = MedidorDoJogo {
            q: Quadro::novo(gfx, Qual::Medidor)?,
            gfx: gfx.clone(),
            tela,
            onde: onde.into(),
            processo,
            destaque,
            fps,
            placas: Placas::novas(),
            uso: desempenho::Medidor::novo(),
            pintado: vec![],
        };
        if let Some(f) = &mut m.fps {
            f.ler(processo); // começa a contar já
        }
        m.q.alarme(1, 1000);
        Ok(m)
    }
    pub fn tratar(&mut self, e: NoQuadro) -> Result<()> {
        if !matches!(e, NoQuadro::Alarme(_)) {
            return Ok(());
        }
        let uso = self.uso.medir();
        let fps = self.fps.as_mut().and_then(|f| f.ler(self.processo));
        let partes = medidor(fps, uso.gpu, self.placas.graus(), uso.cpu);
        if partes != self.pintado {
            self.pintado = partes;
            self.pintar()?;
        }
        self.q.mostrar(!self.pintado.is_empty());
        Ok(())
    }
    fn pintar(&self) -> Result<()> {
        let medir = |t: &str, tamanho, peso| self.gfx.shared.measure(t, tamanho, peso, None).0.ceil();
        let larguras: Vec<_> = self.pintado.iter().map(|(n, v)| (medir(n, 10.0, 600) + 5.0, medir(v, 13.0, 600) + 1.0)).collect();
        let vao = 14.0;
        let w = larguras.iter().map(|l| l.0 + l.1).sum::<f32>() + vao * (larguras.len().max(1) - 1) as f32 + 24.0;
        let (k, (l, t, r, _)) = (self.tela.escala, self.tela.area);
        let px = |v: f32| (v * k).round() as i32;
        let x = match self.onde.as_str() {
            "Esquerda" => l + px(12.0),
            "Direita" => r - px(12.0 + w),
            _ => (l + r - px(w)) / 2,
        };
        self.q.colocar(x, t + px(10.0), px(w), px(ALTURA))?;
        self.q.camada.paint(w, ALTURA, k, |p| {
            p.fill(rect(0.0, 0.0, w, ALTURA), ALTURA / 2.0, Color::BLACK.alpha(0.66));
            let estilo = |size, color| TextStyle {
                size,
                weight: 600,
                align: Align::Left,
                color,
                wrap: false,
            };
            let mut x = 12.0;
            for ((nome, valor), (a, b)) in self.pintado.iter().zip(&larguras) {
                p.text(nome, rect(x, 1.0, *a, ALTURA), estilo(10.0, Color::WHITE.alpha(0.6)));
                let cor = if *nome == "FPS" { self.destaque.mix(Color::WHITE, 0.45) } else { Color::WHITE };
                p.text(valor, rect(x + a, 0.0, *b + 4.0, ALTURA), estilo(13.0, cor));
                x += a + b + vao;
            }
        })
    }
}
