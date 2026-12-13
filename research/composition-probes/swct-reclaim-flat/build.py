"""Build isolated stock, overlay, census/diag, and edge-test binaries outside repository `src/`."""

import hashlib
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "target" / "swct-reclaim-flat" / "build"
BIN = ROOT / "target" / "swct-reclaim-flat" / "bin"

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
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.140}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_overlay(src: Path, diag: bool) -> None:
    """Apply the SWCT + RC-Flat overlay (and optional diag hooks) to a scratch `src/` copy."""
    # 1. Copy new safe modules
    shutil.copy(HERE / "swct_tour.rs", src / "open" / "swct_tour.rs")
    ep_dir = src / "open" / "endpoint"
    ep_dir.mkdir(exist_ok=True)
    shutil.copy(HERE / "rc_flat_arena.rs", ep_dir / "rc_flat_arena.rs")

    # 2. Append RefFlatElim + RcFlatElim to endpoint.rs
    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8")
        + "\n"
        + (HERE / "rc_flat_induce.rs").read_text(encoding="utf-8"),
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

    # 4. Wire SWCT + RC-Flat arms into open.rs
    open_rs = src / "open.rs"
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n"
        "    tour: swct_tour::Arena,\n"
        "    action_table: endpoint::rc_flat_arena::ActionTable,\n"
        "    flat_used: bool,\n"
        "    flat_failed: bool,",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        let arm = swct_tour::current_arm();
        let use_ref_flat = INDUCE && arm == swct_tour::Arm::FT;
        let use_rc_flat = INDUCE && matches!(
            arm,
            swct_tour::Arm::R
                | swct_tour::Arm::RS32
                | swct_tour::Arm::RS64
                | swct_tour::Arm::RSA32
                | swct_tour::Arm::RSA64
        );
        let use_action_split = matches!(arm, swct_tour::Arm::RSA32 | swct_tour::Arm::RSA64);
        let use_any_flat = use_ref_flat || use_rc_flat;
        self.flat_used = use_any_flat;
        self.flat_failed = false;
        self.action_table.active = false;
        swct_tour::record_open_entry(use_any_flat);
        let need = if INDUCE {
            if use_any_flat {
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
        if !use_any_flat {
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
            if use_ref_flat {
                match self.induced_flat_ref(ns, n, &thin, &mut stats) {
                    Some((c, _stop)) => c,
                    None => {
                        self.flat_failed = true;
                        swct_tour::record_flat_overflow();
                        return (stats, mark, 1);
                    }
                }
            } else if use_rc_flat {
                let cap = swct_tour::rc_cap();
                match self.induced_rc_flat(ns, n, &thin, &mut stats, cap, use_action_split) {
                    Some((c, _stop)) => c,
                    None => {
                        // Clean fallback to stock induced if genuinely live bytes exceed cap
                        self.flat_used = false;
                        self.action_table.active = false;
                        self.spelling.clear();
                        let need_stock = self.arena_words(ns, m as usize);
                        if self.edges.len() < need_stock {
                            self.edges.resize(need_stock, 0);
                        }
                        swct_tour::record_flat_overflow();
                        self.induced(ns, n, &thin, &mut stats)
                    }
                }
            } else {
                self.induced(ns, n, &thin, &mut stats)
            }
        }"""
    swap(open_rs, induce_anchor, induce_replacement)

    swap(
        open_rs,
        """        stats.bands = self.bands.len();""",
        """        #[cfg(diag)]
        let induce_ns = t_induce.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t_wire = std::time::Instant::now();
        stats.bands = self.bands.len();""",
    )
    swap(
        open_rs,
        """        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;""",
        """        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let words_count = if self.action_table.active {
            self.action_table.total_codes()
        } else {
            self.lens.len()
        };
        let wide = words_count - 1 > (u32::MAX >> bits) as usize;""",
    )
    swap(
        open_rs,
        "        let xor = !lanes::fits(wide, self.lens.len(), m, bits);",
        "        let xor = !lanes::fits(wide, words_count, m, bits);",
    )
    swap(
        open_rs,
        "        (stats, mark, bits)\n    }",
        """        #[cfg(diag)]
        let wire_ns = t_wire.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        swct_tour::record_diag_stages(0, induce_ns, wire_ns, 0);
        let inline_cap = if self.action_table.active {
            self.action_table.cap_bytes()
        } else {
            self.inline16.capacity() * INLINE + self.lens.capacity()
        };
        swct_tour::record_capacities(
            self.spelling.capacity(),
            self.edges.capacity() * std::mem::size_of::<u32>(),
            inline_cap,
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
        swct_tour::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);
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
        let arm = swct_tour::current_arm();
        if self.tour.try_walk(
            arm,
            &mut self.edges[..m],
            self.predecessor.is_none() && self.extra.is_empty(),
            mark,
            bits,
            &self.inline16,
            &self.lens,
            &self.action_table,
            &self.spelling,
            n,
            out,
        ) {
            return;
        }
        if self.action_table.active {
            self.action_table
                .materialize_inline(&mut self.inline16, &mut self.lens);
        }
        if self.flat_used {
            self.walk_fallback::<true>(n, m, mark, bits, out);
        } else {
            self.walk_fallback::<false>(n, m, mark, bits, out);
        }
    }

    fn walk_fallback<const FLAT_LONG: bool>(
        &mut self,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        out: &mut Vec<u8>,
    ) {
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            swct_tour::record_lanes_walk();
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
            swct_tour::record_fallback_walk();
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
        """fn emit(
    edges: &[u32],""",
        """fn emit<const FLAT_LONG: bool>(
    edges: &[u32],""",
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
        """fn emit_bidirectional(
    edges: &[u32],""",
        """fn emit_bidirectional<const FLAT_LONG: bool>(
    edges: &[u32],""",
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
        f.write("\npub(crate) mod swct_tour;\n")

    # 5. Export configuration & stats in lib.rs
    with (src / "lib.rs").open("a", encoding="utf-8") as f:
        f.write(
            "\npub use open::swct_tour::{Arm as ProbeArm, configure as probe_configure, "
            "stats as probe_stats, diag_stats as probe_diag_stats, rc_stats as probe_rc_stats};\n"
        )

    # 6. Diagnostic-only per-thread schedstat exit hooks (NEVER in timed binaries)
    if diag:
        par = src / "parallel.rs"
        swap(
            par,
            ".spawn(move || work(&shared, &job_rx))",
            """.spawn(move || {
                        let _t0 = crate::open::swct_tour::read_thread_schedstat();
                        work(&shared, &job_rx);
                        crate::open::swct_tour::record_thread_exit(1, _t0);
                    })""",
        )
        swap(
            par,
            ".spawn(move || scanner(&sh, in_rx, job_tx))",
            """.spawn(move || {
                    let _t0 = crate::open::swct_tour::read_thread_schedstat();
                    scanner(&sh, in_rx, job_tx);
                    crate::open::swct_tour::record_thread_exit(0, _t0);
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
                    let _t0 = crate::open::swct_tour::read_thread_schedstat();
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    crate::open::swct_tour::record_thread_exit(2, _t0);
                    v
                })""",
        )
        swap(
            pool,
            "s.spawn(move || pool_ref.worker(k, worker));",
            """s.spawn(move || {
                let _t0 = crate::open::swct_tour::read_thread_schedstat();
                pool_ref.worker(k, worker);
                crate::open::swct_tour::record_thread_exit(1, _t0);
            });""",
        )


def build_lib(name: str, src: Path, extra_cfg: list[str]) -> Path:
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


def build_bin(name: str, lib: Path, src_rs: Path, extra_cfg: list[str], lto: str = "fat") -> Path:
    """Link a driver/test binary against a compiled scratch rlib."""
    out_bin = BIN / name
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            f"-Clto={lto}",
            *extra_cfg,
            "--extern",
            f"mibz2={lib}",
            src_rs,
            "-o",
            out_bin,
        ]
    )
    return out_bin


