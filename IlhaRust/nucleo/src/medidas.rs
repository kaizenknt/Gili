//! Medidas digitadas na busca: `36 km/h em m/s`, `3 kg em libras`, `350 f para c`.
use crate::contas::{escrever, ler_numero};
use crate::iniciar::simples;

#[derive(Clone, Copy, PartialEq)]
enum Que {
    Comprimento,
    Peso,
    Velocidade,
    Temperatura,
    Volume,
    Area,
    Tempo,
    Dados,
    Rede,
    Potencia,
    Energia,
    Pressao,
}
use Que::*;
/// O que mede; os nomes aceitos, sem acento, o primeiro é o que aparece na resposta; quanto vale na medida base; e o
/// que se soma antes, que só a temperatura tem.
type Medida = (Que, &'static [&'static str], f64, f64);
const MEDIDAS: &[Medida] = &[
    (Comprimento, &["mm", "milimetro", "milimetros"], 0.001, 0.0),
    (Comprimento, &["cm", "centimetro", "centimetros"], 0.01, 0.0),
    (Comprimento, &["m", "metro", "metros"], 1.0, 0.0),
    (Comprimento, &["km", "quilometro", "quilometros"], 1000.0, 0.0),
    (Comprimento, &["pol", "polegada", "polegadas", "in", "inch", "inches", "\""], 0.0254, 0.0),
    (Comprimento, &["pés", "pes", "pe", "ft", "feet"], 0.3048, 0.0),
    (Comprimento, &["jardas", "jarda", "yd"], 0.9144, 0.0),
    (Comprimento, &["milhas", "milha", "mi"], 1609.344, 0.0),
    (Peso, &["mg", "miligrama", "miligramas"], 0.000001, 0.0),
    (Peso, &["g", "grama", "gramas"], 0.001, 0.0),
    (Peso, &["kg", "quilo", "quilos", "kilo", "kilos", "quilograma", "quilogramas"], 1.0, 0.0),
    (Peso, &["t", "tonelada", "toneladas"], 1000.0, 0.0),
    (Peso, &["lb", "libra", "libras", "lbs"], 0.45359237, 0.0),
    (Peso, &["oz", "onca", "oncas"], 0.028349523125, 0.0),
    (Peso, &["arrobas", "arroba", "@"], 15.0, 0.0),
    (Velocidade, &["km/h", "kmh", "kph"], 1.0 / 3.6, 0.0),
    (Velocidade, &["m/s", "ms/s"], 1.0, 0.0),
    (Velocidade, &["mph", "mi/h", "milhas por hora"], 0.44704, 0.0),
    (Velocidade, &["nós", "nos", "kn", "knots"], 1852.0 / 3600.0, 0.0),
    (Temperatura, &["°C", "°c", "c", "celsius", "graus", "graus celsius"], 1.0, 273.15),
    (Temperatura, &["°F", "°f", "f", "fahrenheit", "graus fahrenheit"], 5.0 / 9.0, 459.67),
    (Temperatura, &["K", "k", "kelvin"], 1.0, 0.0),
    (Volume, &["ml", "mililitro", "mililitros"], 0.001, 0.0),
    (Volume, &["L", "l", "litro", "litros"], 1.0, 0.0),
    (Volume, &["m³", "m3", "metro cubico", "metros cubicos"], 1000.0, 0.0),
    (Volume, &["galões", "galao", "galoes", "gal"], 3.785411784, 0.0),
    (Volume, &["xícaras", "xicara", "xicaras"], 0.24, 0.0),
    (Volume, &["colheres de sopa", "colher de sopa"], 0.015, 0.0),
    (Volume, &["colheres de chá", "colher de cha", "colheres de cha"], 0.005, 0.0),
    (Area, &["cm²", "cm2"], 0.0001, 0.0),
    (Area, &["m²", "m2", "metro quadrado", "metros quadrados"], 1.0, 0.0),
    (Area, &["km²", "km2", "quilometros quadrados"], 1e6, 0.0),
    (Area, &["hectares", "hectare", "ha"], 10000.0, 0.0),
    (Area, &["acres", "acre"], 4046.8564224, 0.0),
    (Area, &["pés²", "pes2", "ft2", "pes quadrados"], 0.09290304, 0.0),
    (Tempo, &["ms", "milissegundo", "milissegundos"], 0.001, 0.0),
    (Tempo, &["s", "seg", "segundo", "segundos"], 1.0, 0.0),
    (Tempo, &["min", "minuto", "minutos"], 60.0, 0.0),
    (Tempo, &["h", "hora", "horas"], 3600.0, 0.0),
    (Tempo, &["dias", "dia"], 86400.0, 0.0),
    (Tempo, &["semanas", "semana"], 604800.0, 0.0),
    (Tempo, &["anos", "ano"], 31536000.0, 0.0),
    // Como o Windows conta
    (Dados, &["bytes", "byte", "b"], 1.0, 0.0),
    (Dados, &["KB", "kb"], 1024.0, 0.0),
    (Dados, &["MB", "mb", "mega", "megas"], 1048576.0, 0.0),
    (Dados, &["GB", "gb", "giga", "gigas"], 1073741824.0, 0.0),
    (Dados, &["TB", "tb", "tera", "teras"], 1099511627776.0, 0.0),
    (Rede, &["Mbps", "mbps", "mbit/s", "megabits"], 1.0, 0.0),
    (Rede, &["Gbps", "gbps"], 1000.0, 0.0),
    (Rede, &["KB/s", "kb/s"], 0.008, 0.0),
    (Rede, &["MB/s", "mb/s"], 8.0, 0.0),
    (Rede, &["GB/s", "gb/s"], 8000.0, 0.0),
    (Potencia, &["W", "w", "watt", "watts"], 1.0, 0.0),
    (Potencia, &["kW", "kw"], 1000.0, 0.0),
    (Potencia, &["cv", "cavalo", "cavalos"], 735.49875, 0.0),
    (Potencia, &["hp"], 745.69987, 0.0),
    (Energia, &["kcal", "caloria", "calorias"], 4184.0, 0.0),
    (Energia, &["kJ", "kj"], 1000.0, 0.0),
    (Energia, &["kWh", "kwh"], 3.6e6, 0.0),
    (Pressao, &["bar"], 100000.0, 0.0),
    (Pressao, &["psi", "libras de pressao"], 6894.757293168, 0.0),
    (Pressao, &["atm"], 101325.0, 0.0),
    (Pressao, &["kPa", "kpa"], 1000.0, 0.0),
];
fn achar(nome: &str) -> Option<&'static Medida> {
    let nome = nome.trim().trim_end_matches('.');
    MEDIDAS.iter().find(|m| m.1.contains(&nome))
}
/// `None` quando não é um pedido completo: aí é uma busca comum.
pub fn converter(texto: &str) -> Option<String> {
    if texto.len() > 80 {
        return None;
    }
    let t = simples(texto.trim()).replace('²', "2").replace('³', "3").replace("º", "°").replace("° ", "°");
    let t = t.trim_end_matches(['?', ' ']);
    let fim = t
        .char_indices()
        .skip(t.starts_with('-') as usize)
        .find(|(_, c)| !c.is_ascii_digit() && !",. ".contains(*c))
        .map(|c| c.0)?;
    let (numero, resto) = t.split_at(fim);
    let (menos, numero) = numero.strip_prefix('-').map_or((1.0, numero), |n| (-1.0, n));
    let v = menos * ler_numero(numero.trim())?;
    // "5 in em cm": o "in" só separa se nenhum dos outros separou
    let (de, para) = [" em ", " para ", " pra ", " to ", "->", "=", " in "]
        .iter()
        .filter_map(|s| resto.split_once(s))
        .find_map(|(a, b)| achar(a).zip(achar(b)))?;
    if de.0 != para.0 || de.2 == para.2 && de.3 == para.3 {
        return None;
    }
    let r = (v + de.3) * de.2 / para.2 - para.3;
    let absurdo = v < 0.0 && de.0 != Temperatura || de.0 == Temperatura && (v + de.3) < 0.0;
    (!absurdo && r.is_finite() && r.abs() < 1e15).then(|| format!("{} {}", escrever(arredondar(r)), para.1[0]))
}
/// Até quatro casas, ou quatro algarismos quando o número é bem pequeno: o resto só atrapalha a leitura.
fn arredondar(v: f64) -> f64 {
    let casas = if v != 0.0 && v.abs() < 0.1 {
        (3.0 - v.abs().log10().floor()).min(8.0)
    } else {
        4.0
    };
    let k = 10f64.powf(casas);
    (v * k).round() / k
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn do_dia_a_dia() {
        for (de, para) in [
            ("36 km/h em m/s", "10 m/s"),
            ("3 kg em libras", "6,6139 lb"),
            ("100f em c", "37,7778 °C"),
            ("-40 °C para °F", "-40 °F"),
            ("25 graus para fahrenheit", "77 °F"),
            ("1,5 milhas em km", "2,414 km"),
            ("5 in em cm", "12,7 cm"),
            ("5 cm in in", "1,9685 pol"),
            ("500 mbps em MB/s", "62,5 MB/s"),
            ("2 TB em GB", "2.048 GB"),
            ("90 min = h", "1,5 h"),
            ("2 xícaras em ml", "480 ml"),
            ("32 psi em bar", "2,2063 bar"),
            ("1 mm em km", "0,000001 km"),
            ("10 m² para pes2", "107,6391 pés²"),
        ] {
            assert_eq!(converter(de).as_deref(), Some(para), "{de}");
        }
    }
    #[test]
    fn o_resto_e_busca() {
        for t in [
            "3 kg",
            "3 kg em",
            "kg em g",
            "3 kg em km",
            "",
            "7 dias para morrer",
            "5 m em m",
            "-3 kg em g",
            "-300 c em k",
            "2 em 1",
            "1 é em g",
        ] {
            assert_eq!(converter(t), None, "{t}");
        }
    }
    #[test]
    fn nenhum_nome_repetido() {
        let mut todos: Vec<&str> = MEDIDAS.iter().flat_map(|m| m.1).copied().collect();
        let n = todos.len();
        todos.sort();
        todos.dedup();
        assert_eq!(todos.len(), n);
    }
}
