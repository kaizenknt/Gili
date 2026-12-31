//! O rastro do mouse: os pontos que ele deixa, como se mexem e o desenho deles.
use smooth_shapes::color::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Jeito {
    Cometa,
    Faiscas,
    Bolhas,
}
pub fn jeito(nome: &str) -> Option<Jeito> {
    match nome {
        "Cometa" => Some(Jeito::Cometa),
        "Faiscas" => Some(Jeito::Faiscas),
        "Bolhas" => Some(Jeito::Bolhas),
        _ => None,
    }
}
/// Segundos que cada ponto dura.
const VIDA: f32 = 0.5;
const MAIS: usize = 90;

struct Ponto {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    idade: f32,
}
pub struct Rastro {
    jeito: Jeito,
    escala: f32,
    pontos: Vec<Ponto>,
    ultimo: (f32, f32),
    sorte: u32,
}
impl Rastro {
    pub fn novo(jeito: Jeito, escala: f32, mouse: (f32, f32)) -> Rastro {
        Rastro {
            jeito,
            escala,
            pontos: vec![],
            ultimo: mouse,
            sorte: 0x9E3779B9,
        }
    }
    /// De 0 a 1.
    fn sortear(&mut self) -> f32 {
        self.sorte ^= self.sorte << 13;
        self.sorte ^= self.sorte >> 17;
        self.sorte ^= self.sorte << 5;
        (self.sorte >> 8) as f32 / (1 << 24) as f32
    }
    pub fn parado(&self) -> bool {
        self.pontos.is_empty()
    }
    pub fn mouse(&self) -> (f32, f32) {
        self.ultimo
    }
    /// `salto`: distância a partir da qual o mouse "pulou" (outro monitor) e o rastro recomeça.
    pub fn andar(&mut self, (x, y): (f32, f32), dt: f32, salto: f32) {
        let k = self.escala;
        self.pontos.retain_mut(|p| {
            p.idade += dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            if self.jeito == Jeito::Faiscas {
                p.vy += 260.0 * k * dt; // as faíscas caem
            }
            p.idade < VIDA
        });
        let (x0, y0) = self.ultimo;
        if (x, y) == (x0, y0) {
            return;
        }
        let distancia = (x - x0).hypot(y - y0);
        let pulou = distancia > salto;
        if pulou {
            self.pontos.clear();
        }
        // Pontos ao longo do caminho, para o rastro não ficar picotado em movimentos rápidos
        let passos = if pulou { 1 } else { ((distancia / (9.0 * k)) as usize).clamp(1, 6) };
        for i in 1..=passos {
            let q = if pulou { 1.0 } else { i as f32 / passos as f32 };
            let (a, b) = (self.sortear(), self.sortear());
            let (vx, vy) = match self.jeito {
                Jeito::Cometa => (0.0, 0.0),
                Jeito::Faiscas => ((a - 0.5) * 120.0 * k, (b - 0.3) * 120.0 * k),
                Jeito::Bolhas => ((a - 0.5) * 30.0 * k, (-30.0 - b * 50.0) * k),
            };
            self.pontos.push(Ponto {
                x: x0 + (x - x0) * q,
                y: y0 + (y - y0) * q,
                vx,
                vy,
                idade: 0.0,
            });
        }
        let sobra = self.pontos.len().saturating_sub(MAIS);
        self.pontos.drain(..sobra);
        self.ultimo = (x, y);
    }
    /// Desenha num quadrado de `lado` pixels BGRA (já multiplicados) que começa em `origem`.
    pub fn desenhar(&self, pixels: &mut [u32], lado: usize, origem: (f32, f32), cor: Color) {
        pixels.fill(0);
        let claro = cor.mix(Color::WHITE, 0.6);
        for p in &self.pontos {
            let q = (p.idade / VIDA).clamp(0.0, 1.0);
            let forca = (1.0 - q) * 0.85;
            let (x, y, k) = (p.x - origem.0, p.y - origem.1, self.escala);
            match self.jeito {
                Jeito::Cometa => circulo(pixels, lado, (x, y), 5.5 * (1.0 - q) * k, 0.0, cor, forca),
                Jeito::Faiscas => circulo(pixels, lado, (x, y), 2.2 * (1.0 - q * 0.6) * k, 0.0, if q < 0.35 { claro } else { cor }, forca),
                Jeito::Bolhas => circulo(pixels, lado, (x, y), (3.0 + q * 7.0) * k, 1.4 * k, claro, forca),
            }
        }
    }
}
/// Cheio (aro 0) ou só o contorno, com a borda suave, por cima do que já tem.
fn circulo(px: &mut [u32], lado: usize, (cx, cy): (f32, f32), raio: f32, aro: f32, c: Color, forca: f32) {
    if raio <= 0.05 || forca <= 0.01 {
        return;
    }
    let alcance = raio + aro / 2.0 + 1.0;
    let faixa = |v: f32| ((v - alcance).max(0.0) as usize, ((v + alcance + 1.0).max(0.0) as usize).min(lado));
    let ((x0, x1), (y0, y1)) = (faixa(cx), faixa(cy));
    for y in y0..y1 {
        for x in x0..x1 {
            let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
            let cobre = if aro > 0.0 { aro / 2.0 + 0.5 - (d - raio).abs() } else { raio + 0.5 - d };
            if cobre <= 0.0 {
                continue;
            }
            let a = cobre.min(1.0) * forca;
            let antes = px[y * lado + x];
            let junta = |v: f32, bits: u32| ((v * a * 255.0 + (antes >> bits & 0xFF) as f32 * (1.0 - a)) as u32).min(255) << bits;
            px[y * lado + x] = junta(1.0, 24) | junta(c.r, 16) | junta(c.g, 8) | junta(c.b, 0);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn some_sozinho_e_nao_sai_do_quadro() {
        for j in [Jeito::Cometa, Jeito::Faiscas, Jeito::Bolhas] {
            let mut r = Rastro::novo(j, 1.5, (0.0, 0.0));
            let mut px = vec![0u32; 64 * 64];
            for i in 0..40 {
                r.andar((i as f32 * 7.0, i as f32 * 5.0), 0.016, 480.0);
                r.desenhar(&mut px, 64, (0.0, 0.0), Color::WHITE);
                assert!(r.pontos.len() <= MAIS);
                // Já multiplicado: nenhuma cor passa da opacidade
                assert!(px.iter().all(|p| (p >> 16 & 0xFF) <= (p >> 24) + 1));
            }
            assert!(px.iter().any(|p| *p != 0) || !r.parado());
            (0..40).for_each(|_| r.andar(r.mouse(), 0.016, 480.0));
            assert!(r.parado());
        }
    }
    #[test]
    fn salto_nao_risca_a_tela() {
        let mut r = Rastro::novo(Jeito::Cometa, 1.0, (0.0, 0.0));
        r.andar((3000.0, 0.0), 0.016, 480.0);
        assert_eq!((r.pontos.len(), r.pontos[0].x), (1, 3000.0));
    }
}
