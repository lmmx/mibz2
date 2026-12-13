"""Build isolated stock, overlay, diag, census, and test_edge binaries outside repository `src/`."""

import hashlib
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "target" / "action64-mw" / "build"
BIN = ROOT / "target" / "action64-mw" / "bin"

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


def patch_overlay(src: Path, diag: bool, census: bool) -> None:
    """Apply Action64 + RegFlat7 + MacroWindow overlay cleanly to a scratch `src/` copy."""
    # 1. Copy safe overlay modules
    shutil.copy(HERE / "macrowindow.rs", src / "open" / "macrowindow.rs")
    ep_dir = src / "open" / "endpoint"
    ep_dir.mkdir(exist_ok=True)
    shutil.copy(HERE / "flat_arena.rs", ep_dir / "flat_arena.rs")

    # 2. Append RegFlat7 + Flat reference to endpoint.rs
    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8")
        + "\n"
        + (HERE / "action64_induce.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    # 3. Parameterize lanes.rs with const FLAT_LONG: bool for reference FT/F fallback parity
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

    # 4. Wire Action64 + RegFlat7 + MacroWindow into open.rs
    open_rs = src / "open.rs"
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        """    lanes: lanes::Arena,
    lanes_a64: macrowindow::LanesA64Arena,
    mw: macrowindow::MacroArena,
    tour: macrowindow::TourArena,
    actions: Vec<u64>,
    flat_scratch: Vec<u8>,
    dict_used: u8,
    a64_used: bool,
    flat_failed: bool,""",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        let dm = if INDUCE { macrowindow::dict_mode() } else { macrowindow::DICT_STOCK };
        let use_a64 = INDUCE && macrowindow::uses_action64(dm);
        self.dict_used = dm;
        self.a64_used = use_a64;
        self.flat_failed = false;
        macrowindow::record_open_entry(dm == macrowindow::DICT_REGFLAT0 || dm == macrowindow::DICT_REGFLAT1);
        let need = if INDUCE {
            match dm {
                macrowindow::DICT_REGFLAT0 | macrowindow::DICT_REGFLAT1 => {
                    self.arena_words_regflat7(ns, m as usize)
                }
                macrowindow::DICT_FLAT => self.arena_words_flat(ns, m as usize),
                _ => self.arena_words(ns, m as usize),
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
        if dm != macrowindow::DICT_FLAT {
            self.spelling.clear();
            if INDUCE && n >= 65_536 && dm != macrowindow::DICT_REGFLAT0 && dm != macrowindow::DICT_REGFLAT1 {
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
            match dm {
                macrowindow::DICT_REGFLAT0 => {
                    match self.induced_regflat7::<false>(ns, n, &thin, &mut stats) {
                        Some((c, sp_used, sc_used)) => {
                            #[cfg(diag)]
                            macrowindow::record_diag_dict(self.actions.len(), sp_used, sc_used);
                            #[cfg(census)]
                            macrowindow::record_census_actions(&self.actions);
                            let _ = (sp_used, sc_used);
                            c
                        }
                        None => {
                            self.flat_failed = true;
                            macrowindow::record_overflow();
                            return (stats, mark, 1);
                        }
                    }
                }
                macrowindow::DICT_REGFLAT1 => {
                    match self.induced_regflat7::<true>(ns, n, &thin, &mut stats) {
                        Some((c, sp_used, sc_used)) => {
                            #[cfg(diag)]
                            macrowindow::record_diag_dict(self.actions.len(), sp_used, sc_used);
                            #[cfg(census)]
                            macrowindow::record_census_actions(&self.actions);
                            let _ = (sp_used, sc_used);
                            c
                        }
                        None => {
                            self.flat_failed = true;
                            macrowindow::record_overflow();
                            return (stats, mark, 1);
                        }
                    }
                }
                macrowindow::DICT_FLAT => match self.induced_flat(ns, n, &thin, &mut stats) {
                    Some((c, stop)) => {
                        #[cfg(diag)]
                        macrowindow::record_diag_dict(self.lens.len(), stop, 0);
                        let _ = stop;
                        c
                    }
                    None => {
                        self.flat_failed = true;
                        macrowindow::record_overflow();
                        return (stats, mark, 1);
                    }
                },
                macrowindow::DICT_STOCK_A64 => {
                    let c = self.induced(ns, n, &thin, &mut stats);
                    self.pack_stock_to_action64();
                    #[cfg(diag)]
                    macrowindow::record_diag_dict(self.actions.len(), self.spelling.len(), 0);
                    #[cfg(census)]
                    macrowindow::record_census_actions(&self.actions);
                    c
                }
                _ => {
                    let c = self.induced(ns, n, &thin, &mut stats);
                    #[cfg(diag)]
                    macrowindow::record_diag_dict(self.lens.len(), self.spelling.len(), 0);
                    c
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
        "        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;",
        """        let nwords = if self.a64_used { self.actions.len() } else { self.lens.len() };
        let wide = nwords - 1 > (u32::MAX >> bits) as usize;""",
    )
    swap(
        open_rs,
        "        let xor = !lanes::fits(wide, self.lens.len(), m, bits);",
        "        let xor = !lanes::fits(wide, nwords, m, bits);",
    )
    swap(
        open_rs,
        "        (stats, mark, bits)\n    }",
        """        #[cfg(diag)]
        let wire_ns = t_wire.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        macrowindow::record_diag_stages(0, induce_ns, wire_ns, 0);
        #[cfg(census)]
        if self.a64_used && self.predecessor.is_none() && self.extra.is_empty() {
            macrowindow::record_census_visits_a64(&self.edges[..m as usize], bits, &self.actions);
        }
        let dict_cap = if self.a64_used {
            self.actions.capacity() * std::mem::size_of::<u64>()
        } else {
            self.inline16.capacity() * INLINE + self.lens.capacity()
        };
        macrowindow::record_capacities(
            self.spelling.capacity(),
            self.flat_scratch.capacity(),
            dict_cap,
            self.edges.capacity() * std::mem::size_of::<u32>(),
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
        macrowindow::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);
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
        """    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        let wm = macrowindow::walk_mode();
        let eligible = self.predecessor.is_none() && self.extra.is_empty();
        if self.a64_used {
            if eligible {
                let done = match wm {
                    macrowindow::WALK_MW512 => self.mw.try_walk_a64::<512, 16, 4096>(
                        &mut self.edges[..m], mark, bits, &self.actions, &self.spelling, n, out,
                    ),
                    macrowindow::WALK_MW1024 => self.mw.try_walk_a64::<1024, 16, 4096>(
                        &mut self.edges[..m], mark, bits, &self.actions, &self.spelling, n, out,
                    ),
                    macrowindow::WALK_MW2048 => self.mw.try_walk_a64::<2048, 16, 4096>(
                        &mut self.edges[..m], mark, bits, &self.actions, &self.spelling, n, out,
                    ),
                    macrowindow::WALK_MW4096 => self.mw.try_walk_a64::<4096, 16, 4096>(
                        &mut self.edges[..m], mark, bits, &self.actions, &self.spelling, n, out,
                    ),
                    macrowindow::WALK_MW1024_A32 => self.mw.try_walk_a64::<1024, 32, 4096>(
                        &mut self.edges[..m], mark, bits, &self.actions, &self.spelling, n, out,
                    ),
                    macrowindow::WALK_MW2048_A32 => self.mw.try_walk_a64::<2048, 32, 4096>(
                        &mut self.edges[..m], mark, bits, &self.actions, &self.spelling, n, out,
                    ),
                    macrowindow::WALK_MW1024_A32_S2K => self.mw.try_walk_a64::<1024, 32, 2048>(
                        &mut self.edges[..m], mark, bits, &self.actions, &self.spelling, n, out,
                    ),
                    macrowindow::WALK_TOUR => self.tour.try_walk_a64(
                        &mut self.edges[..m], mark, bits, &self.actions, &self.spelling, n, out,
                    ),
                    _ => false,
                };
                if done {
                    return;
                }
            }
            if eligible && lanes::fits(false, self.actions.len(), m as u32, bits) {
                macrowindow::walk_lanes_a64(
                    &mut self.edges[..m],
                    &self.spelling,
                    &self.actions,
                    n,
                    mark,
                    bits,
                    &mut self.lanes_a64,
                    out,
                );
            } else {
                macrowindow::record_fallback();
                if let Some(before) = self.predecessor {
                    macrowindow::emit_bidirectional_a64(
                        &self.edges[..m], &self.spelling, &self.actions, n, mark, before, bits, out,
                    );
                } else {
                    macrowindow::emit_a64(
                        &self.edges[..m], &self.extra, &self.spelling, &self.actions, n, mark, bits, out,
                    );
                }
            }
            return;
        }
        // Legacy inline16 + lens path (Stock C, T, S_MW*, Flat FT)
        if self.dict_used == macrowindow::DICT_FLAT {
            self.walk_legacy::<true>(n, m, mark, bits, out, wm, eligible);
        } else {
            self.walk_legacy::<false>(n, m, mark, bits, out, wm, eligible);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn walk_legacy<const FLAT_LONG: bool>(
        &mut self,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        out: &mut Vec<u8>,
        wm: u8,
        eligible: bool,
    ) {
        if eligible {
            let done = match wm {
                macrowindow::WALK_TOUR => self.tour.try_walk_legacy::<FLAT_LONG>(
                    &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                ),
                macrowindow::WALK_MW1024 if !FLAT_LONG => self.mw.try_walk_stock::<1024, 16, 4096>(
                    &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                ),
                macrowindow::WALK_MW2048 if !FLAT_LONG => self.mw.try_walk_stock::<2048, 16, 4096>(
                    &mut self.edges[..m], mark, bits, &self.inline16, &self.lens, &self.spelling, n, out,
                ),
                _ => false,
            };
            if done {
                return;
            }
        }
        let use_lanes = eligible && lanes::fits(false, self.lens.len(), m as u32, bits);
        if use_lanes {
            macrowindow::record_lanes();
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
            macrowindow::record_fallback();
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
        f.write("\npub(crate) mod macrowindow;\n")

    # 5. Export configuration & stats in lib.rs
    with (src / "lib.rs").open("a", encoding="utf-8") as f:
        f.write(
            "\npub use open::macrowindow::{"
            "configure as mw_configure, stats as mw_stats, "
            "diag_stats as mw_diag_stats, census_stats as mw_census_stats};\n"
            "pub mod mw_consts { pub use crate::open::macrowindow::{"
            "DICT_STOCK, DICT_FLAT, DICT_REGFLAT0, DICT_REGFLAT1, DICT_STOCK_A64, "
            "WALK_LANES, WALK_MW512, WALK_MW1024, WALK_MW2048, WALK_MW4096, "
            "WALK_MW1024_A32, WALK_MW2048_A32, WALK_MW1024_A32_S2K, WALK_TOUR}; }\n"
        )

    # 6. Diagnostic-only per-thread schedstat hooks
    if diag:
        par = src / "parallel.rs"
        swap(
            par,
            ".spawn(move || work(&shared, &job_rx))",
            """.spawn(move || {
                        let _t0 = crate::open::macrowindow::read_thread_schedstat();
                        work(&shared, &job_rx);
                        crate::open::macrowindow::record_thread_exit(1, _t0);
                    })""",
        )
        swap(
            par,
            ".spawn(move || scanner(&sh, in_rx, job_tx))",
            """.spawn(move || {
                    let _t0 = crate::open::macrowindow::read_thread_schedstat();
                    scanner(&sh, in_rx, job_tx);
                    crate::open::macrowindow::record_thread_exit(0, _t0);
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
                    let _t0 = crate::open::macrowindow::read_thread_schedstat();
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    crate::open::macrowindow::record_thread_exit(2, _t0);
                    v
                })""",
        )
        swap(
            pool,
            "s.spawn(move || pool_ref.worker(k, worker));",
            """s.spawn(move || {
                let _t0 = crate::open::macrowindow::read_thread_schedstat();
                pool_ref.worker(k, worker);
                crate::open::macrowindow::record_thread_exit(1, _t0);
            });""",
        )
    _ = census


def build_variant(
    name: str, src: Path, extra_cfg: list[str], extra_bin: tuple[str, Path] | None = None
) -> None:
    """Compile a scratch `mibz2` rlib and driver binary."""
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
    out_bin = BIN / name
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            "-Clto=fat",
            *extra_cfg,
            "--extern",
            f"mibz2={lib}",
            HERE / "driver.rs",
            "-o",
            out_bin,
        ]
    )
    if extra_bin is not None:
        bname, bsrc = extra_bin
        call(
            [
                "rustc",
                *COMMON_FLAGS,
                "-Clto=fat",
                *extra_cfg,
                "--extern",
                f"mibz2={lib}",
                bsrc,
                "-o",
                BIN / bname,
            ]
        )


def sha256(p: Path) -> str:
    """Return the lowercase hex SHA-256 digest of file `p`."""
    return hashlib.sha256(p.read_bytes()).hexdigest()


def main() -> None:
    """Build stock, overlay, diag, census, and test_edge binaries in `target/action64-mw/`."""
    import sys

    wanted = set(sys.argv[1:]) or {"stock", "overlay", "diag", "census"}
    BASE.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)

    def fresh(name: str) -> Path:
        p = BASE / name
        if p.exists():
            shutil.rmtree(p)
        shutil.copytree(ROOT / "src", p)
        return p

    if "stock" in wanted:
        build_variant("stock", fresh("stock_src"), [])
    if "overlay" in wanted:
        ov_src = fresh("overlay_src")
        patch_overlay(ov_src, diag=False, census=False)
        build_variant("overlay", ov_src, ["--cfg", "overlay"], ("test_edge", HERE / "test_edge.rs"))
    if "diag" in wanted:
        diag_src = fresh("diag_src")
        patch_overlay(diag_src, diag=True, census=False)
        build_variant("diag", diag_src, ["--cfg", "overlay", "--cfg", "diag"])
    if "census" in wanted:
        cen_src = fresh("census_src")
        patch_overlay(cen_src, diag=False, census=True)
        build_variant("census", cen_src, ["--cfg", "overlay", "--cfg", "census"])

    for b in ("stock", "overlay", "diag", "census", "test_edge"):
        p = BIN / b
        if p.exists():
            print(f"BUILT {b:10s} {p.stat().st_size:>10d} B  sha256={sha256(p)[:16]}")


if __name__ == "__main__":
    main()
