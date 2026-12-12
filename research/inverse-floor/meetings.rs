use crate::graph::Graph;
use std::io::Read;
fn number(r: &mut impl Read) -> usize {
    let mut b = [0; 4];
    r.read_exact(&mut b).unwrap();
    u32::from_le_bytes(b) as usize
}
pub struct Meetings {
    pub raw: Vec<u8>,
    pub ends: Vec<usize>,
    pub start_order: Vec<usize>,
    pub end_order: Vec<usize>,
    pub crc: u32,
}
impl Meetings {
    pub fn read(r: &mut impl Read) -> Self {
        let g = Graph::read(r);
        let n = g.n;
        let mut p = Vec::with_capacity(g.hub.len());
        for _ in 0..g.hub.len() {
            let _rank = number(r);
            p.push(number(r));
        }
        for _ in 0..g.term.len() {
            let _width = number(r);
        }
        let mut raw = vec![0; n];
        g.trace(|i, at| {
            let [x, _, _, c] = g.term[i];
            raw[at + g.term[x as usize][2] as usize] = c as u8;
        });
        let mut ends = vec![0];
        let mut at = 0;
        let mut position = vec![0; g.hub.len()];
        let mut q = g.root;
        for i in 0..g.hub.len() {
            position[q] = i;
            let [a, b, c, j] = g.hub[q];
            if at > 0 {
                assert!(raw[at - 1] < raw[at]);
            }
            for t in [a, b, c] {
                at += g.term[t as usize][2] as usize;
            }
            ends.push(at);
            q = j as usize;
        }
        let start_order: Vec<_> = p.iter().map(|&i| position[i]).collect();
        let end_order = start_order
            .iter()
            .map(|&i| if i > 0 { i - 1 } else { p.len() - 1 })
            .collect();
        Self {
            raw,
            ends,
            start_order,
            end_order,
            crc: g.crc,
        }
    }
    pub fn words(&self) -> Vec<&[u8]> {
        self.ends
            .windows(2)
            .map(|w| &self.raw[w[0]..w[1]])
            .collect()
    }
}
