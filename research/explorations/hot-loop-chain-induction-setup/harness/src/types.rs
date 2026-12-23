#![allow(dead_code)]

use std::fs;
use std::path::Path;

pub const INLINE: usize = 16;
pub const LONG: u8 = 255;
pub const FLAT_SPACE: usize = 1 << 19;
pub const FLAT_MASK: u32 = (FLAT_SPACE as u32) - 1;
pub const FLAT_ESC: usize = 8191;
pub const LONG_TABLE: usize = 1024;

#[inline(always)]
pub fn flat_atom(c: u8) -> u32 {
    (FLAT_SPACE as u32) | u32::from(c)
}

#[inline(always)]
pub fn starts(counts: [u32; 256]) -> [u32; 256] {
    let mut s = [0u32; 256];
    let mut acc = 0u32;
    for i in 0..256 {
        s[i] = acc;
        acc += counts[i];
    }
    s
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strip {
    pub from: u32,
    pub to: u32,
    pub width: u32,
    pub byte: u8,
}

impl Strip {
    #[inline(always)]
    pub fn unpack(w: &[u32]) -> Self {
        Strip {
            from: w[0],
            to: w[1],
            width: w[2] >> 8,
            byte: (w[2] & 0xFF) as u8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band(pub u64);

impl Band {
    #[inline(always)]
    pub fn new(end: u32, dst: u32, code: u32) -> Self {
        Band(u64::from(end) | (u64::from(dst) << 20) | (u64::from(code) << 40))
    }
}

pub struct Narrow;

impl Narrow {
    pub const STRIDE: usize = 4;
    pub const BOTTOM: usize = 1;
    #[inline(always)]
    pub fn prev(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 4 + side] & 0xFFFF
    }
    #[inline(always)]
    pub fn next(a: &[u32], id: u32, side: usize) -> u32 {
        a[id as usize * 4 + side] >> 16
    }
    #[inline(always)]
    pub fn set_prev(a: &mut [u32], id: u32, side: usize, to: u32) {
        let w = &mut a[id as usize * 4 + side];
        *w = (*w & 0xFFFF_0000) | to;
    }
    #[inline(always)]
    pub fn set_next(a: &mut [u32], id: u32, side: usize, to: u32) {
        let w = &mut a[id as usize * 4 + side];
        *w = (*w & 0xFFFF) | (to << 16);
    }
}

pub struct FlatSlice<'a> {
    pub v: &'a [u8],
    pub limit: usize,
    pub stop: usize,
}

impl<'a> FlatSlice<'a> {
    #[inline(always)]
    pub fn get(&self, x: u32) -> (usize, usize) {
        let p = (x & FLAT_MASK) as usize;
        let n = (x >> 19) as usize;
        if n >= FLAT_ESC {
            let big = u32::from_le_bytes(self.v[p - 4..p].try_into().unwrap());
            (p, big as usize)
        } else {
            (p, n)
        }
    }
    #[inline(always)]
    pub fn bytes(&self, p: usize, n: usize) -> &[u8] {
        &self.v[p..p + n]
    }
    #[inline(always)]
    pub fn short_array(&self, p: usize) -> [u8; INLINE] {
        self.v[p..p + INLINE].try_into().unwrap()
    }
}

#[inline(always)]
pub fn long_slot(start: u32, end: u32) -> [u8; INLINE] {
    let mut slot = [0; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot
}

#[inline(always)]
pub fn long_word<'a>(slot: &[u8; INLINE], spelling: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &spelling[start..end]
}

#[inline(always)]
pub fn long_hash(bytes: &[u8]) -> u64 {
    let part = |i: usize| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let low = part(0);
    let high = part(bytes.len() - 8);
    let mut h = low ^ high.rotate_left(29) ^ ((bytes.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    h ^= h >> 30;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

#[inline]
pub fn begin_inline_reset(reserve: usize, inline16: &mut Vec<[u8; INLINE]>, lens: &mut Vec<u8>) {
    inline16.clear();
    lens.clear();
    if reserve > inline16.capacity() {
        inline16.reserve_exact(reserve);
        lens.reserve_exact(reserve);
    }
    inline16.resize(256, [0; INLINE]);
    for (b, slot) in inline16.iter_mut().enumerate() {
        slot[0] = b as u8;
    }
    lens.resize(256, 1);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SuffixBand {
    pub dst: u32,
    pub span: u32,
    pub a: u8,
    pub max_j: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InteriorBand {
    pub dst: u32,
    pub span: u32,
    pub code: u32,
}

#[derive(Clone)]
pub struct RleMeta {
    pub enabled: bool,
    pub first: [u32; 256],
    pub valid: bool,
    pub raw_mass: usize,
    pub ret_start: [u32; 257],
    pub suffix_bands: Vec<SuffixBand>,
    pub interior_bands: Vec<InteriorBand>,
}

impl Default for RleMeta {
    fn default() -> Self {
        Self {
            enabled: false,
            first: [0; 256],
            valid: false,
            raw_mass: 0,
            ret_start: [0; 257],
            suffix_bands: Vec::new(),
            interior_bands: Vec::new(),
        }
    }
}

impl RleMeta {
    #[inline]
    pub fn reset(&mut self) {
        self.valid = false;
        self.raw_mass = 0;
        self.suffix_bands.clear();
        self.interior_bands.clear();
    }
}

#[inline(always)]
pub fn swar_u128_has_interior_quartet(arr: [u8; INLINE], len: usize) -> bool {
    let u = u128::from_le_bytes(arr);
    let d = u ^ (u >> 8);
    let q = d | (d >> 8) | (d >> 16);
    let mask_unused = !0u128 << ((len - 4) * 8);
    let qm = q | mask_unused;
    let z = qm.wrapping_sub(0x0101_0101_0101_0101_0101_0101_0101_0101u128)
        & !qm
        & 0x8080_8080_8080_8080_8080_8080_8080_8080u128;
    z != 0
}

#[inline]
pub fn scan_long_word_flags(bytes: &[u8]) -> u8 {
    let len = bytes.len();
    let last = bytes[len - 1];
    let mut suff = 1u8;
    if bytes[len - 2] == last {
        suff = 2;
        if bytes[len - 3] == last {
            suff = 3;
            if bytes[len - 4] == last {
                suff = 4;
            }
        }
    }
    const MASK13: u128 = !0u128 << (13 * 8);
    const LO: u128 = 0x0101_0101_0101_0101_0101_0101_0101_0101;
    const HI: u128 = 0x8080_8080_8080_8080_8080_8080_8080_8080;
    let check16 = |slice: &[u8]| -> bool {
        let u = u128::from_le_bytes(slice.try_into().unwrap());
        let d = u ^ (u >> 8);
        let q = d | (d >> 8) | (d >> 16) | MASK13;
        (q.wrapping_sub(LO) & !q & HI) != 0
    };
    let mut has_int = 0u8;
    let mut i = 0usize;
    let limit = len - 17;
    while i < limit {
        if check16(&bytes[i..i + 16]) {
            has_int = 1;
            break;
        }
        i += 13;
    }
    if has_int == 0 && check16(&bytes[limit..limit + 16]) {
        has_int = 1;
    }
    (has_int << 3) | suff
}

pub struct SetupBlock {
    pub ns: usize,
    pub n: u32,
    pub m: u32,
    pub tape_limit: usize,
    pub thin: [u32; 256],
    pub thick: [u32; 256],
    pub first: [u32; 256],
    pub strips_raw: Vec<u32>,
    pub strips_classic: Vec<u32>,
    pub image_order: Vec<u32>,
}

pub struct AssignBlock {
    pub nodes: u32,
    pub retained: u32,
    pub a: Vec<u32>,
}

pub struct SealBlock {
    pub nodes: u32,
    pub retained: u32,
    pub n: u32,
    pub tape_limit: usize,
    pub tape_stop: usize,
    pub thin: [u32; 256],
    pub a: Vec<u32>,
    pub tape_v: Vec<u8>,
}

pub struct Capture {
    pub setups: Vec<SetupBlock>,
    pub assigns: Vec<AssignBlock>,
    pub seals: Vec<SealBlock>,
}

fn read_u32(data: &[u8], pos: &mut usize) -> u32 {
    let v = u32::from_le_bytes(data[*pos..*pos + 4].try_into().unwrap());
    *pos += 4;
    v
}

pub fn load_capture(path: &Path) -> Capture {
    let data = fs::read(path).unwrap();
    let mut pos = 0usize;
    let mut setups = Vec::new();
    let mut assigns = Vec::new();
    let mut seals = Vec::new();
    while pos < data.len() {
        let tag = &data[pos..pos + 4];
        pos += 4;
        match tag {
            b"SU01" => {
                let ns = read_u32(&data, &mut pos) as usize;
                let n = read_u32(&data, &mut pos);
                let m = read_u32(&data, &mut pos);
                let tape_limit = read_u32(&data, &mut pos) as usize;
                let mut thin = [0u32; 256];
                for v in &mut thin { *v = read_u32(&data, &mut pos); }
                let mut thick = [0u32; 256];
                for v in &mut thick { *v = read_u32(&data, &mut pos); }
                let mut strips_raw = vec![0u32; 3 * ns];
                for v in &mut strips_raw { *v = read_u32(&data, &mut pos); }
                let mut thick_rows = [0u32; 256];
                for sw in strips_raw.chunks_exact(3) {
                    let a = (sw[2] & 0xFF) as usize;
                    thick_rows[a] += sw[2] >> 8;
                }
                let all = std::array::from_fn(|a| thin[a] + thick_rows[a]);
                let first = starts(all);
                let mut write = starts(thick);
                let mut thick_seen = [0u32; 256];
                let mut strips_classic = strips_raw.clone();
                let mut image_order = vec![0u32; ns];
                for i in 0..ns {
                    let sw = &mut strips_classic[3 * i..3 * i + 3];
                    let a = (sw[2] & 0xFF) as usize;
                    let w = sw[2] >> 8;
                    sw[1] += first[a] + thick_seen[a];
                    thick_seen[a] += w;
                    image_order[write[a] as usize] = i as u32;
                    write[a] += 1;
                }
                setups.push(SetupBlock {
                    ns, n, m, tape_limit, thin, thick, first, strips_raw, strips_classic, image_order,
                });
            }
            b"AS01" => {
                let nodes = read_u32(&data, &mut pos);
                let retained = read_u32(&data, &mut pos);
                let mut a = vec![0u32; 4 * nodes as usize];
                for v in &mut a { *v = read_u32(&data, &mut pos); }
                assigns.push(AssignBlock { nodes, retained, a });
            }
            b"SL01" => {
                let nodes = read_u32(&data, &mut pos);
                let retained = read_u32(&data, &mut pos);
                let n = read_u32(&data, &mut pos);
                let tape_limit = read_u32(&data, &mut pos) as usize;
                let tape_stop = read_u32(&data, &mut pos) as usize;
                let tlen = read_u32(&data, &mut pos) as usize;
                let mut thin = [0u32; 256];
                for v in &mut thin { *v = read_u32(&data, &mut pos); }
                let mut a = vec![0u32; 4 * nodes as usize];
                for v in &mut a { *v = read_u32(&data, &mut pos); }
                let tape_v = data[pos..pos + tlen].to_vec();
                pos += tlen;
                seals.push(SealBlock { nodes, retained, n, tape_limit, tape_stop, thin, a, tape_v });
            }
            _ => panic!("bad tag at {pos}"),
        }
    }
    Capture { setups, assigns, seals }
}

pub struct SealOut {
    pub cursors: [usize; 256],
    pub bands: Vec<Band>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub spelling: Vec<u8>,
    pub rle_meta: RleMeta,
}

impl SealOut {
    pub fn new() -> Self {
        Self {
            cursors: [0; 256],
            bands: Vec::with_capacity(8192),
            inline16: Vec::with_capacity(4096),
            lens: Vec::with_capacity(4096),
            spelling: Vec::with_capacity(48 * 1024),
            rle_meta: RleMeta::default(),
        }
    }
    pub fn reset(&mut self) {
        self.cursors = [0; 256];
        self.bands.clear();
        self.spelling.clear();
        self.rle_meta.reset();
    }
}