def sha256(p: Path) -> str:
    """Return the lowercase hex SHA-256 digest of file `p`."""
    return hashlib.sha256(p.read_bytes()).hexdigest()


def prepare_src(dst: Path, patch: bool, diag: bool) -> Path:
    """Copy fresh repository `src/` to `dst` and optionally apply overlay."""
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(ROOT / "src", dst)
    if patch:
        patch_overlay(dst, diag=diag)
    return dst


def main() -> None:
    """Build requested targets (or all) in `target/swct-reclaim-flat/`."""
    import sys

    targets = sys.argv[1:] or [
        "stock_lib",
        "stock",
        "overlay_lib",
        "overlay",
        "test_edge",
        "diag_lib",
        "diag",
    ]
    BASE.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)

    for t in targets:
        if t == "stock_lib":
            s = prepare_src(BASE / "stock_src", patch=False, diag=False)
            build_lib("stock", s, [])
        elif t == "stock":
            p = build_bin("stock", BASE / "libmibz2_stock.rlib", HERE / "driver.rs", [])
            print(f"BUILT stock      {p.stat().st_size:>10d} B  sha256={sha256(p)[:16]}")
        elif t == "overlay_lib":
            s = prepare_src(BASE / "overlay_src", patch=True, diag=False)
            build_lib("overlay", s, ["--cfg", "overlay"])
        elif t == "overlay":
            p = build_bin(
                "overlay", BASE / "libmibz2_overlay.rlib", HERE / "driver.rs", ["--cfg", "overlay"]
            )
            print(f"BUILT overlay    {p.stat().st_size:>10d} B  sha256={sha256(p)[:16]}")
        elif t == "test_edge":
            p = build_bin(
                "test_edge",
                BASE / "libmibz2_overlay.rlib",
                HERE / "test_edge.rs",
                ["--cfg", "overlay"],
                lto="thin",
            )
            print(f"BUILT test_edge  {p.stat().st_size:>10d} B  sha256={sha256(p)[:16]}")
        elif t == "diag_lib":
            s = prepare_src(BASE / "diag_src", patch=True, diag=True)
            build_lib("diag", s, ["--cfg", "overlay", "--cfg", "diag", "--cfg", "census"])
        elif t == "diag":
            p = build_bin(
                "diag",
                BASE / "libmibz2_diag.rlib",
                HERE / "driver.rs",
                ["--cfg", "overlay", "--cfg", "diag", "--cfg", "census"],
                lto="thin",
            )
            print(f"BUILT diag       {p.stat().st_size:>10d} B  sha256={sha256(p)[:16]}")
        else:
            raise SystemExit(f"unknown target: {t}")


if __name__ == "__main__":
    main()
