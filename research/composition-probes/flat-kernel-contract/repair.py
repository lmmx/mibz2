"""Kernel-contract audit and repair of the Flat-based Antigravity overlays.

`python3 repair.py ARM DST [--repaired]` builds a scratch crate at DST: the repository's crate,
the arm's own overlay applied by its probe's frozen `build.py`, the arm made the default (a
mode constant or cfgs, printed), the stock tests' four call sites named for the overlay's
const-generic walks where the overlay makes them generic, and, with `--repaired`, the exact
in-kernel stock rebuild after a Flat overflow. Then, in DST:

    RUSTFLAGS="<printed cfgs>" cargo test --release --lib --features pooled-division open::

The contract every kernel caller relies on: `try_run_with` (and `run`, `construct`) return
`None` only when the block is past `cap`. QT_FlatComp's repair is #3204's `contract.py`.
"""

import importlib.util
import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROBES = HERE.parent


def swap(path: Path, old: str, new: str, expected: int = 1) -> None:
    """Replace exactly `expected` occurrences of `old` with `new` in `path`."""
    text = path.read_text(encoding="utf-8")
    n = text.count(old)
    if n != expected:
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.100}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def load(probe: str, module: str = "build.py"):
    """Import a probe's frozen build script."""
    spec = importlib.util.spec_from_file_location(probe.replace("-", "_"), PROBES / probe / module)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


RETRY = """        let (stats, mark, bits) = if self.flat_failed {
            // Flat overflowed after the cap passed: rebuild with the stock induction and walk
            // it with the stock walks, so `None` still means only "past `cap`"
            self.force_stock = true;
            match self.construct_and_record::<INDUCE, QUEUE>(
                records, injective, n as u32, p, limit, cap, out,
            ) {
                Some(r) => r,
                None => {
                    self.force_stock = false;
                    return None;
                }
            }
        } else {
            (stats, mark, bits)
        };"""


def repair_if_pt(src: Path) -> None:
    """#3199 IF_PT: stock induction and no tour after an inline3 Flat overflow."""
    o = src / "open.rs"
    swap(o, "    flat_failed: bool,", "    flat_failed: bool,\n    force_stock: bool,")
    swap(
        o,
        "let use_baseline_flat = INDUCE && cur_mode == paged_tour::MODE_FT;",
        "let use_baseline_flat = INDUCE && cur_mode == paged_tour::MODE_FT && !self.force_stock;",
    )
    swap(
        o,
        "let use_inline3_flat = INDUCE && matches!(cur_mode, paged_tour::MODE_IF_PT | paged_tour::MODE_IFT_L1);",
        "let use_inline3_flat =\n            INDUCE && matches!(cur_mode, paged_tour::MODE_IF_PT | paged_tour::MODE_IFT_L1) && !self.force_stock;",
    )
    swap(
        o,
        "        let eligible = self.predecessor.is_none() && self.extra.is_empty();\n        if paged_tour::uses_baseline_tour() {",
        "        let eligible = self.predecessor.is_none() && self.extra.is_empty() && !self.force_stock;\n        if paged_tour::uses_baseline_tour() {",
    )
    for pool in ("None", "pool"):
        tail = f"""
        #[cfg(diag)]
        paged_tour::record_diag_stages(construct_ns, 0, 0, 0, 0);
        self.walk_with_pool({pool}, n, stats.retained, mark, bits, out);"""
        swap(
            o,
            "        if self.flat_failed {\n            out.clear();\n            return None;\n        }"
            + tail
            + "\n        Some(stats)",
            RETRY + tail + "\n        self.force_stock = false;\n        Some(stats)",
        )


