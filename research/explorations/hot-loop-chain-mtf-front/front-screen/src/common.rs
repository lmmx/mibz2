//! The types the copied kernels name, with the fields `front_avx2_u8` reads and writes.
pub const CAP: u32 = 127;

pub mod block {
    pub struct CompactSymbols {
        pub seq_to_unseq: [u8; 256],
        pub eob: u16,
        pub max_len: usize,
    }
}

#[derive(Clone)]
pub struct Runs {
    pub runs: Vec<u16>,
    pub counts: [u32; 256],
    #[cfg(test)]
    pub per: [u32; 256],
    pub lit: Vec<u64>,
    pub one: Vec<u64>,
    pub trusted: bool,
    pub len: usize,
    pub injective: bool,
}

impl Default for Runs {
    fn default() -> Self {
        Runs {
            runs: Vec::new(),
            counts: [0; 256],
            #[cfg(test)]
            per: [0; 256],
            lit: Vec::new(),
            one: Vec::new(),
            trusted: false,
            len: 0,
            injective: false,
        }
    }
}

impl Runs {
    /// What a consumer reads after the front: records, counts, length, flags
    pub fn same(&self, o: &Runs) -> bool {
        self.runs == o.runs
            && self.counts == o.counts
            && self.trusted == o.trusted
            && self.len == o.len
            && self.injective == o.injective
    }
}
