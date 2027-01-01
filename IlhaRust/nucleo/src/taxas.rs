//! Que taxas de atualização oferecer para um monitor.

/// Da maior para a menor, sem as quase iguais (59 e 60), até cinco. A de agora está sempre entre elas.
pub fn oferecer(todas: &[u32], agora: u32) -> Vec<u32> {
    let mut l: Vec<u32> = todas.iter().copied().filter(|t| *t >= 24).collect();
    l.push(agora);
    l.sort_unstable_by(|a, b| b.cmp(a));
    l.dedup();
    let mut r: Vec<u32> = vec![];
    for t in l {
        match r.last().copied() {
            // Das quase iguais fica a de agora; senão, a maior
            Some(u) if u - t <= 1 => {
                if t == agora {
                    *r.last_mut().unwrap() = t;
                }
            }
            _ => r.push(t),
        }
    }
    if let Some(i) = r.iter().position(|t| *t == agora).filter(|i| *i >= 5) {
        r.swap(4, i);
    }
    r.truncate(5);
    r
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn as_que_valem() {
        assert_eq!(oferecer(&[60, 59, 144, 143, 120, 100, 60], 144), [144, 120, 100, 60]);
        assert_eq!(oferecer(&[60, 59], 59), [59]);
        assert_eq!(oferecer(&[240, 200, 180, 165, 144, 120, 60, 50], 60), [240, 200, 180, 165, 60]);
        assert_eq!(oferecer(&[], 60), [60]);
    }
}