def repair_slf_pool(src: Path) -> None:
    """#3201 SLF_Pool: retry inside `construct_capped` the stock way.

    The walk follows the dictionary actually built (`walk_stock`), not the global arm mode.
    """
    o = src / "open.rs"
    swap(
        o,
        "    flat_failed: bool,",
        "    flat_failed: bool,\n    force_stock: bool,\n    walk_stock: bool,",
    )
    swap(
        o,
        "        let mode = tour_engines::arm_mode();\n        let is_flat",
        "        let mode = if INDUCE && !self.force_stock {\n            tour_engines::arm_mode()\n        } else {\n            tour_engines::MODE_C\n        };\n        self.walk_stock = mode == tour_engines::MODE_C;\n        let is_flat",
    )
    swap(
        o,
        "        if self.flat_failed {\n            return None;\n        }\n        Some(res)",
        """        if self.flat_failed {
            // Flat overflowed after the cap passed: build the block again the stock way (and
            // walk it the stock way, `walk_stock`), so `None` still means only "past `cap`"
            self.flat_failed = false;
            self.force_stock = true;
            let again = self.construct_capped::<INDUCE, QUEUE>(records, injective, n, p, limit, cap, out);
            self.force_stock = false;
            return again;
        }
        Some(res)""",
    )
    swap(
        o,
        "        let mode = tour_engines::arm_mode();\n        let eligible",
        "        let mode = if self.walk_stock {\n            tour_engines::MODE_C\n        } else {\n            tour_engines::arm_mode()\n        };\n        let eligible",
    )


def repair_compact_flat(src: Path) -> None:
    """#3202 CF arms: stock induction after a compact Flat overflow.

    The tour and lanes read the stock dictionary format; the raw-spelling reference arm keeps
    its refusal.
    """
    o = src / "open.rs"
    swap(o, "    flat_failed: bool,", "    flat_failed: bool,\n    force_stock: bool,")
    swap(
        o,
        "            if cfg!(any(flat_raw, flat_compact, flat_compact_short)) {\n                self.arena_words_flat(ns, m as usize)",
        "            if cfg!(any(flat_raw, flat_compact, flat_compact_short)) && !self.force_stock {\n                self.arena_words_flat(ns, m as usize)",
    )
    swap(
        o,
        "        let mut cursors = if INDUCE {\n            #[cfg(any(flat_raw, flat_compact, flat_compact_short))]",
        "        let mut cursors = if INDUCE && self.force_stock {\n            self.induced(ns, n, &thin, &mut stats)\n        } else if INDUCE {\n            #[cfg(any(flat_raw, flat_compact, flat_compact_short))]",
    )
    swap(
        o,
        """        if self.flat_failed {
            out.clear();
            return None;
        }
        #[cfg(diag)]
        let t_w = std::time::Instant::now();""",
        """        // Compact Flat overflowed after the cap passed: rebuild with the stock induction (its
        // dictionary is the stock format the tour and lanes read), so `None` means only
        // "past `cap`". The raw-spelling reference arm (`flat_raw`) keeps its refusal.
        let (stats, mark, bits) = if self.flat_failed && !cfg!(flat_raw) {
            self.force_stock = true;
            let again = self.construct_and_record::<INDUCE, QUEUE>(
                records, injective, n as u32, p, limit, cap, out,
            );
            self.force_stock = false;
            match again {
                Some(r) => r,
                None => return None,
            }
        } else if self.flat_failed {
            out.clear();
            return None;
        } else {
            (stats, mark, bits)
        };
        #[cfg(diag)]
        let t_w = std::time::Instant::now();""",
    )


SITES = [
    ("lanes.rs", "\n            walk(\n", "\n            walk::<false>(\n"),
    ("lanes.rs", "\n                walk(\n", "\n                walk::<false>(\n"),
    ("checks.rs", "\n            emit(\n", "\n            emit::<false>(\n"),
    ("checks.rs", "\n        emit_bidirectional(\n", "\n        emit_bidirectional::<false>(\n"),
]


def name_sites(src: Path, count: int) -> None:
    """Name the overlay's const-generic walks at the first `count` stock test call sites."""
    for f, a, b in SITES[:count]:
        swap(src / "open" / f, a, b)


