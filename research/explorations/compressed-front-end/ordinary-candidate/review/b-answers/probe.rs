//! (reviewer's copy only) what the changed inner functions leave, for a caller outside the crate
use super::*;
use crate::block::{CompactSymbols, SymBuf};
use crate::bwt::{ForcedOpenCells, InverseBwt, OpenCells, RunsInvertResult, Segmented};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Front {
    pub res: Result<usize, String>,
    pub recs: Vec<u16>,
    pub counts: Vec<u32>,
    pub len: usize,
    pub trusted: bool,
    pub injective: bool,
}

#[derive(Default)]
pub struct P {
    runs: Runs,
    syms: SymBuf,
    tt: TVector,
    rle: Vec<crate::rle::Run>,
    open: OpenCells,
    forced: ForcedOpenCells,
    seg: Segmented,
    out: Vec<u8>,
    list: Vec<crate::rle::Run>,
}

pub const NEW: bool = IS_NEW;

fn call(b: &mut CompactSymbols, r: &mut Runs, k: Kernels, which: bool) -> Result<usize, String> {
    CALL
}

impl P {
    /// The front of a block, in the buffer that the last block had. `junk` fills what is free behind the symbols.
    #[allow(clippy::too_many_arguments)]
    pub fn front(&mut self, bytes: &[u8], pos256: &[u32], seq: &[u8; 256], eob: u16, max_len: usize, cap: usize, junk: Option<u8>, scalar: bool, which: bool) -> Front {
        let mut syms = std::mem::take(&mut self.syms);
        syms.clear();
        if syms.bytes.capacity() < cap || syms.bytes.capacity() > 2 * cap + 4096 {
            syms.bytes = Vec::with_capacity(cap);
        }
        if let Some(j) = junk {
            let c = syms.bytes.capacity();
            syms.bytes.resize(c, j);
            syms.bytes.clear();
        }
        syms.bytes.extend_from_slice(bytes);
        syms.pos256.extend_from_slice(pos256);
        let mut b = CompactSymbols { crc: 0, orig_ptr: 0, seq_to_unseq: *seq, syms, eob, max_len };
        let k = if scalar { Kernels::scalar() } else { Kernels::detect() };
        let res = call(&mut b, &mut self.runs, k, which);
        assert!(b.syms.bytes == bytes && b.syms.pos256 == pos256, "the symbols were changed");
        self.syms = b.syms;
        Front {
            res,
            recs: self.runs.runs.clone(),
            counts: self.runs.counts.to_vec(),
            len: self.runs.len,
            trusted: self.runs.trusted,
            injective: self.runs.injective,
        }
    }
    /// The table of the last front's records
    pub fn fill(&mut self, n: usize) -> (bool, &[u32]) {
        let ok = fill(&self.runs, n, &mut self.tt, Kernels::detect());
        (ok, &self.tt.0)
    }
    /// The last front's block inverted: 0 `OpenCells::invert_runs`, 1 its `invert_and_unrle_runs`, 2 and 3 with `ForcedOpenCells`, 4 `Segmented`
    pub fn invert(&mut self, n: usize, p: u32, how: u8) -> (String, &[u8]) {
        let k = Kernels::detect();
        let (r, out) = (&self.runs, &mut self.out);
        let what = |x: RunsInvertResult| match x {
            RunsInvertResult::FinishedCrc(c) => format!("crc {c:08x}"),
            RunsInvertResult::Inverted => "inverted".into(),
            RunsInvertResult::NotHandled => "not handled".into(),
        };
        let s = match how {
            0 => format!("{}", self.open.invert_runs(r, n, p, out, k)),
            1 => what(self.open.invert_and_unrle_runs(r, n, p, out, &mut self.list, k)),
            2 => format!("{}", self.forced.invert_runs(r, n, p, out, k)),
            3 => what(self.forced.invert_and_unrle_runs(r, n, p, out, &mut self.list, k)),
            _ => format!("{}", self.seg.invert_runs(r, n, p, out, k)),
        };
        if s == "not handled" || s == "false" {
            self.out.clear();
        }
        (s, &self.out)
    }
    pub fn find_runs(&mut self, rle: &[u8]) -> (String, &[(u32, u8, u8)]) {
        let r = crate::rle::find_runs(rle, &mut self.rle, Kernels::detect());
        (format!("{r:?}"), &self.rle)
    }
    /// `find_runs` into a list with `room` free
    pub fn find_runs_in(&mut self, rle: &[u8], room: usize) -> (String, &[(u32, u8, u8)]) {
        self.rle = Vec::with_capacity(room);
        self.find_runs(rle)
    }
}
