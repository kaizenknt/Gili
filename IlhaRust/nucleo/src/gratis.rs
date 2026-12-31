//! Os jogos que a Epic está dando e as promoções da Steam, das listas públicas das duas lojas.
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Jogo {
    pub nome: String,
    pub link: String,
    /// "até 2/1", "a partir de 2/1", "-75%  R$ 24,99".
    pub detalhe: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ofertas {
    pub gratis: Vec<Jogo>,
    pub logo: Vec<Jogo>,
    pub steam: Vec<Jogo>,
}
pub const EPIC: &str = "https://store.epicgames.com/pt-BR/free-games";

/// `agora`: no formato das datas da loja, `2026-12-29T17:00:00`. Devolve os de agora e os próximos.
pub fn da_epic(json: &str, agora: &str) -> Option<(Vec<Jogo>, Vec<Jogo>)> {
    let v: Value = serde_json::from_str(json).ok()?;
    let (mut ja, mut logo) = (vec![], vec![]);
    let dia = |t: &str| Some(format!("{}/{}", t.get(8..10)?.trim_start_matches('0'), t.get(5..7)?.trim_start_matches('0')));
    for e in v["data"]["Catalog"]["searchStore"]["elements"].as_array()? {
        let Some(nome) = e["title"].as_str().filter(|n| !n.is_empty()) else { continue };
        let paginas = ["offerMappings", "/catalogNs/mappings"].iter().find_map(|c| {
            let l = if c.starts_with('/') { e.pointer(c)? } else { &e[*c] };
            l.as_array()?.iter().find_map(|m| m["pageSlug"].as_str()).map(String::from)
        });
        let pagina = paginas.or_else(|| e["productSlug"].as_str().map(|s| s.trim_end_matches("/home").to_string()));
        let certa = |s: &String| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
        let link = pagina.filter(certa).map_or(EPIC.to_string(), |p| format!("https://store.epicgames.com/pt-BR/p/{p}"));
        let datas = |qual: &str| -> Option<(String, String)> {
            let grupos = e["promotions"][qual].as_array()?;
            let todas = grupos.iter().filter_map(|g| g["promotionalOffers"].as_array()).flatten();
            let de_graca = todas.filter(|o| o["discountSetting"]["discountPercentage"].as_i64() == Some(0));
            let texto = |o: &Value, c: &str| o[c].as_str().map(String::from);
            de_graca.filter_map(|o| Some((texto(o, "startDate")?, texto(o, "endDate")?))).next()
        };
        let um = |detalhe: Option<String>| Jogo {
            nome: nome.into(),
            link: link.clone(),
            detalhe: detalhe.unwrap_or_default(),
        };
        if let Some((de, ate)) = datas("promotionalOffers").filter(|d| d.0.as_str() <= agora && agora < d.1.as_str()) {
            let _ = de;
            ja.push(um(dia(&ate).map(|d| format!("até {d}"))));
        } else if let Some((de, _)) = datas("upcomingPromotionalOffers").filter(|d| agora < d.0.as_str()) {
            logo.push(um(dia(&de).map(|d| format!("a partir de {d}"))));
        }
    }
    Some((ja, logo))
}
pub fn da_steam(json: &str) -> Option<Vec<Jogo>> {
    let v: Value = serde_json::from_str(json).ok()?;
    let mut vistos = vec![];
    let um = |i: &Value| {
        let (id, nome) = (i["id"].as_u64()?, i["name"].as_str()?);
        let desconto = i["discount_percent"].as_u64().filter(|d| *d > 0)?;
        let preco = i["final_price"].as_u64()?;
        if vistos.contains(&id) {
            return None;
        }
        vistos.push(id);
        let preco = match preco {
            0 => "grátis".into(),
            p => format!("R$ {},{:02}", p / 100, p % 100),
        };
        Some(Jogo {
            nome: nome.into(),
            link: format!("https://store.steampowered.com/app/{id}"),
            detalhe: format!("-{desconto}%  {preco}"),
        })
    };
    Some(v["specials"]["items"].as_array()?.iter().filter_map(um).take(6).collect())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn epic() {
        let promo = |de: &str, ate: &str, p: i32| {
            format!(r#"[{{"promotionalOffers":[{{"startDate":"{de}T16:00:00.000Z","endDate":"{ate}T16:00:00.000Z","discountSetting":{{"discountPercentage":{p}}}}}]}}]"#)
        };
        let j = format!(
            r#"{{"data":{{"Catalog":{{"searchStore":{{"elements":[
            {{"title":"A","productSlug":"a-jogo/home","offerMappings":[],"promotions":{{"promotionalOffers":{},"upcomingPromotionalOffers":[]}}}},
            {{"title":"B","productSlug":null,"offerMappings":[{{"pageSlug":"b-123"}}],"promotions":{{"promotionalOffers":[],"upcomingPromotionalOffers":{}}}}},
            {{"title":"C","productSlug":"../x","promotions":{{"promotionalOffers":{},"upcomingPromotionalOffers":[]}}}},
            {{"title":"D","promotions":null}}]}}}}}}}}"#,
            promo("2026-12-25", "2027-01-02", 0),
            promo("2027-01-02", "2027-01-09", 0),
            promo("2026-12-25", "2027-01-02", 50)
        );
        let (ja, logo) = da_epic(&j, "2026-12-29T17:00:00").unwrap();
        assert_eq!((ja.len(), logo.len()), (1, 1));
        assert_eq!(
            (ja[0].link.as_str(), ja[0].detalhe.as_str()),
            ("https://store.epicgames.com/pt-BR/p/a-jogo", "até 2/1")
        );
        assert_eq!(
            (logo[0].link.as_str(), logo[0].detalhe.as_str()),
            ("https://store.epicgames.com/pt-BR/p/b-123", "a partir de 2/1")
        );
        assert!(da_epic("{}", "").is_none() && da_epic("x", "").is_none());
    }
    #[test]
    fn steam() {
        let j = r#"{"specials":{"items":[{"id":7,"name":"X","discount_percent":75,"final_price":2499},{"id":7,"name":"X","discount_percent":75,"final_price":2499},{"id":8,"name":"Y","discount_percent":0,"final_price":1}]}}"#;
        let l = da_steam(j).unwrap();
        assert_eq!(
            (l.len(), l[0].detalhe.as_str(), l[0].link.as_str()),
            (1, "-75%  R$ 24,99", "https://store.steampowered.com/app/7")
        );
    }
}
