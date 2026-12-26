#!/usr/bin/env python3
"""Patch and build disposable base, cand1 (front-hist-strip-shared), and cand2 (strip-shared-no-front)."""

from pathlib import Path
import shutil
import subprocess as sp
import sys

HERE = Path(__file__).resolve().parent
BASE_SHA = "a60552acc7deef25c68515f50932acc87cb3634f"

READER_RS = r'''//! Fresh-process streaming reader benchmark matching forward-psi-lines' exact caller contract.
//! Usage: fwd_reader FILE.bz2 MODE EXPECTED_LEN REF.out
//!   MODE: "0" = serial BzReader, "10" = BzReader::parallel(10), "w6"/"w10" = explicit workers (4 slots, lazy)
//! Prints: wall_ns threads bytes ticks faults rss_kib

use mibz2::BzReader;
use std::io::Read;
use std::time::Instant;

fn usage() -> (u64, i64, i64) {
    let mut ru = std::mem::MaybeUninit::<libc_rusage>::zeroed();
    let rc = unsafe { getrusage(0 /* RUSAGE_SELF */, ru.as_mut_ptr()) };
    assert_eq!(rc, 0);
    let r = unsafe { ru.assume_init() };
    let ticks = (r.ru_utime.tv_sec + r.ru_stime.tv_sec) as u64 * 100
        + (r.ru_utime.tv_usec + r.ru_stime.tv_usec) as u64 / 10_000;
    (ticks, r.ru_minflt, r.ru_maxrss)
}

#[repr(C)]
struct libc_timeval {
    tv_sec: i64,
    tv_usec: i64,
}

#[repr(C)]
struct libc_rusage {
    ru_utime: libc_timeval,
    ru_stime: libc_timeval,
    ru_maxrss: i64,
    ru_ixrss: i64,
    ru_idrss: i64,
    ru_isrss: i64,
    ru_minflt: i64,
    ru_majflt: i64,
    ru_nswap: i64,
    ru_inblock: i64,
    ru_oublock: i64,
    ru_msgsnd: i64,
    ru_msgrcv: i64,
    ru_nsignals: i64,
    ru_nvcsw: i64,
    ru_nivcsw: i64,
}

extern "C" {
    fn getrusage(who: i32, usage: *mut libc_rusage) -> i32;
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert_eq!(args.len(), 5, "usage: fwd_reader FILE MODE EXPECTED_LEN REF");
    let data = std::fs::read(&args[1]).unwrap();
    let mode = &args[2];
    let expected_len: usize = args[3].parse().unwrap();
    let ref_path = &args[4];

    let (t0_ticks, f0, _) = usage();
    let start = Instant::now();
    let mut out = Vec::with_capacity(expected_len);
    let actual_workers: usize;
    if mode == "0" {
        let mut r = BzReader::new(std::io::Cursor::new(data));
        r.read_to_end(&mut out).unwrap();
        actual_workers = 1;
    } else if let Some(rest) = mode.strip_prefix('w') {
        let w: usize = rest.parse().unwrap();
        let mut r = BzReader::parallel_workers(std::io::Cursor::new(data), w, 4, mibz2::Kernels::detect(), true);
        actual_workers = w;
        r.read_to_end(&mut out).unwrap();
    } else {
        let req: usize = mode.parse().unwrap();
        let mut r = BzReader::parallel(std::io::Cursor::new(data), req);
        actual_workers = req;
        r.read_to_end(&mut out).unwrap();
    }
    let wall_ns = start.elapsed().as_nanos() as u64;
    let (t1_ticks, f1, rss_kib) = usage();
    assert_eq!(out.len(), expected_len, "length mismatch");

    // Verify exact bytes against reference AFTER timing and resource readings.
    let expected = std::fs::read(ref_path).unwrap();
    assert!(out == expected, "OUTPUT MISMATCH against {ref_path}");

    println!(
        "{wall_ns} {actual_workers} {} {} {} {rss_kib}",
        out.len(),
        t1_ticks.saturating_sub(t0_ticks),
        f1.saturating_sub(f0)
    );
}
'''

