"""Build isolated, compile-time specialized binaries outside repository `src/`."""

import hashlib
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "target" / "bounded-epoch-tour" / "build"
BIN = ROOT / "target" / "bounded-epoch-tour" / "bin"

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cdebuginfo=line-tables-only",
    "-A",
    "dead_code",
    "--cfg",
    'feature="pooled-division"',
]

# Every arm is compile-time specialized (zero runtime mode switches)
ARMS: dict[str, list[str]] = {
    "S": [],  # Unmodified stock src/
    "C": ["overlay"],  # Same-overlay stock control (telemetry only)
    "FT": ["overlay", "flat_raw", "tour_96vec"],
    "CF": ["overlay", "flat_compact"],
    "CFS": ["overlay", "flat_compact_short"],
    "ET": ["overlay", "tour_epoch"],
    "ET_q32": ["overlay", "tour_epoch", "epoch_q32"],
    "ET_n48": ["overlay", "tour_epoch", "epoch_n48"],
    "ET_n48_q32": ["overlay", "tour_epoch", "epoch_n48", "epoch_q32"],
    "CF_ET": ["overlay", "flat_compact", "tour_epoch"],
    "CFS_ET": ["overlay", "flat_compact_short", "tour_epoch"],
    "CF_ET_q32": ["overlay", "flat_compact", "tour_epoch", "epoch_q32"],
    "CFS_ET_q32": ["overlay", "flat_compact_short", "tour_epoch", "epoch_q32"],
    "CF_ET_n48": ["overlay", "flat_compact", "tour_epoch", "epoch_n48"],
    "CFS_ET_n48": ["overlay", "flat_compact_short", "tour_epoch", "epoch_n48"],
    "CF_PT16": ["overlay", "flat_compact", "tour_paged16"],
    "CFS_PT16": ["overlay", "flat_compact_short", "tour_paged16"],
    "CF_PT": ["overlay", "flat_compact", "tour_paged_packed"],
    "CFS_PT": ["overlay", "flat_compact_short", "tour_paged_packed"],
    "CFS_PT224": ["overlay", "flat_compact_short", "tour_paged_packed", "pack_cut224"],
    "CF_PT224": ["overlay", "flat_compact", "tour_paged_packed", "pack_cut224"],
    "PT16S": ["overlay", "tour_paged16_shared"],
    "CF_PT16S": ["overlay", "flat_compact", "tour_paged16_shared"],
    "CFS_PT16S": ["overlay", "flat_compact_short", "tour_paged16_shared"],
}


def call(args: list[str | Path]) -> None:
    """Run a subprocess command and raise on failure."""
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run([str(a) for a in args], check=True)


