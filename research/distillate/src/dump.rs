//! The recorder hook's dump (recorder/distill_dump.rs documents the layout): Open's walk inputs
//! as the decoder built them, the walk's outcome, and the output it wrote.

pub struct Dump {
    pub n: usize,
    pub m: usize,
    pub mark: u32,
    pub bits: u32,
    pub pred: Option<u32>,
    pub ptr_edges: u64,
    pub ptr_spelling: u64,
    pub ptr_inline16: u64,
    pub ptr_lens: u64,
    pub ptr_out_before: u64,
    pub cap_out_before: u64,
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub spelling: Vec<u8>,
    pub inline16: Vec<[u8; 16]>,
    pub lens: Vec<u8>,
    pub out_before: Vec<u8>,
    pub outcome: u32,
    pub crc: u32,
    pub ptr_out: u64,
    pub cap_out: u64,
    pub ptr_next_page: u64,
    #[allow(dead_code)]
    pub cap_next_page: u64,
    pub out_after: Vec<u8>,
}

struct R<'a>(&'a [u8], usize);
impl R<'_> {
    fn take(&mut self, k: usize) -> &[u8] {
        let s = &self.0[self.1..self.1 + k];
        self.1 += k;
        s
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.take(8).try_into().unwrap())
    }
    fn bytes(&mut self) -> Vec<u8> {
        let k = self.u64() as usize;
        self.take(k).to_vec()
    }
    fn words(&mut self) -> Vec<u32> {
        self.bytes().chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect()
    }
}

impl Dump {
    pub fn read(path: &std::path::Path) -> Dump {
        let data = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let mut r = R(&data, 0);
        assert_eq!(r.take(8), b"MZWALK02", "not a walk dump");
        let (n, m, mark, bits, has_pred, pred) = (r.u32(), r.u32(), r.u32(), r.u32(), r.u32(), r.u32());
        let ptr_edges = r.u64();
        let _ptr_extra = r.u64();
        let (ptr_spelling, ptr_inline16, ptr_lens, ptr_out_before, cap_out_before) =
            (r.u64(), r.u64(), r.u64(), r.u64(), r.u64());
        let edges = r.words();
        let extra = r.words();
        let spelling = r.bytes();
        let inline16 = r.bytes().chunks_exact(16).map(|c| c.try_into().unwrap()).collect();
        let lens = r.bytes();
        let out_before = r.bytes();
        let (outcome, crc) = (r.u32(), r.u32());
        let (ptr_out, cap_out, ptr_next_page, cap_next_page) = (r.u64(), r.u64(), r.u64(), r.u64());
        let out_after = r.bytes();
        assert_eq!(r.1, data.len(), "trailing bytes in dump");
        assert_eq!(edges.len(), m as usize);
        Dump {
            n: n as usize,
            m: m as usize,
            mark,
            bits,
            pred: (has_pred != 0).then_some(pred),
            ptr_edges,
            ptr_spelling,
            ptr_inline16,
            ptr_lens,
            ptr_out_before,
            cap_out_before,
            edges,
            extra,
            spelling,
            inline16,
            lens,
            out_before,
            outcome,
            crc,
            ptr_out,
            cap_out,
            ptr_next_page,
            cap_next_page,
            out_after,
        }
    }
}
