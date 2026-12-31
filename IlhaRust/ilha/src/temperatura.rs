//! A temperatura e o uso da placa de vídeo, pelo mesmo caminho do Gerenciador de Tarefas: vale para qualquer marca e
//! não pede administrador. A do processador o Windows só conta a drivers, então não aparece.
use std::time::Instant;
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::LUID;

pub struct Placas(Vec<(u32, LUID)>);

impl Placas {
    pub fn novas() -> Placas {
        let mut e = D3DKMT_ENUMADAPTERS2::default();
        unsafe {
            if D3DKMTEnumAdapters2(&mut e).is_err() || e.NumAdapters == 0 {
                return Placas(vec![]);
            }
            let mut l = vec![D3DKMT_ADAPTERINFO::default(); e.NumAdapters as usize];
            e.pAdapters = l.as_mut_ptr();
            if D3DKMTEnumAdapters2(&mut e).is_err() {
                return Placas(vec![]);
            }
            l.truncate(e.NumAdapters as usize);
            Placas(l.iter().map(|a| (a.hAdapter, a.AdapterLuid)).collect())
        }
    }
    /// Em graus Celsius. Com duas placas, a mais quente é a que está trabalhando.
    pub fn graus(&self) -> Option<f32> {
        let uma = |(a, _): &(u32, LUID)| {
            let mut d = D3DKMT_ADAPTER_PERFDATA::default();
            let mut q = D3DKMT_QUERYADAPTERINFO {
                hAdapter: *a,
                Type: KMTQAITYPE_ADAPTERPERFDATA,
                pPrivateDriverData: &mut d as *mut _ as _,
                PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32,
            };
            let leu = unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_ok();
            // Vem em décimos de grau; placas virtuais e algumas integradas respondem zero
            (leu && (100..1500).contains(&d.Temperature)).then_some(d.Temperature as f32 / 10.0)
        };
        self.0.iter().filter_map(uma).reduce(f32::max)
    }
}
impl Drop for Placas {
    fn drop(&mut self) {
        for (a, _) in &self.0 {
            let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: *a }) };
        }
    }
}

/// Quanto a placa trabalha, pela conta que ela mesma faz do tempo em que cada parte ficou ocupada. O caminho dos
/// contadores do Windows dá o mesmo número, mas carrega o catálogo deles inteiro, uns 6 MB que não voltam.
pub struct Trabalho {
    /// As partes que desenham em 3D: a placa, o número e o tempo ocupado até a última vez.
    partes: Vec<(LUID, u32, i64)>,
    quando: Instant,
}
impl Trabalho {
    /// `None`: esta placa não conta.
    pub fn novo() -> Option<Trabalho> {
        let placas = Placas::novas();
        let mut partes = vec![];
        for (placa, luid) in &placas.0 {
            let Some(r) = perguntar(*luid, D3DKMT_QUERYSTATISTICS_ADAPTER, 0) else { continue };
            let quantas = unsafe { r.AdapterInformation.NodeCount }.min(64);
            let desenha = (0..quantas).filter(|n| em_3d(*placa, *n));
            partes.extend(desenha.filter_map(|n| Some((*luid, n, ocupado(*luid, n)?))));
        }
        (!partes.is_empty()).then(|| Trabalho { partes, quando: Instant::now() })
    }
    /// De 0 a 100, desde a última vez. Vale a parte mais ocupada, como no Gerenciador de Tarefas.
    pub fn medir(&mut self) -> Option<f32> {
        let passou = self.quando.elapsed().as_secs_f64() * 1e7; // o Windows conta em décimos de microssegundo
        self.quando = Instant::now();
        let uma = |(luid, n, antes): &mut (LUID, u32, i64)| {
            let agora = ocupado(*luid, *n)?;
            let andou = agora - std::mem::replace(antes, agora);
            Some((andou as f64 / passou.max(1.0) * 100.0).clamp(0.0, 100.0) as f32)
        };
        self.partes.iter_mut().filter_map(uma).reduce(f32::max)
    }
}
fn perguntar(placa: LUID, tipo: D3DKMT_QUERYSTATISTICS_TYPE, parte: u32) -> Option<D3DKMT_QUERYSTATISTICS_RESULT> {
    unsafe {
        let mut q: D3DKMT_QUERYSTATISTICS = std::mem::zeroed();
        q.Type = tipo;
        q.AdapterLuid = placa;
        q.Anonymous.QueryNode.NodeId = parte;
        // A resposta vem no mesmo bloco da pergunta
        D3DKMTQueryStatistics(&raw mut q).is_ok().then_some(q.QueryResult)
    }
}
fn ocupado(placa: LUID, parte: u32) -> Option<i64> {
    let r = perguntar(placa, D3DKMT_QUERYSTATISTICS_NODE, parte)?;
    Some(unsafe { r.NodeInformation.GlobalInformation.RunningTime })
}
fn em_3d(placa: u32, parte: u32) -> bool {
    unsafe {
        let mut d: D3DKMT_NODEMETADATA = std::mem::zeroed();
        d.NodeOrdinalAndAdapterIndex = parte;
        let mut q = D3DKMT_QUERYADAPTERINFO {
            hAdapter: placa,
            Type: KMTQAITYPE_NODEMETADATA,
            pPrivateDriverData: &raw mut d as _,
            PrivateDriverDataSize: size_of::<D3DKMT_NODEMETADATA>() as u32,
        };
        let tipo = |d: &D3DKMT_NODEMETADATA| {
            let n = d.NodeData;
            n.EngineType
        };
        D3DKMTQueryAdapterInfo(&mut q).is_ok() && tipo(&d) == DXGK_ENGINE_TYPE_3D
    }
}