def once(text, old, new):
    assert text.count(old) == 1, f"expected 1 match for:\n{old}\ngot {text.count(old)}"
    return text.replace(old, new, 1)

def patch_bwt(dest, use_pre_hist):
    bwt = dest / "src/bwt.rs"
    (dest / "src/bwt").mkdir(exist_ok=True)
    shutil.copyfile(HERE / "forward_shared.rs", dest / "src/bwt/forward.rs")
    s = bwt.read_text()
    s += "\nmod forward;\n"
    s = once(
        s,
        "pub struct Segmented {\n    tt: TVector,\n    seg: SegScratch,\n}",
        "pub struct Segmented {\n    tt: TVector,\n    seg: SegScratch,\n    forward: forward::Forward,\n}",
    )
    if use_pre_hist:
        pre = "r.tile_hist_for_forward()"
    else:
        pre = "None"
    old_ir = """    fn invert_runs(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {
        if !crate::runs::fill(r, n, &mut self.tt, k) {
            return false;
        }
        walk_back_room_with_kernels(&mut self.tt, orig_ptr, out, &mut self.seg, k);
        true
    }"""
    new_ir = f"""    fn invert_runs(
        &mut self,
        r: &crate::runs::Runs,
        n: usize,
        orig_ptr: u32,
        out: &mut Vec<u8>,
        k: crate::Kernels,
    ) -> bool {{
        if r.is_trusted_for(n) && (131_072..=forward::NMAX).contains(&n) && (orig_ptr as usize) < n {{
            let built = self.forward.build::<false>(
                &mut self.tt.0,
                r.records_pub(),
                r.counts_pub(),
                n,
                orig_ptr,
                {pre},
            );
            if built && self.forward.walk(&mut self.tt.0, out, &mut self.seg) {{
                return true;
            }}
        }}
        self.forward.note_tt_overwritten();
        // Avoid Vec::reserve doubling from forward arena (574k) to 1.15M when stock only needs n + 8.
        if self.tt.0.capacity() < n + 8 {{
            let _ = self.tt.0.try_reserve_exact(n + 8 - self.tt.0.len());
        }}
        if !crate::runs::fill(r, n, &mut self.tt, k) {{
            return false;
        }}
        walk_back_room_with_kernels(&mut self.tt, orig_ptr, out, &mut self.seg, k);
        true
    }}"""
    s = once(s, old_ir, new_ir)
    # Also mark `tt` overwritten whenever `invert` or `invert_in_place` runs!
    s = once(
        s,
        "impl InverseBwt for Segmented {\n    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {\n",
        "impl InverseBwt for Segmented {\n    fn invert(&mut self, ll: &[u8], counts: &[u32; 256], orig_ptr: u32, out: &mut Vec<u8>) {\n        self.forward.note_tt_overwritten();\n",
    )
    s = once(
        s,
        "    fn invert_in_place(&mut self, ll: &mut Vec<u8>, counts: &[u32; 256], orig_ptr: u32) -> bool {\n        if build_lf(ll, counts, &mut self.tt) {\n            walk_back_room(&mut self.tt, orig_ptr, ll, &mut self.seg);",
        "    fn invert_in_place(&mut self, ll: &mut Vec<u8>, counts: &[u32; 256], orig_ptr: u32) -> bool {\n        self.forward.note_tt_overwritten();\n        if build_lf(ll, counts, &mut self.tt) {\n            walk_back_room(&mut self.tt, orig_ptr, ll, &mut self.seg);",
    )
    bwt.write_text(s)

def patch_runs_common(dest):
    p = dest / "src/runs.rs"
    s = p.read_text()
    # Add tiny read-only accessors for Forward::build
    anchor = "    /// Whether the records are guaranteed injective"
    helpers = """    #[inline]
    pub(crate) fn is_trusted_for(&self, n: usize) -> bool {
        #[cfg(feature = "ideal-mtf")]
        if self.shared_runs.is_some() {
            return false;
        }
        self.trusted && self.len == n
    }

    #[inline]
    pub(crate) fn records_pub(&self) -> &[u16] {
        self.records_slice()
    }

    #[inline]
    pub(crate) fn counts_pub(&self) -> &[u32; 256] {
        &self.counts
    }

"""
    s = once(s, anchor, helpers + anchor)
    p.write_text(s)

