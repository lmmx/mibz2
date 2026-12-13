"""Build isolated fat-LTO overlay binaries in target/elastic-simd-boundary-stealing without editing src/."""

import shutil
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
POOL_PROBE_DIR = ROOT / "research" / "composition-probes" / "pool-vs-reader-regime"
OUT = ROOT / "target" / "elastic-simd-boundary-stealing"
OUT.mkdir(parents=True, exist_ok=True)

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
    "--cfg",
    'feature="pooled-division"',
]


def call(args):
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str):
    text = path.read_text()
    cnt = text.count(old)
    if cnt != 1:
        raise ValueError(f"{path}: expected 1 match for snippet, got {cnt}:\n{old[:160]}")
    path.write_text(text.replace(old, new))


def between(path: Path, start: str, end: str, replacement: str):
    text = path.read_text()
    i = text.index(start)
    j = text.index(end, i)
    path.write_text(text[:i] + replacement + text[j:])


def prepare_tree(name: str) -> Path:
    dst = OUT / f"src-{name}"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(ROOT / "src", dst)
    return dst


def patch_ews_modules(src: Path):
    """Install discovery.rs, sym_u8.rs, ews.rs and minimal private hooks into the isolated copy of src/."""
    for mod in ("discovery.rs", "sym_u8.rs", "ews.rs"):
        shutil.copy(PROBE_DIR / mod, src / mod)

    # 1. huff.rs: add Patches::flush_u8 and Huff::decode_run_u8 (identical LUT loop, zero u8->u16 widening).
    huff = src / "huff.rs"
    swap(
        huff,
        """    /// Append the staged `chunk` to `syms` as `u16`, restoring each `256`
    #[inline(never)]
    fn flush(&mut self, chunk: &[u8], syms: &mut Vec<u16>) {
        let base = syms.len();
        syms.extend(chunk.iter().map(|&b| u16::from(b)));
        for &p in &self.pos[..self.len] {
            syms[base + p as usize] = 256;
        }
        self.len = 0;
    }""",
        """    /// Append the staged `chunk` to `syms` as `u16`, restoring each `256`
    #[inline(never)]
    fn flush(&mut self, chunk: &[u8], syms: &mut Vec<u16>) {
        let base = syms.len();
        syms.extend(chunk.iter().map(|&b| u16::from(b)));
        for &p in &self.pos[..self.len] {
            syms[base + p as usize] = 256;
        }
        self.len = 0;
    }

    /// Append the staged `chunk` directly to `syms` as `u8`, recording rare `256` positions.
    #[inline(never)]
    fn flush_u8(&mut self, chunk: &[u8], syms: &mut Vec<u8>, patches_256: &mut Vec<u32>) {
        let base = syms.len() as u32;
        syms.extend_from_slice(chunk);
        if self.len != 0 {
            for &p in &self.pos[..self.len] {
                patches_256.push(base + p as u32);
            }
            self.len = 0;
        }
    }""",
    )
    huff_text = huff.read_text()
    # Extract `decode_run` verbatim and generate `decode_run_u8` writing directly to Vec<u8> + Vec<u32>.
    dr_start = huff_text.index("    #[allow(clippy::too_many_arguments)]\n    #[inline(always)]\n    pub(crate) fn decode_run(")
    dr_end = huff_text.index("    #[cold]\n    #[inline(never)]\n    fn decode_entry_slow(", dr_start)
    dr_src = huff_text[dr_start:dr_end]
    dr_u8 = (
        dr_src.replace(
            "pub(crate) fn decode_run(",
            "pub(crate) fn decode_run_u8(",
        )
        .replace(
            "syms: &mut Vec<u16>,",
            "syms: &mut Vec<u8>,\n        patches_256: &mut Vec<u32>,",
        )
        .replace(
            "patches.flush(&chunk[..at], syms);\n                    syms.push(s);",
            "patches.flush_u8(&chunk[..at], syms, patches_256);",
        )
        .replace(
            "patches.flush(&chunk[..ck], syms);",
            "patches.flush_u8(&chunk[..ck], syms, patches_256);",
        )
    )
    assert dr_u8 != dr_src and "decode_run_u8" in dr_u8 and "flush_u8" in dr_u8
    huff.write_text(huff_text[:dr_end] + "\n" + dr_u8 + "\n" + huff_text[dr_end:])

    # 2. block.rs: add decode_runs_u8 + read_item_u8_raw returning crate::sym_u8::ItemU8.
    blk = src / "block.rs"
    blk_addon = """
#[inline(always)]
fn decode_runs_u8_inner(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    mut r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut Vec<u8>,
    patches_256: &mut Vec<u32>,
) -> (Result<(), ErrorKind>, Reg) {
    let data_len = data.len();
    let mut ck = 0usize;
    patches.clear();
    for &(g, n) in runs {
        let mut rem = n as usize;
        let t = &tables[g as usize];
        while rem > 0 {
            let need = rem * 125 + 16;
            let (take, check_overran) = if r.pos.saturating_add(need) <= data_len {
                (rem, false)
            } else {
                let safe_m = data_len.saturating_sub(r.pos.saturating_add(16)) / 125;
                if safe_m >= 1 {
                    (safe_m, false)
                } else {
                    (1, true)
                }
            };
            match t.decode_run_u8(&mut r, data, chunk, patches, &mut ck, syms, patches_256, take * GROUP) {
                Ok(true) => return (Ok(()), r),
                Ok(false) => {}
                Err(err) => return (Err(err), r),
            }
            if check_overran && r.pos > data_len && r.overran(data) {
                return (Err(ErrorKind::Truncated), r);
            }
            rem -= take;
        }
    }
    (Err(ErrorKind::SelectorOverrun), r)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_runs_u8_bmi2(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut Vec<u8>,
    patches_256: &mut Vec<u32>,
) -> (Result<(), ErrorKind>, Reg) {
    decode_runs_u8_inner(tables, runs, r, data, chunk, patches, syms, patches_256)
}

fn decode_runs_u8(
    tables: &[Huff; MAX_GROUPS],
    runs: &[(u8, u16)],
    r: Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    syms: &mut Vec<u8>,
    patches_256: &mut Vec<u32>,
) -> (Result<(), ErrorKind>, Reg) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        return unsafe {
            decode_runs_u8_bmi2(tables, runs, r, data, chunk, patches, syms, patches_256)
        };
    }
    decode_runs_u8_inner(tables, runs, r, data, chunk, patches, syms, patches_256)
}

pub(crate) fn read_item_u8_raw(
    br: &mut Bits,
    level: u32,
    mut syms: Vec<u8>,
    mut patches_256: Vec<u32>,
    scratch: &mut ScanScratch,
) -> Result<crate::sym_u8::ItemU8, (ErrorKind, Vec<u8>, Vec<u32>)> {
    macro_rules! fail {
        ($k:expr) => {
            return Err(($k, syms, patches_256))
        };
    }
    let magic = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
    if magic == END_MAGIC {
        return Ok(crate::sym_u8::ItemU8::End(br.bits(32)));
    }
    if magic != BLOCK_MAGIC {
        fail!(ErrorKind::BadBlockMagic);
    }
    let crc = br.bits(32);
    if br.bit() {
        fail!(ErrorKind::Randomised);
    }
    let orig_ptr = br.bits(24);
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        fail!(ErrorKind::BadOrigPtr);
    }
    let (data, mut r) = br.parts();
    let in_use16 = r.bits(data, 16) as u16;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let mut w = (r.bits(data, 16) as u16).reverse_bits();
            let base_b = (i * 16) as u8;
            while w != 0 {
                let tz = w.trailing_zeros() as u8;
                w &= w - 1;
                seq_to_unseq[n_in_use] = base_b + tz;
                n_in_use += 1;
            }
        }
    }
    if n_in_use == 0 {
        br.set(r);
        fail!(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(data, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        br.set(r);
        fail!(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(data, 15) as usize;
    if n_sel < 1 {
        br.set(r);
        fail!(ErrorKind::BadSelectors);
    }
    let (n_runs, used_groups) =
        match read_selectors(&mut r, data, n_groups, n_sel, &mut scratch.runs) {
            Ok(v) => v,
            Err(k) => {
                br.set(r);
                fail!(k);
            }
        };
    let build_pairs = n_sel >= PAIR_GATE_SEL;
    let build_triples = n_sel >= TRIPLE_GATE_SEL;
    let mut lens = [0u8; MAX_ALPHA];
    for g in 0..n_groups {
        if let Err(k) = read_lengths(&mut r, data, &mut lens[..alpha]) {
            br.set(r);
            fail!(k);
        }
        if (used_groups >> g) & 1 != 0 {
            scratch.tables[g].build_into(&lens[..alpha], build_pairs, build_triples);
        }
    }
    let eob = (alpha - 1) as u16;
    syms.clear();
    patches_256.clear();
    // Reserve ~128 KiB initially (fits typical Wikidata ~58 KiB without over-allocating 900 KiB per stolen packet!)
    if syms.capacity() < 131_072 {
        syms.reserve(131_072);
    }
    let (res, r) = decode_runs_u8(
        &scratch.tables,
        &scratch.runs[..n_runs],
        r,
        data,
        &mut scratch.chunk,
        &mut scratch.patches,
        &mut syms,
        &mut patches_256,
    );
    br.set(r);
    if let Err(err) = res {
        fail!(err);
    }
    Ok(crate::sym_u8::ItemU8::Block(crate::sym_u8::SymbolsU8 {
        crc,
        orig_ptr,
        seq_to_unseq,
        syms,
        patches_256,
        eob,
        max_len,
    }))
}
"""
    with blk.open("a") as f:
        f.write(blk_addon)

    # 3. runs.rs: expose STEPS_PUB, second_pub, front_fast_pub, takes_runs_u8, and crate-visible fields.
    runs = src / "runs.rs"
    swap(
        runs,
        "    runs: Vec<u16>,",
        "    pub(crate) runs: Vec<u16>,",
    )
    swap(
        runs,
        "    counts: [u32; 256],",
        "    pub(crate) counts: [u32; 256],",
    )
    swap(
        runs,
        "    lit: Vec<u64>,\n    one: Vec<u64>,",
        "    pub(crate) lit: Vec<u64>,\n    pub(crate) one: Vec<u64>,",
    )
    swap(
        runs,
        "    len: usize,",
        "    pub(crate) len: usize,",
    )
    swap(
        runs,
        "    trusted: bool,",
        "    pub(crate) trusted: bool,",
    )
    swap(
        runs,
        "struct Step {\n    a: [u8; 16],\n    b: [u8; 16],\n    c: [u8; 16],\n    d: [u8; 16],\n}",
        "pub(crate) struct Step {\n    pub(crate) a: [u8; 16],\n    pub(crate) b: [u8; 16],\n    pub(crate) c: [u8; 16],\n    pub(crate) d: [u8; 16],\n}",
    )
    runs_addon = """
#[cfg(target_arch = "x86_64")]
pub(crate) static STEPS_PUB: [Step; 32] = steps();

#[cfg(target_arch = "x86_64")]
#[inline(always)]
pub(crate) unsafe fn second_pub(
    tail: *mut u8,
    t: usize,
    f1: std::arch::x86_64::__m128i,
    idx: std::arch::x86_64::__m256i,
) -> u8 {
    unsafe { second(tail, t, f1, idx) }
}

#[cfg(target_arch = "x86_64")]
pub(crate) fn front_fast_pub(k: Kernels) -> bool {
    front_fast(k)
}

pub(crate) fn takes_runs_u8(b: &crate::sym_u8::SymbolsU8) -> bool {
    let len = b.syms.len() + 1;
    if b.max_len >= (1 << 24) || 4 * len > 3 * b.max_len {
        return false;
    }
    if !b.patches_256.is_empty() {
        // Rare alpha==258 with symbol 256: fall back to exact u16 path only for routing decision.
        let mut run_cnt = b.syms.iter().filter(|&&s| s <= 1).count();
        run_cnt = run_cnt.saturating_sub(b.patches_256.len());
        let share = if 2 * len <= b.max_len { RUN_SHARE } else { WIDENED_RUN_SHARE };
        return share * run_cnt >= len;
    }
    let syms = &b.syms;
    let share = if 2 * len <= b.max_len { RUN_SHARE } else { WIDENED_RUN_SHARE };
    if len <= WINDOW * WINDOWS {
        let need = len.div_ceil(share);
        let mut runs = 0usize;
        let full = syms.len() / WINDOW;
        for i in 0..full {
            let w = &syms[i * WINDOW..(i + 1) * WINDOW];
            runs += w.iter().map(|&s| usize::from(s <= 1)).sum::<usize>();
            if runs >= need {
                return true;
            }
            if runs + (len - (i + 1) * WINDOW) < need {
                return false;
            }
        }
        runs += syms[full * WINDOW..].iter().map(|&s| usize::from(s <= 1)).sum::<usize>();
        share * runs >= len
    } else {
        let need = (WINDOW * WINDOWS) / share;
        let step = len / WINDOWS;
        let mut runs = 0usize;
        for i in 0..WINDOWS {
            let w = &syms[i * step..i * step + WINDOW];
            runs += w.iter().map(|&s| usize::from(s <= 1)).sum::<usize>();
            if runs >= need {
                return true;
            }
            if runs + (WINDOWS - 1 - i) * WINDOW < need {
                return false;
            }
        }
        runs >= need
    }
}
"""
    with runs.open("a") as f:
        f.write(runs_addon)

    # 4. lib.rs: export discovery, sym_u8, ews.
    with (src / "lib.rs").open("a") as f:
        f.write("\npub mod discovery;\npub mod sym_u8;\npub mod ews;\n")


