"""Build isolated zero-dispatch arm binaries for `quantum-tag-shared-pool-tour` outside repo `src/`."""

import hashlib
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "target" / "qt-shared-pool" / "build"
BIN = ROOT / "target" / "qt-shared-pool" / "bin"

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
    "--cfg",
    'feature="pooled-division"',
]

ARMS = {
    "U": [],
    "FT_Ref": ["--cfg", "overlay", "--cfg", "arm_ft_ref"],
    "PT_Flat": ["--cfg", "overlay", "--cfg", "arm_pt_flat"],
    "QT_FlatComp": ["--cfg", "overlay", "--cfg", "arm_qt_flatcomp"],
    "QT_SplitInduce": ["--cfg", "overlay", "--cfg", "arm_qt_split"],
    "QT_SelfDesc15": ["--cfg", "overlay", "--cfg", "arm_qt_selfdesc15"],
}


def call(args):
    """Run a subprocess command and raise on failure."""
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str, expected: int = 1) -> None:
    """Replace an exact expected number of occurrences of `old` with `new` in `path`."""
    text = path.read_text(encoding="utf-8")
    n = text.count(old)
    if n != expected:
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.120}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_overlay(src: Path, diag: bool) -> None:
    """Apply compile-time-selected arm overlay to scratch `src/` (repo `src/` untouched)."""
    # 1. Copy safe modules
    shutil.copy(HERE / "tour_engine.rs", src / "open" / "tour_engine.rs")
    ep_dir = src / "open" / "endpoint"
    ep_dir.mkdir(exist_ok=True)
    shutil.copy(HERE / "flat_arena.rs", ep_dir / "flat_arena.rs")

    # 2. Append hybrid_induce.rs to endpoint.rs
    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8")
        + "\n"
        + (HERE / "hybrid_induce.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    # 3. Parameterize lanes.rs with const FLAT_LONG: bool (compile-time constant, zero overhead)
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

    # 4. Wire compile-time arm hooks into open.rs
    open_rs = src / "open.rs"
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n    tour: tour_engine::Arena,\n    flat_failed: bool,",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        self.flat_failed = false;
        tour_engine::record_open_call();
        let need = if INDUCE {
            if cfg!(any(arm_ft_ref, arm_pt_flat, arm_qt_flatcomp, arm_qt_selfdesc15)) {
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
        if !cfg!(any(arm_ft_ref, arm_pt_flat)) {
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
        let mut flat_stop = 0usize;
        let mut cursors = if INDUCE {
            #[cfg(any(arm_ft_ref, arm_pt_flat))]
            {
                match self.induced_flat_raw(ns, n, &thin, &mut stats) {
                    Some((c, stop)) => {
                        flat_stop = stop;
                        c
                    }
                    None => {
                        self.flat_failed = true;
                        tour_engine::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                }
            }
            #[cfg(arm_qt_flatcomp)]
            {
                match self.induced_flat_comp::<false>(ns, n, &thin, &mut stats) {
                    Some((c, _stop)) => c,
                    None => {
                        self.flat_failed = true;
                        tour_engine::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                }
            }
            #[cfg(arm_qt_selfdesc15)]
            {
                match self.induced_flat_comp::<true>(ns, n, &thin, &mut stats) {
                    Some((c, _stop)) => c,
                    None => {
                        self.flat_failed = true;
                        tour_engine::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                }
            }
            #[cfg(arm_qt_split)]
            {
                self.induced_split(ns, n, &thin, &mut stats)
            }
            #[cfg(not(any(arm_ft_ref, arm_pt_flat, arm_qt_flatcomp, arm_qt_selfdesc15, arm_qt_split)))]
            {
                self.induced(ns, n, &thin, &mut stats)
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
        tour_engine::record_diag_stages(0, induce_ns, wire_ns, 0);
        let spell_used = if cfg!(any(arm_ft_ref, arm_pt_flat)) {
            flat_stop
        } else {
            self.spelling.len()
        };
        tour_engine::record_capacities(
            self.spelling.capacity(),
            spell_used,
            self.edges.capacity() * std::mem::size_of::<u32>(),
            self.inline16.capacity() * INLINE,
            self.lens.len(),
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
        tour_engine::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);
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
        const FLAT_LONG: bool = cfg!(any(arm_ft_ref, arm_pt_flat));
        let eligible = self.predecessor.is_none() && self.extra.is_empty();
        let took_tour = {
            #[cfg(arm_ft_ref)]
            {
                self.tour.try_walk_vec::<true>(
                    &mut self.edges[..m], eligible, mark, bits, &self.inline16, &self.lens,
                    &self.spelling, n, out,
                )
            }
            #[cfg(arm_pt_flat)]
            {
                self.tour.try_walk_paged_u16::<true>(
                    &mut self.edges[..m], eligible, mark, bits, &self.inline16, &self.lens,
                    &self.spelling, n, out,
                )
            }
            #[cfg(any(arm_qt_flatcomp, arm_qt_split))]
            {
                self.tour.try_walk_quantum_tag::<false>(
                    &mut self.edges[..m], eligible, mark, bits, &self.inline16, &self.lens,
                    &self.spelling, n, out,
                )
            }
            #[cfg(arm_qt_selfdesc15)]
            {
                self.tour.try_walk_quantum_tag::<true>(
                    &mut self.edges[..m], eligible, mark, bits, &self.inline16, &self.lens,
                    &self.spelling, n, out,
                )
            }
            #[cfg(not(any(arm_ft_ref, arm_pt_flat, arm_qt_flatcomp, arm_qt_split, arm_qt_selfdesc15)))]
            {
                false
            }
        };
        if took_tour {
            return;
        }
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            tour_engine::record_lanes_fallback();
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
            tour_engine::record_emit_fallback();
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

    # Parameterize walk_slices / emit / emit_bidirectional with const FLAT_LONG: bool
    swap(open_rs, "fn walk_slices(", "fn walk_slices<const FLAT_LONG: bool>(")
    swap(
        open_rs,
        "emit_bidirectional(edges, spelling, inline16, lens, n, mark, before, bits, out);",
        "emit_bidirectional::<FLAT_LONG>(edges, spelling, inline16, lens, n, mark, before, bits, out);",
    )
    swap(
        open_rs,
        "emit(edges, extra, spelling, inline16, lens, n, mark, bits, out);",
        "emit::<FLAT_LONG>(edges, extra, spelling, inline16, lens, n, mark, bits, out);",
    )
    swap(open_rs, "fn emit(", "fn emit<const FLAT_LONG: bool>(")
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
            if FLAT_LONG && take == word.len() && at < n {
                out[at] = inline16[code][8];
                at += 1;
            }
        }""",
    )
    swap(open_rs, "fn emit_bidirectional(", "fn emit_bidirectional<const FLAT_LONG: bool>(")
    swap(
        open_rs,
        """        } else {
            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }""",
        """        } else if FLAT_LONG && lf == LONG {
            let word = long_word(&inline[cf], spelling);
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
            if take == word.len() && lo < hi {
                out[lo] = inline[cf][8];
                lo += 1;
            }
        } else {
            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }""",
    )
    swap(
        open_rs,
        """        } else {
            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;
        }""",
        """        } else if FLAT_LONG && lb == LONG {
            let word = long_word(&inline[cb], spelling);
            if lo < hi {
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
        f.write("\npub(crate) mod tour_engine;\n")

    with (src / "lib.rs").open("a", encoding="utf-8") as f:
        f.write(
            "\npub use open::tour_engine::{reset_stats as qt_reset_stats, "
            "stats as qt_stats, census_stats as qt_census_stats, diag_stats as qt_diag_stats};\n"
        )

    if diag:
        par = src / "parallel.rs"
        swap(
            par,
            ".spawn(move || work(&shared, &job_rx))",
            """.spawn(move || {
                        let _t0 = crate::open::tour_engine::read_thread_schedstat();
                        work(&shared, &job_rx);
                        crate::open::tour_engine::record_thread_exit(1, _t0);
                    })""",
        )
        swap(
            par,
            ".spawn(move || scanner(&sh, in_rx, job_tx))",
            """.spawn(move || {
                    let _t0 = crate::open::tour_engine::read_thread_schedstat();
                    scanner(&sh, in_rx, job_tx);
                    crate::open::tour_engine::record_thread_exit(0, _t0);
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
                    let _t0 = crate::open::tour_engine::read_thread_schedstat();
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    crate::open::tour_engine::record_thread_exit(2, _t0);
                    v
                })""",
        )
        swap(
            pool,
            "s.spawn(move || pool_ref.worker(k, worker));",
            """s.spawn(move || {
                let _t0 = crate::open::tour_engine::read_thread_schedstat();
                pool_ref.worker(k, worker);
                crate::open::tour_engine::record_thread_exit(1, _t0);
            });""",
        )


def build_one(
    bin_name: str,
    src: Path,
    extra_cfg: list[str],
    also_edge: bool = False,
    rebuild: bool = False,
) -> None:
    lib = BASE / f"libmibz2_{bin_name}.rlib"
    if rebuild or not lib.exists():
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
    out_bin = BIN / bin_name
    if rebuild or not out_bin.exists():
        call(
            [
                "rustc",
                "--edition=2021",
                "-Copt-level=3",
                "--cfg",
                'feature="pooled-division"',
                *extra_cfg,
                "--extern",
                f"mibz2={lib}",
                HERE / "driver.rs",
                "-o",
                out_bin,
            ]
        )
    edge_bin = BIN / f"edge_{bin_name}"
    if also_edge and (rebuild or not edge_bin.exists()):
        call(
            [
                "rustc",
                "--edition=2021",
                "-Copt-level=3",
                "--cfg",
                'feature="pooled-division"',
                *extra_cfg,
                "--extern",
                f"mibz2={lib}",
                HERE / "test_edge.rs",
                "-o",
                edge_bin,
            ]
        )


def sha256(p: Path) -> str:
    return hashlib.sha256(p.read_bytes()).hexdigest()


def main() -> None:
    args = sys.argv[1:]
    rebuild = "--rebuild" in args
    req = [a for a in args if a != "--rebuild"]
    if not req:
        req = list(ARMS.keys()) + ["census", "diag"]
    BASE.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)

    stock_src = BASE / "stock_src"
    if rebuild or not stock_src.exists():
        if stock_src.exists():
            shutil.rmtree(stock_src)
        shutil.copytree(ROOT / "src", stock_src)

    ov_src = BASE / "overlay_src"
    if rebuild or not ov_src.exists():
        if ov_src.exists():
            shutil.rmtree(ov_src)
        shutil.copytree(ROOT / "src", ov_src)
        patch_overlay(ov_src, diag=False)

    diag_src = BASE / "diag_src"
    if rebuild or not diag_src.exists():
        if diag_src.exists():
            shutil.rmtree(diag_src)
        shutil.copytree(ROOT / "src", diag_src)
        patch_overlay(diag_src, diag=True)

    built = []
    for item in req:
        if item == "U":
            build_one("arm_U", stock_src, [], also_edge=True, rebuild=rebuild)
            built.append("arm_U")
        elif item in ARMS:
            build_one(f"arm_{item}", ov_src, ARMS[item], also_edge=True, rebuild=rebuild)
            built.append(f"arm_{item}")
        elif item == "census":
            for ca in ("QT_FlatComp", "QT_SplitInduce", "QT_SelfDesc15"):
                build_one(f"census_{ca}", ov_src, ARMS[ca] + ["--cfg", "census"], rebuild=rebuild)
                built.append(f"census_{ca}")
        elif item == "diag":
            for da in ("FT_Ref", "PT_Flat", "QT_FlatComp", "QT_SplitInduce", "QT_SelfDesc15"):
                build_one(f"diag_{da}", diag_src, ARMS[da] + ["--cfg", "diag"], rebuild=rebuild)
                built.append(f"diag_{da}")
            build_one("diag_C", diag_src, ["--cfg", "overlay", "--cfg", "diag"], rebuild=rebuild)
            built.append("diag_C")
        else:
            raise ValueError(f"Unknown build target: {item}")

    for b in built:
        p = BIN / b
        print(f"BUILT {b:20s} {p.stat().st_size:>10d} B  sha256={sha256(p)[:16]}")


if __name__ == "__main__":
    main()