def default(path: Path, old: str, new: str) -> None:
    """Make the arm the overlay's default mode."""
    swap(path, old, new)


# arm: (probe, build module, overlay call, default mode edit, cfgs, test sites, repair)
ARMS = {
    "IF_PT": (
        "fused-l1-tour-rle1-crc-inline3-flat",
        "build.py",
        lambda b, s: b.patch_overlay(s, False),
        (
            "open/paged_tour.rs",
            "static MODE: AtomicU8 = AtomicU8::new(MODE_C);",
            "static MODE: AtomicU8 = AtomicU8::new(MODE_IF_PT);",
        ),
        ["overlay"],
        4,
        repair_if_pt,
    ),
    "OT2_U16_OSF": (
        "out-tail-packed-tour-inline-flat",
        "build.py",
        lambda b, s: b.patch_overlay(s, False),
        (
            "open/out_tail_tour.rs",
            "static INDUCE_MODE: AtomicU8 = AtomicU8::new(INDUCE_STOCK);\nstatic WALK_MODE: AtomicU8 = AtomicU8::new(WALK_STOCK);",
            "static INDUCE_MODE: AtomicU8 = AtomicU8::new(INDUCE_OUT_SCRATCH_FLAT);\nstatic WALK_MODE: AtomicU8 = AtomicU8::new(WALK_OUT_U16_V2);",
        ),
        ["overlay"],
        4,
        None,
    ),
    "SLF_Pool": (
        "action-collective-regen-tour",
        "build.py",
        lambda b, s: b.patch_overlay(s, False),
        (
            "open/tour_engines.rs",
            "static ARM_MODE: AtomicU8 = AtomicU8::new(MODE_C);",
            "static ARM_MODE: AtomicU8 = AtomicU8::new(MODE_SLF_POOL);",
        ),
        ["overlay"],
        3,
        repair_slf_pool,
    ),
    "CF_PT16S": (
        "bounded-epoch-tour-compact-flat",
        "build.py",
        lambda b, s: b.patch_overlay(s, False),
        None,
        ["overlay", "flat_compact", "tour_paged16_shared"],
        4,
        repair_compact_flat,
    ),
    "cf": (
        "affix-flat-direct-chunk-nostitch",
        "build.py",
        lambda b, s: b.patch_affix_and_ds(s, b.ARMS["cf"]),
        None,
        [],
        0,
        None,
    ),
    "Flat-G32-Tour": (
        "side1-covering-guarded-pool",
        "build_track2.py",
        lambda b, s: b.patch_overlay(s),
        (
            "open/side1_control.rs",
            "static INDUCE_MODE: AtomicU8 = AtomicU8::new(0);",
            "static INDUCE_MODE: AtomicU8 = AtomicU8::new(5);",
        ),
        [],
        4,
        None,
    ),
}


def tree(arm: str, dst: Path, repaired: bool) -> str:
    """Build the scratch crate; return the RUSTFLAGS that select the arm."""
    probe, module, overlay, mode, cfgs, sites, repair = ARMS[arm]
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    for f in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
        shutil.copy(ROOT / f, dst / f)
    for d in ("src", "benches", "examples", "tests"):
        shutil.copytree(ROOT / d, dst / d)
    overlay(load(probe, module), dst / "src")
    if mode is not None:
        default(dst / "src" / mode[0], mode[1], mode[2])
    name_sites(dst / "src", sites)
    if repaired:
        if repair is None:
            raise ValueError(f"{arm} needs no repair: its kernel already rebuilds in place")
        repair(dst / "src")
    return " ".join(f"--cfg {c}" for c in cfgs)


if __name__ == "__main__":
    flags = tree(sys.argv[1], Path(sys.argv[2]).resolve(), "--repaired" in sys.argv[3:])
    print(f'RUSTFLAGS="{flags}"')