def patch_sentinel_and_flat(src: Path):
    """Apply verified Flat+Tour overlay from research/composition-probes/pool-vs-reader-regime."""
    shutil.copy(POOL_PROBE_DIR / "sentinel.rs", src / "open" / "sentinel.rs")
    swap(
        src / "open.rs",
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n    tour: sentinel::Arena,",
    )
    site = "        let use_lanes = self.predecessor.is_none()"
    swap(
        src / "open.rs",
        site,
        """        if self.tour.try_walk(
            &mut self.edges[..m],
            self.predecessor.is_none() && self.extra.is_empty(),
            mark,
            bits,
            &self.inline16,
            &self.lens,
            &self.spelling,
            n,
            out,
        ) {
            return;
        }
"""
        + site,
    )
    with (src / "open.rs").open("a") as f:
        f.write("\npub mod sentinel;\n")
    with (src / "lib.rs").open("a") as f:
        f.write("\npub use open::sentinel::{configure as tour_configure, stats as tour_stats};\n")

    ep = src / "open" / "endpoint.rs"
    swap(ep, "    a: &'a mut [u32],\n    base:", "    a: &'a mut [u32],\n    tape: Flat<'a>,\n    base:")
    swap(ep, "(1 << ID_BITS) | (u32::from(byte) + 1)", "flat_atom(byte)")
    between(ep, "        let id = ((self.top - self.base)", "    /// `word` repeated", "        self.tape.put(left, right)\n    }\n\n")
    swap(ep, "            endpoint,\n            bands,", "            endpoint,\n            failed,\n            bands,")
    swap(ep, "            a: arena,\n            base: 0,", "            a: arena,\n            tape: Flat::create(spelling),\n            base: 0,")
    between(ep, "        let room = if SPIRALS", "            let (x, y) = (L::prev", "        let done = loop {\n            if left == 0 {\n                break true;\n            }\n")
    between(
        ep,
        "        while !if spirals {",
        "        stats.steps = steps;",
        "        if spirals {\n            e.eliminate::<true>(&mut remaining, &mut steps);\n        } else {\n            e.eliminate::<false>(&mut remaining, &mut steps);\n        }\n",
    )
    between(ep, "        // After elimination the strip/order prefix", "        let mut cursors = [0; 256];", "        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);\n")
    between(ep, "                if node_word != 0 {", "                bands.push(Band::new", "                let code = e.tape.seal(node_word, a as u8, inline16, lens);\n")
    swap(ep, "        assert_eq!(id, 0);\n        cursors", "        assert_eq!(id, 0);\n        *failed = e.tape.failed;\n        cursors")
    with ep.open("a") as f:
        f.write("\n" + (POOL_PROBE_DIR / "flat_arena.rs").read_text())

    op = src / "open.rs"
    swap(op, "pub struct Kernel {", "pub struct Kernel {\n    failed: bool,")
    swap(
        op,
        "        self.spelling.clear();\n        if INDUCE && n >= 65_536 {\n            self.spelling.reserve_exact(48 * 1024);\n        }",
        "        if !INDUCE { self.spelling.clear(); }",
    )
    swap(
        op,
        """        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)""",
        """        self.failed = false;
        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        if self.failed {
            sentinel::note_flat_fallback();
            out.clear();
            return None;
        }
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)""",
    )
    swap(
        op,
        """            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;""",
        """            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
            if cfg!(flat_terminal) && at < n {
                out[at] = inline16[code][8];
                at += 1;
            }""",
    )
    swap(
        op,
        """            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;""",
        """            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
            if cfg!(flat_terminal) && lf == LONG && lo < hi {
                out[lo] = inline[cf][8];
                lo += 1;
            }""",
    )
    swap(
        op,
        """            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;""",
        """            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            if cfg!(flat_terminal) && lb == LONG && lo < hi {
                hi -= 1;
                out[hi] = inline[cb][8];
            }
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;""",
    )
    ln = src / "open" / "lanes.rs"
    swap(
        ln,
        "            if word.is_empty() {\n                return;\n            }\n        }\n    }",
        """            if word.is_empty() {
                break;
            }
        }
        if cfg!(flat_terminal) && len == LONG {
            let o = usize::from(lane.off);
            lane.slab[o] = self.inline[code][8];
            let next_o = o + 1;
            lane.off = next_o as u16;
            if next_o == SLAB {
                self.flush_full_chunk(lane);
            }
        }
    }""",
    )
    swap(
        ln,
        """                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {""",
        """                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    let extra = usize::from(cfg!(flat_terminal));
                    if wlen + extra <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        if cfg!(flat_terminal) {
                            lanes[i].slab[o + wlen] = inline[code][8];
                        }
                        off[i] = o + wlen + extra;
                    } else {""",
    )


def compile_variant(name: str, src: Path, extra_lib_flags=(), extra_bin_flags=()):
    lib = OUT / f"lib{name}.rlib"
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            *extra_lib_flags,
            "-A",
            "unused",
            "--crate-type=rlib",
            "--crate-name=mibz2",
            src / "lib.rs",
            "-o",
            lib,
        ]
    )
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            *extra_bin_flags,
            "-Clto=fat",
            "--extern",
            f"mibz2={lib}",
            PROBE_DIR / "driver.rs",
            "-o",
            OUT / name,
        ]
    )


def main():
    targets = set(sys.argv[1:]) or {"ews-stock", "ews-ft"}
    if "ews-stock" in targets:
        s = prepare_tree("ews-stock")
        patch_ews_modules(s)
        compile_variant("ews-stock", s)
    if "ews-ft" in targets:
        s = prepare_tree("ews-ft")
        patch_ews_modules(s)
        patch_sentinel_and_flat(s)
        compile_variant(
            "ews-ft",
            s,
            extra_lib_flags=("--cfg", "flat_terminal"),
            extra_bin_flags=("--cfg", "ft_mode"),
        )


if __name__ == "__main__":
    main()
