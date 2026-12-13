"""Build isolated stock, overlay, diag, and edge-test binaries outside repository `src/`."""

import hashlib
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "target" / "out-tail-tour" / "build"
BIN = ROOT / "target" / "out-tail-tour" / "bin"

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


def patch_overlay(src: Path, diag: bool) -> None:
    """Apply the OutTailTour + InlineShortFlat + RankCode overlay to a scratch `src/` copy."""
    # 1. Copy safe modules
    shutil.copy(HERE / "out_tail_tour.rs", src / "open" / "out_tail_tour.rs")
    ep_dir = src / "open" / "endpoint"
    ep_dir.mkdir(exist_ok=True)
    shutil.copy(HERE / "flat_arena.rs", ep_dir / "flat_arena.rs")

    # 2. Append inline_flat.rs to endpoint.rs
    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8")
        + "\n"
        + (HERE / "inline_flat.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    # 3. Parameterize lanes.rs with const FLAT_LONG: bool (zero overhead when false)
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

    # 3b. Expose exact outq used_chunks on outq::Heads so OSF can safely use dead out[outq_end..]
    outq = src / "open" / "outq.rs"
    swap(
        outq,
        """pub(super) struct Heads {
    heads: [u32; 256],
    in_out: u32,
}""",
        """pub(super) struct Heads {
    heads: [u32; 256],
    in_out: u32,
    used_chunks: u32,
}

impl Heads {
    #[inline(always)]
    pub(super) fn free_offset(&self, stride: usize) -> usize {
        (self.used_chunks.min(self.in_out) as usize) * 2 * stride
    }
}""",
    )
    swap(
        outq,
        """        Heads {
            heads: self.heads,
            in_out: self.in_out,
        }""",
        """        Heads {
            heads: self.heads,
            in_out: self.in_out,
            used_chunks: self.chunks,
        }""",
        expected=2,
    )

    # 4. Wire runtime-switched arms into open.rs
    open_rs = src / "open.rs"
    swap(
        open_rs,
        "Some(self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, &out[..], &heads))",
        "Some(self.finish::<INDUCE, QUEUE>(&f, ns, records, n, p, limit, &mut out[..], &heads))",
    )
    swap(
        open_rs,
        """        out: &[u8],
        heads: &outq::Heads,
    ) -> (Counts, u32, u32) {""",
        """        out: &mut [u8],
        heads: &outq::Heads,
    ) -> (Counts, u32, u32) {""",
        expected=2,
    )
    swap(
        open_rs,
        """                LIMIT,
                &buf[..],
                &heads,""",
        """                LIMIT,
                &mut buf[..],
                &heads,""",
    )
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n    tour: out_tail_tour::Arena,\n    flat_long_used: bool,\n    flat_failed: bool,",
    )
    # Guard stock begin_inline so switching from RankCode back to Stock in same process resets 0..256
    swap(
        open_rs,
        "    if inline16.len() < 256 {",
        "    if inline16.len() < 256 || inline16[0][0] != 0 || inline16[1][0] != 1 || lens[0] != 1 {",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        let imode = if INDUCE {
            out_tail_tour::induce_mode()
        } else {
            out_tail_tour::INDUCE_STOCK
        };
        let use_ref_flat = imode == out_tail_tour::INDUCE_REF_FLAT;
        self.flat_long_used = use_ref_flat;
        self.flat_failed = false;
        out_tail_tour::record_open_entry();
        let need = if INDUCE {
            if use_ref_flat {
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
        if !use_ref_flat {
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
            match imode {
                out_tail_tour::INDUCE_REF_FLAT => {
                    match self.induced_flat(ns, n, &thin, &mut stats) {
                        Some((c, stop)) => {
                            #[cfg(diag)]
                            out_tail_tour::record_diag_dict(self.lens.len(), stop);
                            let _ = stop;
                            c
                        }
                        None => {
                            self.flat_failed = true;
                            out_tail_tour::record_flat_overflow();
                            return (stats, mark, 1);
                        }
                    }
                }
                out_tail_tour::INDUCE_INLINE_SHORT => {
                    let c = self.induced_inline_short::<false>(ns, n, &thin, &mut stats);
                    #[cfg(diag)]
                    out_tail_tour::record_diag_dict(self.lens.len(), self.spelling.len());
                    c
                }
                out_tail_tour::INDUCE_RANK_INLINE_SHORT => {
                    let c = self.induced_inline_short::<true>(ns, n, &thin, &mut stats);
                    #[cfg(diag)]
                    out_tail_tour::record_diag_dict(self.lens.len(), self.spelling.len());
                    c
                }
                out_tail_tour::INDUCE_OUT_SCRATCH_FLAT => {
                    let outq_end = heads.free_offset(STRIDE);
                    let c = self.induced_out_scratch_flat::<false>(
                        ns,
                        n,
                        &thin,
                        &mut stats,
                        &mut out[outq_end..],
                    );
                    #[cfg(diag)]
                    out_tail_tour::record_diag_dict(self.lens.len(), self.spelling.len());
                    c
                }
                out_tail_tour::INDUCE_RANK_OUT_SCRATCH_FLAT => {
                    let outq_end = heads.free_offset(STRIDE);
                    let c = self.induced_out_scratch_flat::<true>(
                        ns,
                        n,
                        &thin,
                        &mut stats,
                        &mut out[outq_end..],
                    );
                    #[cfg(diag)]
                    out_tail_tour::record_diag_dict(self.lens.len(), self.spelling.len());
                    c
                }
                _ => {
                    let c = self.induced(ns, n, &thin, &mut stats);
                    #[cfg(diag)]
                    out_tail_tour::record_diag_dict(self.lens.len(), self.spelling.len());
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
        "        (stats, mark, bits)\n    }",
        """        #[cfg(diag)]
        let wire_ns = t_wire.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        out_tail_tour::record_diag_stages(0, induce_ns, wire_ns, 0);
        out_tail_tour::record_capacities(
            self.spelling.capacity(),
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
        out_tail_tour::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);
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
        if self.flat_long_used {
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
        ) {
            return;
        }
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            out_tail_tour::record_lanes_walk();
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
            out_tail_tour::record_fallback_walk();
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
        f.write("\npub(crate) mod out_tail_tour;\n")

    # 5. Export configuration & stats in lib.rs
    with (src / "lib.rs").open("a", encoding="utf-8") as f:
        f.write(
            "\npub use open::out_tail_tour::{configure as probe_configure, "
            "stats as probe_stats, diag_stats as probe_diag_stats, "
            "INDUCE_STOCK, INDUCE_REF_FLAT, INDUCE_INLINE_SHORT, INDUCE_RANK_INLINE_SHORT, "
            "INDUCE_OUT_SCRATCH_FLAT, INDUCE_RANK_OUT_SCRATCH_FLAT, "
            "WALK_STOCK, WALK_REF_VEC, WALK_OUT_U16, WALK_OUT_P12, WALK_OUT_FRONTIER, "
            "WALK_OUT_U16_V2, WALK_POOL_U16};\n"
        )

    # 6. Diagnostic-only per-thread schedstat exit hooks (NEVER in timed binaries)
    if diag:
        par = src / "parallel.rs"
        swap(
            par,
            ".spawn(move || work(&shared, &job_rx))",
            """.spawn(move || {
                        let _t0 = crate::open::out_tail_tour::read_thread_schedstat();
                        work(&shared, &job_rx);
                        crate::open::out_tail_tour::record_thread_exit(1, _t0);
                    })""",
        )
        swap(
            par,
            ".spawn(move || scanner(&sh, in_rx, job_tx))",
            """.spawn(move || {
                    let _t0 = crate::open::out_tail_tour::read_thread_schedstat();
                    scanner(&sh, in_rx, job_tx);
                    crate::open::out_tail_tour::record_thread_exit(0, _t0);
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
                    let _t0 = crate::open::out_tail_tour::read_thread_schedstat();
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    crate::open::out_tail_tour::record_thread_exit(2, _t0);
                    v
                })""",
        )
        swap(
            pool,
            "s.spawn(move || pool_ref.worker(k, worker));",
            """s.spawn(move || {
                let _t0 = crate::open::out_tail_tour::read_thread_schedstat();
                pool_ref.worker(k, worker);
                crate::open::out_tail_tour::record_thread_exit(1, _t0);
            });""",
        )


def build_rlib(name: str, src: Path, extra_cfg: list[str]) -> Path:
    """Compile a scratch `mibz2` rlib."""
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
    return lib


def link_bin(name: str, lib: Path, bsrc: Path, extra_cfg: list[str], lto: bool = True) -> None:
    """Link a driver or test binary against `lib`."""
    lto_flags = ["-Clto=fat"] if lto else []
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            *lto_flags,
            *extra_cfg,
            "--extern",
            f"mibz2={lib}",
            bsrc,
            "-o",
            BIN / name,
        ]
    )


def sha256(p: Path) -> str:
    """Return the lowercase hex SHA-256 digest of file `p`."""
    return hashlib.sha256(p.read_bytes()).hexdigest()


def main() -> None:
    """Build stock, overlay, diag, and test_edge binaries in `target/out-tail-tour/`."""
    import sys

    targets = set(sys.argv[1:]) if len(sys.argv) > 1 else {"stock", "overlay", "test_edge", "diag"}
    BASE.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)

    if "stock" in targets and not (BIN / "stock").exists():
        stock_src = BASE / "stock_src"
        if stock_src.exists():
            shutil.rmtree(stock_src)
        shutil.copytree(ROOT / "src", stock_src)
        lib = build_rlib("stock", stock_src, [])
        link_bin("stock", lib, HERE / "driver.rs", [], lto=True)

    if "overlay" in targets or "test_edge" in targets:
        lib = BASE / "libmibz2_overlay.rlib"
        if "rebuild" in targets or not lib.exists():
            ov_src = BASE / "overlay_src"
            if ov_src.exists():
                shutil.rmtree(ov_src)
            shutil.copytree(ROOT / "src", ov_src)
            patch_overlay(ov_src, diag=False)
            lib = build_rlib("overlay", ov_src, ["--cfg", "overlay"])
        if "overlay" in targets:
            link_bin("overlay", lib, HERE / "driver.rs", ["--cfg", "overlay"], lto=True)
        if "test_edge" in targets:
            link_bin("test_edge", lib, HERE / "test_edge.rs", ["--cfg", "overlay"], lto=False)

    if "diag" in targets:
        lib = BASE / "libmibz2_diag.rlib"
        if "rebuild" in targets or not lib.exists():
            diag_src = BASE / "diag_src"
            if diag_src.exists():
                shutil.rmtree(diag_src)
            shutil.copytree(ROOT / "src", diag_src)
            patch_overlay(diag_src, diag=True)
            lib = build_rlib("diag", diag_src, ["--cfg", "overlay", "--cfg", "diag"])
        link_bin("diag", lib, HERE / "driver.rs", ["--cfg", "overlay", "--cfg", "diag"], lto=False)

    for b in ("stock", "overlay", "diag", "test_edge"):
        p = BIN / b
        if p.exists():
            print(f"BUILT {b:10s} {p.stat().st_size:>10d} B  sha256={sha256(p)[:16]}")


if __name__ == "__main__":
    main()
