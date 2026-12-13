"""Isolated scratch-directory builder (zero edits to repository `src/`).

Builds:
- `stock`: completely unmodified `src/` (`S`, zero overlay code)
- `probe`: monomorphized per-block multi-arm binary (`C`, `FT`, `IPF_*`, `SKD_*`, `SKW_*`, `HYB_*`)
- `diag`: `probe` with `--cfg diag` stage, L2-bin, IPF census, and per-thread schedstat hooks
- `test_edge`: 12-mode edge/synthetic + 45-damaged-stream parity binary
"""

import hashlib
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "target" / "skel-tour" / "build"
BIN = ROOT / "target" / "skel-tour" / "bin"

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


def swap(path: Path, old: str, new: str, expected: int = 1) -> None:
    text = path.read_text(encoding="utf-8")
    n = text.count(old)
    if n != expected:
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.120}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_overlay(src: Path, diag: bool) -> None:
    shutil.copy(HERE / "skeleton_tour.rs", src / "open" / "skeleton_tour.rs")

    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8") + "\n" + (HERE / "inplace_flat.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    lanes = src / "open" / "lanes.rs"
    swap(lanes, "struct Walk<'a> {", "struct Walk<'a, const FLAT_LONG: bool> {")
    swap(lanes, "impl Walk<'_> {", "impl<const FLAT_LONG: bool> Walk<'_, FLAT_LONG> {")
    swap(
        lanes,
        """            if word.is_empty() {
                return;
            }
        }
    }""",
        """            if word.is_empty() {
                break;
            }
        }
        if FLAT_LONG && len == LONG {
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
        lanes,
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
                    let extra = usize::from(FLAT_LONG);
                    if wlen + extra <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        if FLAT_LONG {
                            lanes[i].slab[o + wlen] = inline[code][8];
                        }
                        off[i] = o + wlen + extra;
                    } else {""",
    )
    swap(lanes, "pub(super) fn walk(", "pub(super) fn walk<const FLAT_LONG: bool>(")
    swap(lanes, "    let mut w = Walk {", "    let mut w = Walk::<FLAT_LONG> {")
    swap(
        lanes,
        "        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);",
        "        emit::<FLAT_LONG>(edges, &[], spelling, inline, lens, n, mark, bits, out);",
        expected=2,
    )

    open_rs = src / "open.rs"
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n    tour: skeleton_tour::Arena,\n    flat_state: endpoint::FlatState,\n    flat_mode_used: u8,\n    flat_failed: bool,",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        let fmode = if INDUCE { skeleton_tour::flat_mode() } else { 0 };
        let use_flat = fmode != 0;
        self.flat_mode_used = fmode;
        self.flat_failed = false;
        skeleton_tour::record_open_entry(use_flat);
        let need = if INDUCE {
            if use_flat {
                self.arena_words_ipf(ns, m as usize)
            } else {
                self.arena_words(ns, m as usize)
            }
        } else {
            4 * ns
        };""",
    )
    swap(
        open_rs,
        """        self.bands.clear();
        self.spelling.clear();
        if INDUCE && n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }""",
        """        self.bands.clear();
        if !use_flat {
            self.spelling.clear();
            if INDUCE && n >= 65_536 {
                self.spelling.reserve_exact(48 * 1024);
            }
        }""",
    )
    induce_anchor = """        let mut cursors = if INDUCE {
            #[cfg(feature = "a6b-endpoint-redesign")]
            if use_redesign {
                self.induced_redesigned(ns, n, &first, &mut write, &thin, &mut stats)
            } else {
                self.induced(ns, n, &thin, &mut stats)
            }
            #[cfg(not(feature = "a6b-endpoint-redesign"))]
            self.induced(ns, n, &thin, &mut stats)
        }"""
    induce_replacement = """        #[cfg(diag)]
        let t_induce = std::time::Instant::now();
        let mut cursors = if INDUCE {
            let res = match fmode {
                1 => self.induced_ipf::<1>(ns, n, &thin, &mut stats),
                2 => self.induced_ipf::<2>(ns, n, &thin, &mut stats),
                3 => self.induced_ipf::<3>(ns, n, &thin, &mut stats),
                4 => self.induced_ipf::<4>(ns, n, &thin, &mut stats),
                _ => {
                    let c = self.induced(ns, n, &thin, &mut stats);
                    #[cfg(diag)]
                    skeleton_tour::record_ipf_diag(
                        self.spelling.len(),
                        self.spelling.len(),
                        self.spelling.len(),
                        0, 0, 0, 0, 0, 0,
                        self.lens.len(),
                    );
                    Some((c, self.spelling.len()))
                }
            };
            match res {
                Some((c, _stop)) => c,
                None => {
                    self.flat_failed = true;
                    skeleton_tour::record_flat_overflow();
                    return (stats, mark, 1);
                }
            }
        }"""
    swap(open_rs, induce_anchor, induce_replacement)

    swap(
        open_rs,
        "        stats.bands = self.bands.len();",
        """        #[cfg(diag)]
        let induce_ns = t_induce.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t_wire = std::time::Instant::now();
        stats.bands = self.bands.len();""",
    )
    swap(
        open_rs,
        "        (stats, mark, bits)\n    }",
        """        #[cfg(diag)]
        let wire_ns = t_wire.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        skeleton_tour::record_diag_stages(0, induce_ns, wire_ns, 0);
        skeleton_tour::record_capacities(
            self.spelling.capacity(),
            self.flat_state.capacity_bytes(),
            self.edges.capacity() * std::mem::size_of::<u32>(),
            self.inline16.capacity() * INLINE,
        );
        (stats, mark, bits)
    }""",
    )
    swap(
        open_rs,
        """        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)""",
        """        #[cfg(diag)]
        let t_c = std::time::Instant::now();
        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        #[cfg(diag)]
        let construct_ns = t_c.elapsed().as_nanos() as u64;
        if self.flat_failed {
            out.clear();
            return None;
        }
        #[cfg(diag)]
        let t_w = std::time::Instant::now();
        self.walk(n, stats.retained, mark, bits, out);
        #[cfg(diag)]
        {
            let w_ns = t_w.elapsed().as_nanos() as u64;
            skeleton_tour::record_diag_stages(construct_ns, 0, 0, w_ns);
            skeleton_tour::record_walk_bin(stats.retained, w_ns);
        }
        Some(stats)""",
    )

    swap(
        open_rs,
        """    /// The walk from the marked row using the constructed dictionary: the block's bytes into `out`
    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        #[cfg(feature = "ideal-construction")]
        let t_walk = std::time::Instant::now();
        if use_lanes {
            lanes::walk(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else {
            walk_slices(
                self.predecessor,
                &self.edges[..m],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                out,
            );
        }
        #[cfg(feature = "ideal-construction")]
        crate::ideal::construction::record_walk(
            use_lanes,
            t_walk.elapsed().as_nanos().min(u64::MAX as u128) as u64,
        );
    }""",
        """    /// The walk from the marked row using the constructed dictionary: the block's bytes into `out`
    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        let flat_long = matches!(self.flat_mode_used, 1 | 2 | 4);
        if flat_long {
            self.walk_inner::<true>(n, m, mark, bits, out);
        } else {
            self.walk_inner::<false>(n, m, mark, bits, out);
        }
    }

    fn walk_inner<const FLAT_LONG: bool>(
        &mut self,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        out: &mut Vec<u8>,
    ) {
        let wmode = skeleton_tour::walk_mode();
        let eligible = self.predecessor.is_none() && self.extra.is_empty();
        match wmode {
            1 => {
                if self.tour.try_ref_tour::<FLAT_LONG>(
                    &mut self.edges[..m], eligible, mark, bits,
                    &self.inline16, &self.lens, &self.spelling, n, out,
                ) {
                    return;
                }
            }
            2 => {
                if self.tour.try_sk_direct::<FLAT_LONG>(
                    &mut self.edges[..m], eligible, mark, bits,
                    &self.inline16, &self.lens, &self.spelling, n, out,
                ) {
                    return;
                }
            }
            3 => {
                if self.tour.try_sk_window::<FLAT_LONG>(
                    &mut self.edges[..m], eligible, mark, bits,
                    &self.inline16, &self.lens, &self.spelling, n, out,
                ) {
                    return;
                }
            }
            4 => {
                if m <= skeleton_tour::hyb_m_cut()
                    && self.tour.try_sk_window::<FLAT_LONG>(
                        &mut self.edges[..m], eligible, mark, bits,
                        &self.inline16, &self.lens, &self.spelling, n, out,
                    )
                {
                    return;
                }
            }
            5 => {
                if m <= skeleton_tour::hyb_m_cut() {
                    if self.tour.try_sk_window::<FLAT_LONG>(
                        &mut self.edges[..m], eligible, mark, bits,
                        &self.inline16, &self.lens, &self.spelling, n, out,
                    ) {
                        return;
                    }
                } else if self.tour.try_ref_tour::<FLAT_LONG>(
                    &mut self.edges[..m], eligible, mark, bits,
                    &self.inline16, &self.lens, &self.spelling, n, out,
                ) {
                    return;
                }
            }
            _ => {}
        }
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            skeleton_tour::record_lanes_walk();
            lanes::walk::<FLAT_LONG>(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else {
            skeleton_tour::record_fallback_walk();
            walk_slices::<FLAT_LONG>(
                self.predecessor,
                &self.edges[..m],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                out,
            );
        }
    }""",
    )

    swap(
        open_rs,
        """fn walk_slices(
    predecessor: Option<u32>,
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    if let Some(before) = predecessor {
        emit_bidirectional(edges, spelling, inline16, lens, n, mark, before, bits, out);
        return;
    }
    emit(edges, extra, spelling, inline16, lens, n, mark, bits, out);
}""",
        """fn walk_slices<const FLAT_LONG: bool>(
    predecessor: Option<u32>,
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    if let Some(before) = predecessor {
        emit_bidirectional::<FLAT_LONG>(edges, spelling, inline16, lens, n, mark, before, bits, out);
        return;
    }
    emit::<FLAT_LONG>(edges, extra, spelling, inline16, lens, n, mark, bits, out);
}""",
    )
    swap(open_rs, "fn emit(\n    edges: &[u32],", "fn emit<const FLAT_LONG: bool>(\n    edges: &[u32],")
    swap(
        open_rs,
        """        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
        }""",
        """        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
            if FLAT_LONG && at < n {
                out[at] = inline16[code][8];
                at += 1;
            }
        }""",
    )
    swap(
        open_rs,
        "fn emit_bidirectional(\n    edges: &[u32],",
        "fn emit_bidirectional<const FLAT_LONG: bool>(\n    edges: &[u32],",
    )
    swap(
        open_rs,
        """            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }""",
        """            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
            if FLAT_LONG && lf == LONG && lo < hi {
                out[lo] = inline[cf][8];
                lo += 1;
            }
        }""",
    )
    swap(
        open_rs,
        """            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;""",
        """            if FLAT_LONG && lb == LONG {
                let word = long_word(&inline[cb], spelling);
                if hi > lo {
                    hi -= 1;
                    out[hi] = inline[cb][8];
                }
                let take = word.len().min(hi - lo);
                out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
                hi -= take;
            } else {
                let word = if lb == LONG {
                    long_word(&inline[cb], spelling)
                } else {
                    &inline[cb][..usize::from(lb)]
                };
                let take = word.len().min(hi - lo);
                out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
                hi -= take;
            }""",
    )
    with open_rs.open("a", encoding="utf-8") as f:
        f.write("\npub(crate) mod skeleton_tour;\n")

    with (src / "lib.rs").open("a", encoding="utf-8") as f:
        f.write(
            "\npub use open::skeleton_tour::{configure as skel_configure, "
            "reset_stats as skel_reset_stats, stats as skel_stats, diag_stats as skel_diag_stats};\n"
        )

    if diag:
        par = src / "parallel.rs"
        swap(
            par,
            ".spawn(move || work(&shared, &job_rx))",
            """.spawn(move || {
                        let _t0 = crate::open::skeleton_tour::read_thread_schedstat();
                        work(&shared, &job_rx);
                        crate::open::skeleton_tour::record_thread_exit(1, _t0);
                    })""",
        )
        swap(
            par,
            ".spawn(move || scanner(&sh, in_rx, job_tx))",
            """.spawn(move || {
                    let _t0 = crate::open::skeleton_tour::read_thread_schedstat();
                    scanner(&sh, in_rx, job_tx);
                    crate::open::skeleton_tour::record_thread_exit(0, _t0);
                })""",
        )
        pool = src / "pooled.rs"
        swap(
            pool,
            """                s.spawn(move || {
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    v
                })""",
            """                s.spawn(move || {
                    let _t0 = crate::open::skeleton_tour::read_thread_schedstat();
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    crate::open::skeleton_tour::record_thread_exit(2, _t0);
                    v
                })""",
        )
        swap(
            pool,
            "s.spawn(move || pool_ref.worker(k, worker));",
            """s.spawn(move || {
                let _t0 = crate::open::skeleton_tour::read_thread_schedstat();
                pool_ref.worker(k, worker);
                crate::open::skeleton_tour::record_thread_exit(1, _t0);
            });""",
        )


def patch_and_prepare(name: str, diag: bool) -> Path:
    src = BASE / f"{name}_src"
    if src.exists():
        shutil.rmtree(src)
    shutil.copytree(ROOT / "src", src)
    if name != "stock":
        patch_overlay(src, diag=diag)
    return src


def build_rlib(name: str, src: Path, extra_cfg: list[str]) -> Path:
    lib = BASE / f"libmibz2_{name}.rlib"
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            *extra_cfg,
            "--crate-type=rlib",
            "--crate-name=mibz2",
            src / "lib.rs",
            "-o",
            lib,
        ]
    )
    print(f"BUILT rlib {name:10s} {lib.stat().st_size:>10d} B", flush=True)
    return lib


def build_exe(name: str, lib_name: str, bin_src: Path, extra_cfg: list[str]) -> None:
    lib = BASE / f"libmibz2_{lib_name}.rlib"
    out_bin = BIN / name
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            "-Clto=fat",
            *extra_cfg,
            "--extern",
            f"mibz2={lib}",
            bin_src,
            "-o",
            out_bin,
        ]
    )
    digest = hashlib.sha256(out_bin.read_bytes()).hexdigest()[:16]
    print(f"BUILT {name:12s} {out_bin.stat().st_size:>10d} B  sha256={digest}", flush=True)


def main() -> None:
    BASE.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)

    targets = sys.argv[1:] or ["stock", "probe", "diag"]
    for t in targets:
        if t == "stock":
            s = patch_and_prepare("stock", diag=False)
            build_rlib("stock", s, [])
            build_exe("stock", "stock", HERE / "driver.rs", [])
        elif t == "stock_lib":
            s = patch_and_prepare("stock", diag=False)
            build_rlib("stock", s, [])
        elif t == "stock_bin":
            build_exe("stock", "stock", HERE / "driver.rs", [])
        elif t == "probe":
            s = patch_and_prepare("probe", diag=False)
            build_rlib("probe", s, ["--cfg", "overlay"])
            build_exe("probe", "probe", HERE / "driver.rs", ["--cfg", "overlay"])
            build_exe("test_edge", "probe", HERE / "test_edge.rs", ["--cfg", "overlay"])
        elif t == "probe_lib":
            s = patch_and_prepare("probe", diag=False)
            build_rlib("probe", s, ["--cfg", "overlay"])
        elif t == "probe_bin":
            build_exe("probe", "probe", HERE / "driver.rs", ["--cfg", "overlay"])
        elif t == "edge_bin":
            build_exe("test_edge", "probe", HERE / "test_edge.rs", ["--cfg", "overlay"])
        elif t == "diag":
            s = patch_and_prepare("diag", diag=True)
            build_rlib("diag", s, ["--cfg", "overlay", "--cfg", "diag"])
            build_exe("diag", "diag", HERE / "driver.rs", ["--cfg", "overlay", "--cfg", "diag"])
        elif t == "diag_lib":
            s = patch_and_prepare("diag", diag=True)
            build_rlib("diag", s, ["--cfg", "overlay", "--cfg", "diag"])
        elif t == "diag_bin":
            build_exe("diag", "diag", HERE / "driver.rs", ["--cfg", "overlay", "--cfg", "diag"])
        else:
            sys.exit(f"unknown target: {t}")


if __name__ == "__main__":
    main()
