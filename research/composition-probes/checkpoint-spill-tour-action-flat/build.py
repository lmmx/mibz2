"""Build isolated stock, probe, diag, and test_edge binaries outside repository `src/`."""

import hashlib
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "target" / "checktour" / "build"
BIN = ROOT / "target" / "checktour" / "bin"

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
    """Apply the CheckTour x Action-Split Flat overlay to a scratch `src/` copy."""
    # 1. Copy check_tour.rs module and append action_flat.rs to endpoint.rs
    shutil.copy(HERE / "check_tour.rs", src / "open" / "check_tour.rs")
    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8")
        + "\n"
        + (HERE / "action_flat.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    # 2. Parameterize lanes.rs with const FLAT_LONG: bool (zero overhead when false)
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

    # 3. Wire runtime-switched induce + walk modes into open.rs
    open_rs = src / "open.rs"
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n    flat_scratch: Vec<u8>,\n    tour: check_tour::Arena,\n    flat_long: bool,\n    flat_failed: bool,",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        let imode = if INDUCE { check_tour::induce_mode() } else { check_tour::INDUCE_STOCK };
        let use_flat_elim = matches!(
            imode,
            check_tour::INDUCE_NAIVE_FLAT
                | check_tour::INDUCE_SPLIT_FLAT
                | check_tour::INDUCE_SPLIT_FLAT_NOPAIRS
        );
        self.flat_long = imode != check_tour::INDUCE_STOCK;
        self.flat_failed = false;
        check_tour::record_open_entry();
        let need = if INDUCE {
            if use_flat_elim {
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
        if imode != check_tour::INDUCE_NAIVE_FLAT {
            self.spelling.clear();
            if INDUCE && n >= 65_536 && self.spelling.capacity() < 48 * 1024 {
                self.spelling.reserve_exact(48 * 1024 - self.spelling.len());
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
                check_tour::INDUCE_NAIVE_FLAT => match self.induced_flat_naive(ns, n, &thin, &mut stats) {
                    Some((c, stop)) => {
                        #[cfg(diag)]
                        {
                            let lc = self.lens.iter().filter(|&&l| l == LONG).count();
                            check_tour::record_diag_dict(self.lens.len(), lc, stop, stop);
                        }
                        let _ = stop;
                        c
                    }
                    None => {
                        self.flat_failed = true;
                        check_tour::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                },
                check_tour::INDUCE_SPLIT_FLAT => match self.induced_split_flat::<true>(ns, n, &thin, &mut stats) {
                    Some((c, stop)) => {
                        #[cfg(diag)]
                        {
                            let lc = self.lens.iter().filter(|&&l| l == LONG).count();
                            check_tour::record_diag_dict(self.lens.len(), lc, self.spelling.len(), stop);
                        }
                        let _ = stop;
                        c
                    }
                    None => {
                        self.flat_failed = true;
                        check_tour::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                },
                check_tour::INDUCE_SPLIT_FLAT_NOPAIRS => match self.induced_split_flat::<false>(ns, n, &thin, &mut stats) {
                    Some((c, stop)) => {
                        #[cfg(diag)]
                        {
                            let lc = self.lens.iter().filter(|&&l| l == LONG).count();
                            check_tour::record_diag_dict(self.lens.len(), lc, self.spelling.len(), stop);
                        }
                        let _ = stop;
                        c
                    }
                    None => {
                        self.flat_failed = true;
                        check_tour::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                },
                check_tour::INDUCE_SPLIT_DAG => {
                    let c = self.induced_split_dag(ns, n, &thin, &mut stats);
                    #[cfg(diag)]
                    {
                        let lc = self.lens.iter().filter(|&&l| l == LONG).count();
                        check_tour::record_diag_dict(self.lens.len(), lc, self.spelling.len(), 0);
                    }
                    c
                }
                _ => {
                    let c = self.induced(ns, n, &thin, &mut stats);
                    #[cfg(diag)]
                    {
                        let lc = self.lens.iter().filter(|&&l| l == LONG).count();
                        check_tour::record_diag_dict(self.lens.len(), lc, self.spelling.len(), 0);
                    }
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
        check_tour::record_diag_stages(0, induce_ns, wire_ns, 0);
        check_tour::record_capacities(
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
        check_tour::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);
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
        if self.flat_long {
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
            check_tour::record_lanes_walk();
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
            check_tour::record_fallback_walk();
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
        f.write("\npub(crate) mod check_tour;\n")

    # 4. Export configuration & stats in lib.rs
    with (src / "lib.rs").open("a", encoding="utf-8") as f:
        f.write(
            "\npub use open::check_tour::{\n"
            "    configure as checktour_configure,\n"
            "    stats as checktour_stats,\n"
            "    diag_stats as checktour_diag_stats,\n"
            "    INDUCE_STOCK, INDUCE_NAIVE_FLAT, INDUCE_SPLIT_DAG,\n"
            "    INDUCE_SPLIT_FLAT, INDUCE_SPLIT_FLAT_NOPAIRS,\n"
            "    WALK_LANES, WALK_TOUR96, WALK_CHECK_0K,\n"
            "    WALK_CHECK_64K, WALK_CHECK_128K, WALK_CHECK_256K,\n"
            "};\n"
        )

    # 5. Diagnostic-only per-thread schedstat exit hooks (NEVER in timed binaries)
    if diag:
        par = src / "parallel.rs"
        swap(
            par,
            ".spawn(move || work(&shared, &job_rx))",
            """.spawn(move || {
                        let _t0 = crate::open::check_tour::read_thread_schedstat();
                        work(&shared, &job_rx);
                        crate::open::check_tour::record_thread_exit(1, _t0);
                    })""",
        )
        swap(
            par,
            ".spawn(move || scanner(&sh, in_rx, job_tx))",
            """.spawn(move || {
                    let _t0 = crate::open::check_tour::read_thread_schedstat();
                    scanner(&sh, in_rx, job_tx);
                    crate::open::check_tour::record_thread_exit(0, _t0);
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
                    let _t0 = crate::open::check_tour::read_thread_schedstat();
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    crate::open::check_tour::record_thread_exit(2, _t0);
                    v
                })""",
        )
        swap(
            pool,
            "s.spawn(move || pool_ref.worker(k, worker));",
            """s.spawn(move || {
                let _t0 = crate::open::check_tour::read_thread_schedstat();
                pool_ref.worker(k, worker);
                crate::open::check_tour::record_thread_exit(1, _t0);
            });""",
        )


def build_variant(
    name: str, src: Path, extra_cfg: list[str], extra_bin: tuple[str, Path] | None = None
) -> None:
    """Compile a scratch `mibz2` rlib and driver binary (plus optional helper binary)."""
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


def prepare_src(name: str, diag: bool | None) -> Path:
    """Create a fresh scratch copy of `src/` and optionally apply the overlay."""
    dst = BASE / f"{name}_src"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(ROOT / "src", dst)
    if diag is not None:
        patch_overlay(dst, diag=diag)
    return dst


def compile_rlib(name: str, src: Path, extra_cfg: list[str]) -> Path:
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


def compile_bin(out_name: str, lib: Path, src_rs: Path, extra_cfg: list[str]) -> Path:
    """Compile a fat-LTO binary against a prebuilt scratch `mibz2` rlib."""
    out_bin = BIN / out_name
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            "-Clto=fat",
            *extra_cfg,
            "--extern",
            f"mibz2={lib}",
            src_rs,
            "-o",
            out_bin,
        ]
    )
    return out_bin


def main() -> None:
    """Build stock, probe, diag, and test_edge binaries (all or a named target)."""
    import sys

    targets = sys.argv[1:] or ["all"]
    BASE.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)

    ov_cfg = ["--cfg", "overlay"]
    dg_cfg = ["--cfg", "overlay", "--cfg", "diag"]

    def want(t: str) -> bool:
        return "all" in targets or t in targets

    if want("stock"):
        s = prepare_src("stock", diag=None)
        lib = compile_rlib("stock", s, [])
        compile_bin("stock", lib, HERE / "driver.rs", [])
    if want("probe-rlib"):
        s = prepare_src("probe", diag=False)
        compile_rlib("probe", s, ov_cfg)
    if want("probe-bin"):
        compile_bin("probe", BASE / "libmibz2_probe.rlib", HERE / "driver.rs", ov_cfg)
    if want("test-edge"):
        compile_bin("test_edge", BASE / "libmibz2_probe.rlib", HERE / "test_edge.rs", ov_cfg)
    if want("diag-rlib"):
        s = prepare_src("diag", diag=True)
        compile_rlib("diag", s, dg_cfg)
    if want("diag-bin"):
        compile_bin("diag", BASE / "libmibz2_diag.rlib", HERE / "driver.rs", dg_cfg)

    for b in ("stock", "probe", "diag", "test_edge"):
        p = BIN / b
        if p.exists():
            print(f"BUILT {b:10s} {p.stat().st_size:>10d} B  sha256={sha256(p)[:16]}")


if __name__ == "__main__":
    main()
