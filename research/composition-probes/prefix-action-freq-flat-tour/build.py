"""Build isolated stock, bench, diag, and test_edge binaries in target/prefix-action-tour/
with zero modifications to repository `src/`."""

import hashlib
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FLAT_REF = ROOT / "research" / "composition-probes" / "flat-spelling-tour-factorial"
BASE = ROOT / "target" / "prefix-action-tour" / "build"
BIN = ROOT / "target" / "prefix-action-tour" / "bin"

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
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.140}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_overlay(src: Path, diag: bool) -> None:
    # 1. Copy safe overlay modules
    shutil.copy(HERE / "pa_tours.rs", src / "open" / "pa_tours.rs")
    ep_dir = src / "open" / "endpoint"
    ep_dir.mkdir(exist_ok=True)
    shutil.copy(HERE / "pa_flat.rs", ep_dir / "pa_flat.rs")
    shutil.copy(FLAT_REF / "flat_arena.rs", ep_dir / "flat_arena.rs")

    # 2. Append pa_induce.rs to endpoint.rs
    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8") + "\n" + (HERE / "pa_induce.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    # 3. Wire runtime arm dispatch into open.rs (zero edits to lanes.rs or emit!)
    open_rs = src / "open.rs"
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n    pa_dict: endpoint::pa_flat::PaDict,\n    pa_tour: pa_tours::UnifiedTour,\n    pa_arm: u8,\n    pa_codes: usize,\n    pa_failed: bool,",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        let arm = pa_tours::active_arm();
        let active_arm = if INDUCE && QUEUE && m >= 256 && arm != pa_tours::ARM_C {
            arm
        } else {
            pa_tours::ARM_C
        };
        self.pa_arm = active_arm;
        self.pa_codes = 0;
        self.pa_failed = false;
        pa_tours::record_entry(active_arm != pa_tours::ARM_C);
        let need = if INDUCE {
            if active_arm != pa_tours::ARM_C {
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
        if active_arm == pa_tours::ARM_C {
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
            if active_arm == pa_tours::ARM_FT {
                match self.induced_flat_baseline(ns, n, &thin, &mut stats) {
                    Some((c, _stop)) => {
                        self.pa_codes = self.lens.len();
                        c
                    }
                    None => {
                        self.pa_failed = true;
                        pa_tours::record_overflow();
                        return (stats, mark, 1);
                    }
                }
            } else if active_arm != pa_tours::ARM_C {
                let freq_ranked = active_arm == pa_tours::ARM_PA_FB;
                match self.induced_pa(ns, n, &thin, &mut stats, freq_ranked) {
                    Some((c, total_codes)) => {
                        self.pa_codes = total_codes;
                        c
                    }
                    None => {
                        self.pa_failed = true;
                        pa_tours::record_overflow();
                        return (stats, mark, 1);
                    }
                }
            } else {
                self.induced(ns, n, &thin, &mut stats)
            }
        }"""
    swap(open_rs, induce_old, induce_new)

    swap(
        open_rs,
        """        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;""",
        """        #[cfg(diag)]
        let induce_ns = t_induce.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t_wire = std::time::Instant::now();
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = if active_arm >= pa_tours::ARM_PA_MS1 {
            let stop = (u32::MAX >> bits).min(u16::MAX as u32) as usize;
            if self.pa_codes > stop || m as usize > (1usize << bits) {
                self.pa_failed = true;
                pa_tours::record_overflow();
                return (stats, mark, 1);
            }
            false
        } else {
            self.lens.len() - 1 > (u32::MAX >> bits) as usize
        };""",
    )
    swap(
        open_rs,
        "        let xor = !lanes::fits(wide, self.lens.len(), m, bits);",
        "        let xor = active_arm == pa_tours::ARM_C && !lanes::fits(wide, self.lens.len(), m, bits);",
    )
    swap(
        open_rs,
        "        (stats, mark, bits)\n    }",
        """        #[cfg(diag)]
        pa_tours::record_diag(0, induce_ns, 0, t_wire.elapsed().as_nanos() as u64, 0, 0, 0);
        if active_arm >= pa_tours::ARM_PA_MS1 {
            let (tape, long, slots) = self.pa_dict.retained_bytes();
            pa_tours::record_caps(tape, long, slots, self.edges.capacity() * 4);
        } else {
            pa_tours::record_caps(
                self.spelling.capacity(),
                0,
                self.inline16.capacity() * INLINE + self.lens.capacity(),
                self.edges.capacity() * 4,
            );
        }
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
        let c_ns = t_c.elapsed().as_nanos() as u64;
        if self.pa_failed {
            out.clear();
            return None;
        }
        #[cfg(diag)]
        let t_w = std::time::Instant::now();
        self.walk(n, stats.retained, mark, bits, out);
        #[cfg(diag)]
        pa_tours::record_diag(c_ns, 0, 0, 0, t_w.elapsed().as_nanos() as u64, 0, 0);
        Some(stats)""",
    )
    walk_old = """    /// The walk from the marked row using the constructed dictionary: the block's bytes into `out`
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
    }"""
    walk_new = """    /// The walk from the marked row using the constructed dictionary: the block's bytes into `out`
    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        match self.pa_arm {
            pa_tours::ARM_FT => {
                if self.pa_tour.baseline.try_walk_flat(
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
                pa_tours::emit_flat_fallback(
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
            pa_tours::ARM_PA_MS1 => {
                if !self.pa_tour.ms1.try_walk(
                    &mut self.edges[..m],
                    mark,
                    bits,
                    self.pa_codes,
                    &self.pa_dict,
                    n,
                    out,
                ) {
                    pa_tours::emit_pa_fallback(&self.edges[..m], &self.pa_dict, n, mark, bits, out);
                }
            }
            pa_tours::ARM_PA_MS2 => {
                if !self.pa_tour.ms2.try_walk(
                    &mut self.edges[..m],
                    mark,
                    bits,
                    self.pa_codes,
                    &self.pa_dict,
                    n,
                    out,
                ) {
                    pa_tours::emit_pa_fallback(&self.edges[..m], &self.pa_dict, n, mark, bits, out);
                }
            }
            pa_tours::ARM_PA_PT => {
                if !self.pa_tour.paged.try_walk(
                    &mut self.edges[..m],
                    mark,
                    bits,
                    self.pa_codes,
                    &self.pa_dict,
                    n,
                    out,
                ) {
                    pa_tours::emit_pa_fallback(&self.edges[..m], &self.pa_dict, n, mark, bits, out);
                }
            }
            pa_tours::ARM_PA_FB => {
                if !self.pa_tour.freq.try_walk(
                    &mut self.edges[..m],
                    mark,
                    bits,
                    self.pa_codes,
                    &self.pa_dict,
                    n,
                    out,
                ) {
                    pa_tours::emit_pa_fallback(&self.edges[..m], &self.pa_dict, n, mark, bits, out);
                }
            }
            _ => {
                let use_lanes = self.predecessor.is_none()
                    && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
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
            }
        }
    }"""
    swap(open_rs, walk_old, walk_new)
    with open_rs.open("a", encoding="utf-8") as f:
        f.write("\npub(crate) mod pa_tours;\n")

    with (src / "lib.rs").open("a", encoding="utf-8") as f:
        f.write(
            "\npub use open::pa_tours::{configure as pa_configure, "
            "stats as pa_stats, diag_stats as pa_diag_stats};\n"
        )

    if diag:
        par = src / "parallel.rs"
        swap(
            par,
            ".spawn(move || work(&shared, &job_rx))",
            """.spawn(move || {
                        let _t0 = crate::open::pa_tours::read_thread_schedstat();
                        work(&shared, &job_rx);
                        crate::open::pa_tours::record_thread_exit(1, _t0);
                    })""",
        )
        swap(
            par,
            ".spawn(move || scanner(&sh, in_rx, job_tx))",
            """.spawn(move || {
                    let _t0 = crate::open::pa_tours::read_thread_schedstat();
                    scanner(&sh, in_rx, job_tx);
                    crate::open::pa_tours::record_thread_exit(0, _t0);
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
                    let _t0 = crate::open::pa_tours::read_thread_schedstat();
                    let mut v = Vec::new();
                    find_blocks(data, a, b, &mut v);
                    crate::open::pa_tours::record_thread_exit(2, _t0);
                    v
                })""",
        )
        swap(
            pool,
            "s.spawn(move || pool_ref.worker(k, worker));",
            """s.spawn(move || {
                let _t0 = crate::open::pa_tours::read_thread_schedstat();
                pool_ref.worker(k, worker);
                crate::open::pa_tours::record_thread_exit(1, _t0);
            });""",
        )


def build_variant(
    name: str, src: Path, extra_cfg: list[str], extra_bin: tuple[str, Path] | None = None
) -> None:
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
    return hashlib.sha256(p.read_bytes()).hexdigest()


def main() -> None:
    if BASE.exists():
        shutil.rmtree(BASE)
    BASE.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)

    stock_src = BASE / "stock_src"
    shutil.copytree(ROOT / "src", stock_src)
    build_variant("stock", stock_src, [])

    bench_src = BASE / "bench_src"
    shutil.copytree(ROOT / "src", bench_src)
    patch_overlay(bench_src, diag=False)
    build_variant("bench", bench_src, ["--cfg", "overlay"], ("test_edge", HERE / "test_edge.rs"))

    diag_src = BASE / "diag_src"
    shutil.copytree(ROOT / "src", diag_src)
    patch_overlay(diag_src, diag=True)
    build_variant("diag", diag_src, ["--cfg", "overlay", "--cfg", "diag"])

    for b in ("stock", "bench", "diag", "test_edge"):
        p = BIN / b
        print(f"BUILT {b:10s} {p.stat().st_size:>10d} B  sha256={sha256(p)[:16]}")


if __name__ == "__main__":
    main()
