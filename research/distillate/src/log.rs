//! Writes the `dstl 1` access log (research/projectors/FORMAT.md).

pub const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
pub struct Rec {
    pub addr: u64,
    pub dep: u32,
    pub size: u16,
    pub kind: u8,
    pub stage: u8,
}

pub struct Region {
    pub name: &'static str,
    pub base: u64,
    pub bytes: u64,
}

pub struct Log {
    pub meta: Vec<(String, String)>,
    pub regions: Vec<Region>,
    pub stages: Vec<&'static str>,
    pub recs: Vec<Rec>,
}

impl Log {
    pub fn new(stages: &[&'static str]) -> Log {
        Log { meta: vec![], regions: vec![], stages: stages.to_vec(), recs: Vec::with_capacity(1 << 22) }
    }
    pub fn region(&mut self, name: &'static str, base: u64, bytes: u64) -> u8 {
        self.regions.push(Region { name, base, bytes });
        (self.regions.len() - 1) as u8
    }
    pub fn meta(&mut self, k: &str, v: impl ToString) {
        self.meta.push((k.to_string(), v.to_string()));
    }
    #[inline]
    fn push(&mut self, region: u8, off: usize, size: usize, kind: u8, stage: u8, dep: u32) -> u32 {
        debug_assert!(size > 0 && size <= u16::MAX as usize);
        let r = &self.regions[region as usize];
        assert!(
            (off + size) as u64 <= r.bytes,
            "{} access {off}+{size} past {}",
            r.name,
            r.bytes
        );
        assert!(dep == NONE || (dep as usize) < self.recs.len() && self.recs[dep as usize].kind == 0);
        self.recs.push(Rec { addr: r.base + off as u64, dep, size: size as u16, kind, stage });
        (self.recs.len() - 1) as u32
    }
    /// a load; its index, for the accesses whose addresses it determines
    #[inline]
    pub fn ld(&mut self, region: u8, off: usize, size: usize, stage: u8, dep: u32) -> u32 {
        self.push(region, off, size, 0, stage, dep)
    }
    #[inline]
    pub fn st(&mut self, region: u8, off: usize, size: usize, stage: u8, dep: u32) {
        self.push(region, off, size, 1, stage, dep);
    }
    /// a block copy, as `chunk`-byte loads and stores (memcpy's shape, not its exact instructions)
    #[allow(clippy::too_many_arguments)]
    pub fn copy(&mut self, from: (u8, usize), to: (u8, usize), len: usize, chunk: usize, stage: u8, dep: u32) {
        let mut i = 0;
        while i < len {
            let k = chunk.min(len - i);
            self.ld(from.0, from.1 + i, k, stage, dep);
            self.st(to.0, to.1 + i, k, stage, dep);
            i += k;
        }
    }
    pub fn fill(&mut self, to: (u8, usize), len: usize, chunk: usize, stage: u8) {
        let mut i = 0;
        while i < len {
            let k = chunk.min(len - i);
            self.st(to.0, to.1 + i, k, stage, NONE);
            i += k;
        }
    }
    pub fn scan(&mut self, from: (u8, usize), len: usize, chunk: usize, stage: u8) {
        let mut i = 0;
        while i < len {
            let k = chunk.min(len - i);
            self.ld(from.0, from.1 + i, k, stage, NONE);
            i += k;
        }
    }
    pub fn write(&self, path: &std::path::Path) -> std::io::Result<()> {
        use std::io::Write;
        let mut w = std::io::BufWriter::new(std::fs::File::create(path)?);
        writeln!(w, "dstl 1")?;
        for (k, v) in &self.meta {
            writeln!(w, "meta {k} {v}")?;
        }
        for (i, r) in self.regions.iter().enumerate() {
            writeln!(w, "region {i} {} {:#x} {}", r.name, r.base, r.bytes)?;
        }
        for (i, s) in self.stages.iter().enumerate() {
            writeln!(w, "stage {i} {s}")?;
        }
        writeln!(w, "records {}", self.recs.len())?;
        writeln!(w, "end")?;
        for r in &self.recs {
            w.write_all(&r.addr.to_le_bytes())?;
            w.write_all(&r.dep.to_le_bytes())?;
            w.write_all(&r.size.to_le_bytes())?;
            w.write_all(&[r.kind, r.stage])?;
        }
        w.flush()
    }
}
