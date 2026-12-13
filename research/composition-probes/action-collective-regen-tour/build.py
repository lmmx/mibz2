"""Build isolated binaries outside repository `src/`.

- `S`: completely unmodified stock `src/` (`-Clto=fat`)
- `overlay`: single monomorphized overlay binary covering `C`, `FT_Ref`, `SLF_Pool`,
  `SLF_Action`, `SLF_Col4`, `SLF_Regen`, `NSD_Action` (zero branches inside hot loops; `-Clto=fat`)
- `test_edge`: fast correctness & malformed-stream suite (no fat LTO)
- `diag`: stage + per-thread `schedstat` + action-census diagnostic binary (`-Clto=thin`)
"""

import hashlib
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "target" / "acrt" / "build"
BIN = ROOT / "target" / "acrt" / "bin"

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
    """Run call."""
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str, expected: int = 1) -> None:
    """Run swap."""
    text = path.read_text(encoding="utf-8")
    n = text.count(old)
    if n != expected:
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.120}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_overlay(src: Path, diag: bool) -> None:
    """Run patch_overlay."""
    shutil.copy(HERE / "tour_engines.rs", src / "open" / "tour_engines.rs")
    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8")
        + "\n"
        + (HERE / "reclaim_flat.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    # Parameterize lanes.rs with const FLAT_LONG: bool (zero overhead when false)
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

    # Wire monomorphized per-block dispatch into src/open.rs
    open_rs = src / "open.rs"
    swap(
        open_rs,
        "mod endpoint;\nmod lanes;",
        "mod endpoint;\nmod lanes;\npub(crate) mod tour_engines;",
    )
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n    tour: tour_engines::Arena,\n    flat_failed: bool,",
    )
    swap(
        open_rs,
        "        out.resize(n as usize + INLINE, 0);",
        """        #[cfg(diag)]
        let t_pass1_start = std::time::Instant::now();
        out.resize(n as usize + INLINE, 0);""",
    )
    swap(
        open_rs,
        "        Some(self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, &out[..], &heads))",
        """        #[cfg(diag)]
        let pass1_ns = t_pass1_start.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        tour_engines::record_diag_stages(pass1_ns, 0, 0);
        let res = self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, &out[..], &heads);
        if self.flat_failed {
            return None;
        }
        Some(res)""",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        let mode = tour_engines::arm_mode();
        let is_flat = matches!(mode, 1..=5);
        let is_action = matches!(mode, 3..=6);
        self.flat_failed = false;
        tour_engines::record_call();
        let need = if INDUCE {
            if is_flat {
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
        if mode != tour_engines::MODE_FT_REF {
            self.spelling.clear();
            if INDUCE && n >= 65_536 {
                self.spelling.reserve_exact(48 * 1024);
            }
        }""",
    )
    induce_old = """        let mut cursors = if INDUCE {
            #[cfg(feature = "a6b-endpoint-redesign")]
            if use_redesign {
                self.induced_redesigned(ns, n, &first, &mut write, &thin, &mut stats)
            } else {
                self.induced(ns, n, &thin, &mut stats)
            }
            #[cfg(not(feature = "a6b-endpoint-redesign"))]
            self.induced(ns, n, &thin, &mut stats)
        }"""
    induce_new = """        #[cfg(diag)]
        let t_induce = std::time::Instant::now();
        let mut cursors = if INDUCE {
            match mode {
                tour_engines::MODE_C => {
                    let c = self.induced(ns, n, &thin, &mut stats);
                    #[cfg(diag)]
                    tour_engines::record_diag_dict(self.lens.len(), 0, 0, self.spelling.len());
                    c
                }
                tour_engines::MODE_FT_REF => match self.induced_flat_ref(ns, n, &thin, &mut stats) {
                    Some((c, stop)) => {
                        #[cfg(diag)]
                        tour_engines::record_diag_dict(self.lens.len(), 0, 0, stop);
                        let _ = stop;
                        c
                    }
                    None => {
                        self.flat_failed = true;
                        tour_engines::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                },
                tour_engines::MODE_SLF_POOL => match self.induced_reclaim_flat_legacy(ns, n, &thin, &mut stats) {
                    Some((c, used)) => {
                        #[cfg(diag)]
                        tour_engines::record_diag_dict(self.lens.len(), 0, 0, used);
                        let _ = used;
                        c
                    }
                    None => {
                        self.flat_failed = true;
                        tour_engines::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                },
                tour_engines::MODE_SLF_ACTION
                | tour_engines::MODE_SLF_COL4
                | tour_engines::MODE_SLF_REGEN => match self.induced_reclaim_flat_action(ns, n, &thin, &mut stats) {
                    Some((c, used)) => {
                        #[cfg(diag)]
                        tour_engines::record_diag_dict(
                            self.tour.dict.total_codes(),
                            self.tour.dict.short_lens.len(),
                            self.tour.dict.long_spans.len(),
                            used,
                        );
                        let _ = used;
                        c
                    }
                    None => {
                        self.flat_failed = true;
                        tour_engines::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                },
                _ => {
                    let (c, used) = self.induced_nsd_action(ns, n, &thin, &mut stats);
                    #[cfg(diag)]
                    tour_engines::record_diag_dict(
                        self.tour.dict.total_codes(),
                        self.tour.dict.short_lens.len(),
                        self.tour.dict.long_spans.len(),
                        used,
                    );
                    let _ = used;
                    c
                }
            }
        }"""
    swap(open_rs, induce_old, induce_new)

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
        "        let total_codes = if INDUCE && is_action { self.tour.dict.total_codes() } else { self.lens.len() };\n        let wide = total_codes - 1 > (u32::MAX >> bits) as usize;",
    )
    swap(
        open_rs,
        "        let xor = !lanes::fits(wide, self.lens.len(), m, bits);",
        "        let xor = !lanes::fits(wide, total_codes, m, bits);",
    )
    swap(
        open_rs,
        "        if QUEUE && !wide && m >= 65_536 && xor {",
        "        if mode == tour_engines::MODE_C && QUEUE && !wide && m >= 65_536 && xor {",
    )
    swap(
        open_rs,
        "        (stats, mark, bits)\n    }",
        """        #[cfg(diag)]
        tour_engines::record_diag_stages(0, induce_ns, t_wire.elapsed().as_nanos() as u64);
        (stats, mark, bits)
    }""",
    )

    walk_old = """    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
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
    }"""
    walk_new = """    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        let mode = tour_engines::arm_mode();
        let eligible = self.predecessor.is_none() && self.extra.is_empty();
        match mode {
            tour_engines::MODE_C => {
                let use_lanes = self.predecessor.is_none()
                    && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
                if use_lanes {
                    lanes::walk::<false>(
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
                    walk_slices::<false>(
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
                tour_engines::record_caps(
                    self.spelling.capacity(),
                    self.spelling.len(),
                    0,
                    self.inline16.capacity() * INLINE,
                    0,
                    self.edges.capacity() * 4,
                );
            }
            tour_engines::MODE_FT_REF => {
                if !self.tour.try_walk_ref(
                    &mut self.edges[..m],
                    eligible,
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                ) {
                    tour_engines::record_fallback();
                    if self.predecessor.is_none()
                        && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits)
                    {
                        lanes::walk::<true>(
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
                        walk_slices::<true>(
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
                }
                tour_engines::record_caps(
                    self.spelling.capacity(),
                    self.spelling.len(),
                    0,
                    self.inline16.capacity() * INLINE,
                    0,
                    self.edges.capacity() * 4,
                );
            }
            tour_engines::MODE_SLF_POOL => {
                if !self.tour.try_walk_slf_pool(
                    &mut self.edges[..m],
                    eligible,
                    mark,
                    bits,
                    &self.inline16,
                    &self.lens,
                    &self.spelling,
                    n,
                    out,
                ) {
                    tour_engines::record_fallback();
                    if self.predecessor.is_none()
                        && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits)
                    {
                        lanes::walk::<true>(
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
                        walk_slices::<true>(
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
                }
                tour_engines::record_caps(
                    self.spelling.capacity(),
                    self.spelling.len(),
                    self.tour.tm_scratch.capacity(),
                    self.inline16.capacity() * INLINE,
                    0,
                    self.edges.capacity() * 4,
                );
            }
            tour_engines::MODE_SLF_ACTION | tour_engines::MODE_NSD_ACTION => {
                if !self.tour.try_walk_action::<true>(
                    &mut self.edges[..m],
                    eligible,
                    mark,
                    bits,
                    &self.spelling,
                    n,
                    out,
                ) {
                    tour_engines::record_fallback();
                    tour_engines::emit_action_fallback::<true>(
                        &self.edges[..m],
                        &self.extra,
                        &self.tour.dict,
                        &self.spelling,
                        n,
                        mark,
                        bits,
                        out,
                    );
                }
                tour_engines::record_caps(
                    self.spelling.capacity(),
                    self.spelling.len(),
                    self.tour.tm_scratch.capacity(),
                    self.tour.dict.short_slots.capacity() * INLINE + self.tour.dict.short_lens.capacity(),
                    self.tour.dict.long_spans.capacity() * std::mem::size_of::<tour_engines::LongSpan>(),
                    self.edges.capacity() * 4,
                );
            }
            tour_engines::MODE_SLF_COL4 => {
                if !self.tour.try_walk_col4::<true>(
                    &mut self.edges[..m],
                    eligible,
                    mark,
                    bits,
                    &self.spelling,
                    n,
                    out,
                ) {
                    tour_engines::record_fallback();
                    tour_engines::emit_action_fallback::<true>(
                        &self.edges[..m],
                        &self.extra,
                        &self.tour.dict,
                        &self.spelling,
                        n,
                        mark,
                        bits,
                        out,
                    );
                }
                tour_engines::record_caps(
                    self.spelling.capacity(),
                    self.spelling.len(),
                    self.tour.tm_scratch.capacity(),
                    self.tour.dict.short_slots.capacity() * INLINE + self.tour.dict.short_lens.capacity(),
                    self.tour.dict.long_spans.capacity() * std::mem::size_of::<tour_engines::LongSpan>(),
                    self.edges.capacity() * 4,
                );
            }
            _ => {
                if !self.tour.try_walk_regen::<true>(
                    &mut self.edges[..m],
                    eligible,
                    mark,
                    bits,
                    &self.spelling,
                    n,
                    out,
                ) {
                    tour_engines::record_fallback();
                    tour_engines::emit_action_fallback::<true>(
                        &self.edges[..m],
                        &self.extra,
                        &self.tour.dict,
                        &self.spelling,
                        n,
                        mark,
                        bits,
                        out,
                    );
                }
                tour_engines::record_caps(
                    self.spelling.capacity(),
                    self.spelling.len(),
                    self.tour.tm_scratch.capacity(),
                    self.tour.dict.short_slots.capacity() * INLINE + self.tour.dict.short_lens.capacity(),
                    self.tour.dict.long_spans.capacity() * std::mem::size_of::<tour_engines::LongSpan>(),
                    self.edges.capacity() * 4,
                );
            }
        }
    }"""
    swap(open_rs, walk_old, walk_new)

    # Parameterize walk_slices and emit with const FLAT_LONG: bool
    swap(open_rs, "fn walk_slices(", "fn walk_slices<const FLAT_LONG: bool>(")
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
            if FLAT_LONG && at < n {
                out[at] = inline16[code][8];
                at += 1;
            }
        }""",
    )

    # Expose telemetry in src/lib.rs
    lib_rs = src / "lib.rs"
    lib_rs.write_text(
        lib_rs.read_text(encoding="utf-8")
        + """
pub fn acrt_configure(mode: u8) {
    open::tour_engines::configure(mode);
}
pub fn acrt_stats() -> [usize; 12] {
    open::tour_engines::stats()
}
pub fn acrt_diag_stats() -> [u64; 18] {
    open::tour_engines::diag_stats()
}
""",
        encoding="utf-8",
    )

    if diag:
        par = src / "parallel.rs"
        swap(
            par,
            ".spawn(move || work(&shared, &job_rx))",
            """.spawn(move || {
                        let _t0 = crate::open::tour_engines::read_thread_schedstat();
                        work(&shared, &job_rx);
                        crate::open::tour_engines::record_thread_exit(1, _t0);
                    })""",
        )
        swap(
            par,
            ".spawn(move || scanner(&sh, in_rx, job_tx))",
            """.spawn(move || {
                    let _t0 = crate::open::tour_engines::read_thread_schedstat();
                    scanner(&sh, in_rx, job_tx);
                    crate::open::tour_engines::record_thread_exit(0, _t0);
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
                    let _t0 = crate::open::tour_engines::read_thread_schedstat();
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    crate::open::tour_engines::record_thread_exit(2, _t0);
                    v
                })""",
        )
        swap(
            pool,
            "s.spawn(move || pool_ref.worker(k, worker));",
            """s.spawn(move || {
                let _t0 = crate::open::tour_engines::read_thread_schedstat();
                pool_ref.worker(k, worker);
                crate::open::tour_engines::record_thread_exit(1, _t0);
            });""",
        )


def sha256(p: Path) -> str:
    """Run sha256."""
    return hashlib.sha256(p.read_bytes()).hexdigest()


def main() -> None:
    """Run main."""
    targets = set(sys.argv[1:]) if len(sys.argv) > 1 else {"S", "overlay", "edge", "diag"}
    BASE.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)

    if "S" in targets and not (BIN / "S").exists():
        s_src = BASE / "src_S"
        if s_src.exists():
            shutil.rmtree(s_src)
        shutil.copytree(ROOT / "src", s_src)
        lib = BASE / "libmibz2_S.rlib"
        call(
            [
                "rustc",
                *COMMON_FLAGS,
                "--crate-type=rlib",
                "--crate-name=mibz2",
                s_src / "lib.rs",
                "-o",
                lib,
            ]
        )
        call(
            [
                "rustc",
                *COMMON_FLAGS,
                "-Clto=fat",
                "--extern",
                f"mibz2={lib}",
                HERE / "driver.rs",
                "-o",
                BIN / "S",
            ]
        )
        print(f"BUILT S       {(BIN / 'S').stat().st_size:>10d} B  sha256={sha256(BIN / 'S')[:16]}")

    if "overlay" in targets or "edge" in targets:
        ov_src = BASE / "src_overlay"
        lib = BASE / "libmibz2_overlay.rlib"
        if "overlay" in targets or not lib.exists():
            if ov_src.exists():
                shutil.rmtree(ov_src)
            shutil.copytree(ROOT / "src", ov_src)
            patch_overlay(ov_src, diag=False)
            call(
                [
                    "rustc",
                    *COMMON_FLAGS,
                    "--cfg",
                    "overlay",
                    "--crate-type=rlib",
                    "--crate-name=mibz2",
                    ov_src / "lib.rs",
                    "-o",
                    lib,
                ]
            )
        if "overlay" in targets:
            call(
                [
                    "rustc",
                    *COMMON_FLAGS,
                    "-Clto=fat",
                    "--cfg",
                    "overlay",
                    "--extern",
                    f"mibz2={lib}",
                    HERE / "driver.rs",
                    "-o",
                    BIN / "overlay",
                ]
            )
            print(
                f"BUILT overlay {(BIN / 'overlay').stat().st_size:>10d} B  sha256={sha256(BIN / 'overlay')[:16]}"
            )
        if "edge" in targets:
            call(
                [
                    "rustc",
                    "--edition=2021",
                    "-Copt-level=2",
                    "--cfg",
                    'feature="pooled-division"',
                    "--cfg",
                    "overlay",
                    "--extern",
                    f"mibz2={lib}",
                    HERE / "test_edge.rs",
                    "-o",
                    BIN / "test_edge",
                ]
            )
            print(
                f"BUILT edge    {(BIN / 'test_edge').stat().st_size:>10d} B  sha256={sha256(BIN / 'test_edge')[:16]}"
            )

    if "diag" in targets:
        d_src = BASE / "src_diag"
        if d_src.exists():
            shutil.rmtree(d_src)
        shutil.copytree(ROOT / "src", d_src)
        patch_overlay(d_src, diag=True)
        lib = BASE / "libmibz2_diag.rlib"
        call(
            [
                "rustc",
                *COMMON_FLAGS,
                "--cfg",
                "overlay",
                "--cfg",
                "diag",
                "--crate-type=rlib",
                "--crate-name=mibz2",
                d_src / "lib.rs",
                "-o",
                lib,
            ]
        )
        call(
            [
                "rustc",
                "--edition=2021",
                "-Copt-level=3",
                "--cfg",
                'feature="pooled-division"',
                "--cfg",
                "overlay",
                "--cfg",
                "diag",
                "--extern",
                f"mibz2={lib}",
                HERE / "driver.rs",
                "-o",
                BIN / "diag",
            ]
        )
        print(
            f"BUILT diag    {(BIN / 'diag').stat().st_size:>10d} B  sha256={sha256(BIN / 'diag')[:16]}"
        )


if __name__ == "__main__":
    main()
