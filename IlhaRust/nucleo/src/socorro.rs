//! O que fazer quando o PC trava: quais programas mostrar, em que ordem, e quais nunca oferecer para fechar.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Processo {
    pub pid: u32,
    pub caminho: String,
    /// De todo o processador, de 0 a 100.
    pub cpu: f32,
    pub memoria: u64,
}
/// Um programa, com todos os processos dele juntos.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Programa {
    pub caminho: String,
    pub pids: Vec<u32>,
    pub cpu: f32,
    pub memoria: u64,
    pub com_janela: bool,
    pub travado: bool,
    /// Já não está aberto, mas continua na lista para as outras linhas não mudarem de lugar.
    pub fechado: bool,
}
pub const QUANTOS: usize = 6;

/// Sem estes o Windows para, sai da conta ou fica sem proteção.
const DO_WINDOWS: [&str; 24] = [
    "csrss",
    "wininit",
    "winlogon",
    "services",
    "lsass",
    "lsaiso",
    "smss",
    "svchost",
    "dwm",
    "fontdrvhost",
    "sihost",
    "ctfmon",
    "conhost",
    "audiodg",
    "explorer",
    "logonui",
    "taskhostw",
    "runtimebroker",
    "dllhost",
    "spoolsv",
    "msmpeng",
    "nissrv",
    "securityhealthservice",
    "taskmgr",
];
/// Não se oferece para fechar. `windows`: a pasta dele.
pub fn protegido(caminho: &str, windows: &str, com_janela: bool) -> bool {
    let c = caminho.to_lowercase();
    let nome = c.rsplit('\\').next().unwrap_or(&c).trim_end_matches(".exe");
    let dele = !windows.is_empty() && c.starts_with(&format!("{}\\", windows.to_lowercase().trim_end_matches('\\')));
    !c.contains('\\') || DO_WINDOWS.contains(&nome) || dele && !com_janela
}
/// Os que pararam de responder primeiro; depois, os que mais pesam. `total`: a memória do PC.
pub fn escolher(todos: &[Processo], com_janela: &[u32], travados: &[u32], windows: &str, total: u64) -> Vec<Programa> {
    let mut l: Vec<Programa> = vec![];
    for p in todos {
        let i = l.iter().position(|x| x.caminho.eq_ignore_ascii_case(&p.caminho)).unwrap_or_else(|| {
            l.push(Programa {
                caminho: p.caminho.clone(),
                ..Default::default()
            });
            l.len() - 1
        });
        let x = &mut l[i];
        x.pids.push(p.pid);
        x.cpu += p.cpu;
        x.memoria += p.memoria;
        x.com_janela |= com_janela.contains(&p.pid);
        x.travado |= travados.contains(&p.pid);
    }
    l.retain(|p| !protegido(&p.caminho, windows, p.com_janela || p.travado));
    let peso = |p: &Programa| p.cpu + p.memoria as f32 / total.max(1) as f32 * 100.0;
    l.sort_by(|a, b| b.travado.cmp(&a.travado).then(peso(b).total_cmp(&peso(a))));
    l
}
/// Os números novos nas mesmas linhas: quem vai clicar em Fechar não pode ver a lista trocar embaixo do mouse.
/// Só um programa que travou agora entra, no fim.
pub fn renovar(antes: &[Programa], agora: Vec<Programa>) -> Vec<Programa> {
    if antes.is_empty() {
        return agora.into_iter().take(QUANTOS).collect();
    }
    let achar = |c: &str| agora.iter().find(|a| a.caminho.eq_ignore_ascii_case(c));
    let mut l: Vec<Programa> = antes
        .iter()
        .map(|a| match achar(&a.caminho) {
            Some(n) => n.clone(),
            None => Programa {
                caminho: a.caminho.clone(),
                fechado: true,
                ..Default::default()
            },
        })
        .collect();
    let novos = agora
        .iter()
        .filter(|a| a.travado && !antes.iter().any(|x| x.caminho.eq_ignore_ascii_case(&a.caminho)));
    l.extend(novos.cloned());
    l
}
/// "Não responde  ·  12% do processador  ·  1,4 GB"
pub fn detalhe(p: &Programa) -> String {
    if p.fechado {
        return "Fechado".into();
    }
    let mb = p.memoria as f64 / 1048576.0;
    let memoria = if mb >= 1000.0 {
        format!("{:.1} GB", mb / 1024.0).replace('.', ",")
    } else {
        format!("{mb:.0} MB")
    };
    let resto = format!("{:.0}% do processador, {memoria}", p.cpu.clamp(0.0, 100.0));
    if p.travado {
        format!("Não responde. {resto}")
    } else {
        resto
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn p(pid: u32, caminho: &str, cpu: f32, mb: u64) -> Processo {
        Processo {
            pid,
            caminho: caminho.into(),
            cpu,
            memoria: mb << 20,
        }
    }
    const W: &str = r"C:\Windows";
    #[test]
    fn o_travado_vem_primeiro_e_os_iguais_se_juntam() {
        let l = [
            p(1, r"C:\a\nav.exe", 20.0, 500),
            p(2, r"C:\A\Nav.exe", 10.0, 500),
            p(3, r"C:\b\editor.exe", 1.0, 50),
            p(4, r"C:\Windows\System32\svchost.exe", 90.0, 900),
            p(5, r"C:\Windows\explorer.exe", 50.0, 900),
        ];
        let r = escolher(&l, &[1, 3, 5], &[3, 5], W, 16 << 30);
        assert_eq!(r.iter().map(|p| p.pids.clone()).collect::<Vec<_>>(), [vec![3], vec![1, 2]]);
        assert!(r[0].travado && r[1].cpu == 30.0);
    }
    #[test]
    fn do_windows_so_com_janela() {
        assert!(protegido(r"C:\Windows\System32\algo.exe", W, false) && !protegido(r"c:\windows\system32\notepad.exe", W, true));
        assert!(protegido(r"C:\Windows\System32\dwm.exe", W, true) && !protegido(r"C:\WindowsApps\x.exe", W, false));
        assert!(protegido("", W, true) && protegido("Registry", W, true));
    }
    #[test]
    fn as_linhas_nao_trocam_de_lugar() {
        let g = |c: &str, cpu, travado| Programa {
            caminho: c.into(),
            cpu,
            travado,
            ..Default::default()
        };
        let antes = vec![g("a", 9.0, false), g("b", 5.0, false)];
        let r = renovar(&antes, vec![g("d", 99.0, false), g("c", 1.0, true), g("b", 50.0, false)]);
        assert_eq!(
            r.iter().map(|p| (p.caminho.as_str(), p.fechado)).collect::<Vec<_>>(),
            [("a", true), ("b", false), ("c", false)]
        );
        assert_eq!(renovar(&[], (0..9).map(|i| g(&i.to_string(), 0.0, false)).collect()).len(), QUANTOS);
    }
    #[test]
    fn numeros() {
        let mut x = Programa {
            cpu: 12.4,
            memoria: 1434 << 20,
            travado: true,
            ..Default::default()
        };
        assert_eq!(detalhe(&x), "Não responde. 12% do processador, 1,4 GB");
        x.travado = false;
        x.memoria = 90 << 20;
        assert_eq!(detalhe(&x), "12% do processador, 90 MB");
    }
}