def patch_runs_front_hist(dest):
    p = dest / "src/runs.rs"
    s = p.read_text()
    # Add lazy tile_hist storage on Runs
    s = once(
        s,
        "    injective: bool,\n",
        "    injective: bool,\n    tile_hist: Option<Box<[[u16; 256]; crate::bwt::forward_tiles()]>>,\n    tile_hi: [u32; crate::bwt::forward_tiles()],\n    tile_count: usize,\n    tile_hist_valid: bool,\n",
    )
    s = once(
        s,
        "            injective: false,\n",
        "            injective: false,\n            tile_hist: None,\n            tile_hi: [0; crate::bwt::forward_tiles()],\n            tile_count: 0,\n            tile_hist_valid: false,\n",
    )
    # Invalidate tile_hist whenever trusted is cleared
    s = s.replace("        self.trusted = false;", "        self.trusted = false;\n        self.tile_hist_valid = false;")
    s = s.replace("r.trusted = false;", "r.trusted = false;\n    r.tile_hist_valid = false;")
    s = s.replace("    f.trusted = false;\n    f.len = 0;", "    f.trusted = false;\n    f.tile_hist_valid = false;\n    f.len = 0;")
    # Expose tile_hist_for_forward accessor
    anchor = "    #[inline]\n    pub(crate) fn is_trusted_for"
    acc = """    #[inline]
    pub(crate) fn tile_hist_for_forward(
        &self,
    ) -> Option<(&[[u16; 256]; crate::bwt::forward_tiles()], &[u32; crate::bwt::forward_tiles()], usize)> {
        if self.tile_hist_valid {
            self.tile_hist.as_deref().map(|h| (h, &self.tile_hi, self.tile_count))
        } else {
            None
        }
    }

"""
    s = once(s, anchor, acc + anchor)

    # Patch front_avx2_u8 to populate tile_hist directly in place of `cnt[c] += total`!
    old_cnt = """    let mut out = out0;
    let mut cnt = [0u32; 256];
    let mut big = 0u64;
    let litp = f.lit.as_ptr();"""
    new_cnt = """    let mut out = out0;
    const FWD_WIDTH: usize = 49_152;
    const FWD_TILES: usize = crate::bwt::forward_tiles();
    let track_tiles = b.max_len <= 900_000;
    let th = f.tile_hist.get_or_insert_with(|| Box::new([[0u16; 256]; FWD_TILES]));
    let th_ptr = th.as_mut_ptr() as *mut u16;
    let mut tile = 0usize;
    let mut tile_end = FWD_WIDTH;
    let mut pos = 0usize;
    let mut cnt = [0u32; 256];
    let mut cur = if track_tiles {
        std::ptr::write_bytes(th_ptr, 0, 256);
        th_ptr
    } else {
        std::ptr::null_mut()
    };
    let mut big = 0u64;
    let litp = f.lit.as_ptr();"""
    fn_start = s.index("unsafe fn front_avx2_u8")
    fn_end = s.index("    let n = n as usize;", fn_start)
    head, mid, tail = s[:fn_start], s[fn_start:fn_end], s[fn_end:]
    mid = once(mid, old_cnt, new_cnt)

    old_long = """            cnt[c as usize] += total as u32;
            let mut left = total;
            while left > 0 {
                let len = left.min(CAP as u64);
                // SAFETY: within the `m + slack + 2` reserved slots: this run's first record is
                // its literal's (or the block's opening run), and the `more` extra records were
                // deducted from `slack` above.
                *out = ((c << 8) | len) as u16;
                out = out.add(1);
                left -= len;
            }"""
    new_long = """            let mut left = total;
            if track_tiles {
                while left > 0 {
                    let len = left.min(CAP as u64);
                    if pos >= tile_end {
                        if tile + 1 >= FWD_TILES {
                            return None;
                        }
                        f.tile_hi[tile] = pos as u32;
                        tile += 1;
                        tile_end += FWD_WIDTH;
                        cur = th_ptr.add(tile * 256);
                        std::ptr::write_bytes(cur, 0, 256);
                    }
                    *cur.add(c as usize) += len as u16;
                    pos += len as usize;
                    *out = ((c << 8) | len) as u16;
                    out = out.add(1);
                    left -= len;
                }
            } else {
                cnt[c as usize] += total as u32;
                while left > 0 {
                    let len = left.min(CAP as u64);
                    *out = ((c << 8) | len) as u16;
                    out = out.add(1);
                    left -= len;
                }
            }"""
    mid = once(mid, old_long, new_long)

    old_emit = """                *(out as *mut u8) = total as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                cnt[c as usize] += total as u32;"""
    new_emit = """                *(out as *mut u8) = total as u8;
                *(out as *mut u8).add(1) = c as u8;
                out = out.add(1);
                if track_tiles {
                    if pos >= tile_end {
                        if tile + 1 >= FWD_TILES {
                            return None;
                        }
                        f.tile_hi[tile] = pos as u32;
                        tile += 1;
                        tile_end += FWD_WIDTH;
                        cur = th_ptr.add(tile * 256);
                        std::ptr::write_bytes(cur, 0, 256);
                    }
                    *cur.add(c as usize) += total as u16;
                    pos += total as usize;
                } else {
                    cnt[c as usize] += total as u32;
                }"""
    mid = once(mid, old_emit, new_emit)

    old_end = """    let n: u64 = cnt.iter().map(|&x| x as u64).sum();
    if n > b.max_len as u64 {
        return None;
    }
    // SAFETY: `out0..out` were all written within `f.runs`'s `m + slack + 2` reserved capacity.
    f.runs.set_len(out.offset_from(out0) as usize);
    f.counts = cnt;"""
    new_end = """    let n: u64 = if track_tiles {
        if pos > b.max_len {
            return None;
        }
        f.tile_hi[tile] = pos as u32;
        f.tile_count = tile + 1;
        f.tile_hist_valid = true;
        cnt = [0u32; 256];
        for t in 0..=tile {
            let row = th_ptr.add(t * 256);
            for k in 0..256 {
                cnt[k] += u32::from(*row.add(k));
            }
        }
        pos as u64
    } else {
        cnt.iter().map(|&x| x as u64).sum()
    };
    if n > b.max_len as u64 {
        f.tile_hist_valid = false;
        return None;
    }
    // SAFETY: `out0..out` were all written within `f.runs`'s `m + slack + 2` reserved capacity.
    f.runs.set_len(out.offset_from(out0) as usize);
    f.counts = cnt;"""
    mid = once(mid, old_end, new_end)
    p.write_text(head + mid + tail)

    # Expose `pub(crate) const fn forward_tiles() -> usize` in src/bwt.rs
    bwt = dest / "src/bwt.rs"
    bs = bwt.read_text()
    bs += "\npub(crate) const fn forward_tiles() -> usize { forward::TILES }\n"
    bwt.write_text(bs)

def build_one(root, name):
    (root / "examples/fwd_reader.rs").write_text(READER_RS)
    print(f"Building {name}...", flush=True)
    sp.run(["cargo", "build", "--locked", "--release", "--example", "fwd_reader"], cwd=root, check=True)
    return root / "target/release/examples/fwd_reader"

def main():
    scratch = Path(sys.argv[1])
    for name in ("base", "cand1", "cand2"):
        dest = scratch / "arms" / name
        dest.mkdir(parents=True, exist_ok=True)
        arc = sp.check_output(["git", "archive", BASE_SHA], cwd=HERE.parents[2])
        sp.run(["tar", "-x", "-C", str(dest)], input=arc, check=True)
        if name in ("cand1", "cand2"):
            patch_runs_common(dest)
            patch_bwt(dest, use_pre_hist=(name == "cand1"))
        if name == "cand1":
            patch_runs_front_hist(dest)
        if name == "base" and (dest / "target/release/examples/fwd_reader").exists():
            print("base already built")
        else:
            build_one(dest, name)
    print("ALL ARMS BUILT OK")

if __name__ == "__main__":
    main()