def swap(path: Path, old: str, new: str, expected: int = 1) -> None:
    """Replace an exact expected number of occurrences of `old` with `new` in `path`."""
    text = path.read_text(encoding="utf-8")
    n = text.count(old)
    if n != expected:
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.120}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_overlay(src: Path, diag: bool) -> None:
    """Apply zero-unsafe bounded-tour and compact-flat overlay to a scratch `src/` copy."""
    shutil.copy(HERE / "bounded_tour.rs", src / "open" / "bounded_tour.rs")
    ep_dir = src / "open" / "endpoint"
    ep_dir.mkdir(exist_ok=True)
    shutil.copy(HERE / "compact_flat.rs", ep_dir / "compact_flat.rs")

    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8")
        + "\n"
        + (HERE / "flat_induce.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    # Parameterize lanes.rs with const FLAT_LONG: bool (false for all arms except flat_raw)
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

    # Wire compile-time specialized flat & tour arms into open.rs
    open_rs = src / "open.rs"
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n    tour: bounded_tour::Arena,\n    flat_scratch: Vec<u8>,\n    flat_failed: bool,",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        self.flat_failed = false;
        bounded_tour::record_open_entry();
        let need = if INDUCE {
            if cfg!(any(flat_raw, flat_compact, flat_compact_short)) {
                self.arena_words_flat(ns, m as usize)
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
        if !cfg!(flat_raw) {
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
            #[cfg(any(flat_raw, flat_compact, flat_compact_short))]
            {
                match self.induced_flat(ns, n, &thin, &mut stats) {
                    Some((c, stop)) => {
                        #[cfg(diag)]
                        {
                            let long_n = self.lens.iter().filter(|&&l| l == LONG).count();
                            let sp_used = if cfg!(flat_raw) { stop } else { self.spelling.len() };
                            bounded_tour::record_diag_dict(self.lens.len(), long_n, sp_used, stop);
                        }
                        let _ = stop;
                        c
                    }
                    None => {
                        self.flat_failed = true;
                        bounded_tour::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                }
            }
            #[cfg(not(any(flat_raw, flat_compact, flat_compact_short)))]
            {
                let c = self.induced(ns, n, &thin, &mut stats);
                #[cfg(diag)]
                {
                    let long_n = self.lens.iter().filter(|&&l| l == LONG).count();
                    bounded_tour::record_diag_dict(self.lens.len(), long_n, self.spelling.len(), 0);
                }
                c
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
        {
            let wire_ns = t_wire.elapsed().as_nanos() as u64;
            bounded_tour::record_diag_stages(0, induce_ns, wire_ns, 0);
            if self.predecessor.is_none() && self.extra.is_empty() {
                bounded_tour::record_diag_edge_codes(&self.edges[..m as usize], bits);
            }
        }
        bounded_tour::record_capacities(
            self.spelling.capacity(),
            self.flat_scratch.capacity(),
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
        bounded_tour::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);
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
        const FLAT_LONG: bool = cfg!(flat_raw);
        if self.tour.try_walk::<FLAT_LONG>(
            &mut self.edges[..m],
            self.predecessor.is_none() && self.extra.is_empty(),
            mark,
            bits,
            &self.inline16,
            &self.lens,
            &self.spelling,
            n,
            out,
            &mut self.flat_scratch,
        ) {
            return;
        }
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            bounded_tour::record_lanes_walk();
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
            bounded_tour::record_fallback_walk();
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
    swap(
        open_rs,
        "fn emit(\n    edges: &[u32],",
        "fn emit<const FLAT_LONG: bool>(\n    edges: &[u32],",
    )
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
        f.write("\npub(crate) mod bounded_tour;\n")

    with (src / "lib.rs").open("a", encoding="utf-8") as f:
        f.write(
            "\npub use open::bounded_tour::{reset_stats as bounded_reset_stats, "
            "stats as bounded_stats, diag_stats as bounded_diag_stats};\n"
        )

    if diag:
        par = src / "parallel.rs"
        swap(
            par,
            ".spawn(move || work(&shared, &job_rx))",
            """.spawn(move || {
                        let _t0 = crate::open::bounded_tour::read_thread_schedstat();
                        work(&shared, &job_rx);
                        crate::open::bounded_tour::record_thread_exit(1, _t0);
                    })""",
        )
        swap(
            par,
            ".spawn(move || scanner(&sh, in_rx, job_tx))",
            """.spawn(move || {
                    let _t0 = crate::open::bounded_tour::read_thread_schedstat();
                    scanner(&sh, in_rx, job_tx);
                    crate::open::bounded_tour::record_thread_exit(0, _t0);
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
                    let _t0 = crate::open::bounded_tour::read_thread_schedstat();
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    crate::open::bounded_tour::record_thread_exit(2, _t0);
                    v
                })""",
        )
        swap(
            pool,
            "s.spawn(move || pool_ref.worker(k, worker));",
            """s.spawn(move || {
                let _t0 = crate::open::bounded_tour::read_thread_schedstat();
                pool_ref.worker(k, worker);
                crate::open::bounded_tour::record_thread_exit(1, _t0);
            });""",
        )


def build_arm(name: str, cfgs: list[str], src: Path, diag: bool, with_edge: bool) -> None:
    """Compile one compile-time specialized arm rlib + driver (and optional test_edge)."""
    suffix = "_diag" if diag else ""
    out_name = f"{name}{suffix}"
    cfg_flags: list[str] = []
    for c in cfgs:
        cfg_flags += ["--cfg", c]
    if diag:
        cfg_flags += ["--cfg", "diag"]

    lib = BASE / f"libmibz2_{out_name}.rlib"
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            *cfg_flags,
            "--crate-type=rlib",
            "--crate-name=mibz2",
            src / "lib.rs",
            "-o",
            lib,
        ]
    )
    out_bin = BIN / out_name
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            *cfg_flags,
            "--extern",
            f"mibz2={lib}",
            HERE / "driver.rs",
            "-o",
            out_bin,
        ]
    )
    if with_edge:
        call(
            [
                "rustc",
                "--edition=2021",
                "-Copt-level=1",
                "-A",
                "dead_code",
                "--cfg",
                'feature="pooled-division"',
                *cfg_flags,
                "--extern",
                f"mibz2={lib}",
                HERE / "test_edge.rs",
                "-o",
                BIN / f"edge_{name}",
            ]
        )
    digest = hashlib.sha256(out_bin.read_bytes()).hexdigest()[:16]
    print(f"BUILT {out_name:16s} {out_bin.stat().st_size:>10d} B  sha256={digest}", flush=True)


def main() -> None:
    """Build requested arms (or default core matrix) into `target/bounded-epoch-tour/`."""
    args = sys.argv[1:]
    diag = "--diag" in args
    with_edge = "--edge" in args
    reuse_src = "--reuse-src" in args
    req = [a for a in args if not a.startswith("--")]
    if not req:
        req = ["S", "FT", "CF", "CFS", "ET", "CF_ET", "CFS_ET", "CF_PT16", "CFS_PT"]

    BASE.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)

    stock_src = BASE / "stock_src"
    if not (reuse_src and stock_src.exists()):
        if stock_src.exists():
            shutil.rmtree(stock_src)
        shutil.copytree(ROOT / "src", stock_src)

    ov_src = BASE / ("diag_src" if diag else "overlay_src")
    if not (reuse_src and ov_src.exists()):
        if ov_src.exists():
            shutil.rmtree(ov_src)
        shutil.copytree(ROOT / "src", ov_src)
        patch_overlay(ov_src, diag=diag)

    for arm in req:
        if arm not in ARMS:
            raise SystemExit(f"unknown arm: {arm}")
        if arm == "S":
            if diag:
                continue
            build_arm(arm, [], stock_src, diag=False, with_edge=with_edge)
        else:
            build_arm(arm, ARMS[arm], ov_src, diag=diag, with_edge=with_edge)


if __name__ == "__main__":
    main()
