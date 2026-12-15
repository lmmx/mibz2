"""QuantumTag arms: exact in-Kernel stock fallback after a Flat arena overflow (contract repair).

The frozen arms (build.py) return `None` from `Kernel::try_run_with` when Flat's arena
overflows, although the block passed its cap; the kernel's contract is `None` only past `cap`
(`run` and `construct` `.expect("no cap")`). This rebuilds such a block with the stock
induction and walks it with the stock walks, inside the kernel. Not applied to the measured
arms: Wikidata x4 never overflows (0/932), so their timings are unchanged.
"""

from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]


def swap(path, old, new, expected=1):
    """Replace exactly `expected` occurrences of `old` with `new` in `path`."""
    text = path.read_text(encoding="utf-8")
    n = text.count(old)
    if n != expected:
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.120}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_stock_fallback(src: Path) -> None:
    """Rebuild an overflowed Flat block with the stock induction and walks, in the kernel."""
    open_rs = src / "open.rs"
    swap(open_rs, "    flat_failed: bool,", "    flat_failed: bool,\n    force_stock: bool,")
    swap(
        open_rs,
        "            if cfg!(any(arm_ft_ref, arm_pt_flat, arm_qt_flatcomp, arm_qt_selfdesc15)) {\n                self.arena_words_flat(ns, m as usize)",
        "            if cfg!(any(arm_ft_ref, arm_pt_flat, arm_qt_flatcomp, arm_qt_selfdesc15)) && !self.force_stock {\n                self.arena_words_flat(ns, m as usize)",
    )
    swap(
        open_rs,
        "        if !cfg!(any(arm_ft_ref, arm_pt_flat)) {\n            self.spelling.clear();",
        "        if !cfg!(any(arm_ft_ref, arm_pt_flat)) || self.force_stock {\n            self.spelling.clear();",
    )
    swap(
        open_rs,
        "        let mut cursors = if INDUCE {\n            #[cfg(any(arm_ft_ref, arm_pt_flat))]",
        "        let mut cursors = if INDUCE && self.force_stock {\n            self.induced(ns, n, &thin, &mut stats)\n        } else if INDUCE {\n            #[cfg(any(arm_ft_ref, arm_pt_flat))]",
    )
    swap(
        open_rs,
        "    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {\n        const FLAT_LONG: bool = cfg!(any(arm_ft_ref, arm_pt_flat));",
        """    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        if self.force_stock {
            // the stock dictionary (no flat spelling): the stock walks, never the tour
            if self.predecessor.is_none()
                && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits)
            {
                lanes::walk::<false>(
                    &mut self.edges[..m], &self.spelling, &self.inline16, &self.lens, n, mark,
                    bits, &mut self.lanes, out,
                );
            } else {
                walk_slices::<false>(
                    self.predecessor, &self.edges[..m], &self.extra, &self.spelling,
                    &self.inline16, &self.lens, n, mark, bits, out,
                );
            }
            return;
        }
        const FLAT_LONG: bool = cfg!(any(arm_ft_ref, arm_pt_flat));""",
    )
    swap(
        open_rs,
        """        if self.flat_failed {
            out.clear();
            return None;
        }""",
        """        let (stats, mark, bits) = if self.flat_failed {
            // Flat's arena overflowed after the cap passed: rebuild with the stock induction,
            // exactly as the shipped kernel would have, so `None` still means only "past cap"
            tour_engine::record_stock_fallback();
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
        };""",
    )
    swap(
        open_rs,
        "        self.walk(n, stats.retained, mark, bits, out);\n        #[cfg(diag)]\n        tour_engine::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);\n        Some(stats)",
        "        self.walk(n, stats.retained, mark, bits, out);\n        self.force_stock = false;\n        #[cfg(diag)]\n        tour_engine::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);\n        Some(stats)",
    )
    te = src / "open" / "tour_engine.rs"
    text = te.read_text(encoding="utf-8")
    if "fn record_stock_fallback" not in text:
        te.write_text(
            text
            + "\n/// Count one exact in-kernel stock rebuild after a flat arena overflow\n"
            + "pub fn record_stock_fallback() {\n"
            + "    STOCK_FALLBACKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);\n}\n\n"
            + "/// Exact in-kernel stock rebuilds since process start\n"
            + "pub static STOCK_FALLBACKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);\n",
            encoding="utf-8",
        )


def patch_contract_tests(src: Path) -> None:
    """Test-tree only: adapt the stock tests to the overlay.

    Names the overlay's const walks in the stock tests, and gates the four white-box
    assertions on the stock dictionary's shape (short-word dedup count, spiral contraction
    statistics, the mux poison controls) for the QuantumTag arms. Every byte-exactness
    assertion stays.
    """
    o = src / "open"
    swap(o / "lanes.rs", "\n            walk(\n", "\n            walk::<false>(\n")
    swap(o / "lanes.rs", "\n                walk(\n", "\n                walk::<false>(\n")
    swap(o / "checks.rs", "\n            emit(\n", "\n            emit::<false>(\n")
    swap(
        o / "checks.rs",
        "\n        emit_bidirectional(\n",
        "\n        emit_bidirectional::<false>(\n",
    )
    qt = "cfg!(any(arm_qt_flatcomp, arm_qt_selfdesc15))"
    swap(
        o / "spirals.rs",
        '    assert!(o1 == want && o2 == want, "n {}, row {p}", l.len());\n',
        f'    assert!(o1 == want && o2 == want, "n {{}}, row {{p}}", l.len());\n    if {qt} {{\n        return (0, 0);\n    }}\n',
    )
    swap(
        o / "spirals.rs",
        "                rules < 200 && plain_rules > 100_000,",
        f"                {qt} || rules < 200 && plain_rules > 100_000,",
    )
    swap(o / "spirals.rs", "    assert!(fewer > 20,", f"    assert!({qt} || fewer > 20,")
    swap(
        o / "checks.rs",
        "        if l.len() > 100 {\n            assert!(kernel.lens.len() - 256 < stats.words);",
        f"        if l.len() > 100 && !{qt} {{\n            assert!(kernel.lens.len() - 256 < stats.words);",
    )
    swap(
        o / "mux.rs",
        "fn regions_live_before_their_last_read() {\n",
        f"fn regions_live_before_their_last_read() {{\n    if {qt} {{\n        return;\n    }}\n",
    )


def tree(dst: Path, tests: bool) -> None:
    """A scratch crate at `dst`: the repository's crate with the overlay and the fallback."""
    import importlib.util
    import shutil

    spec = importlib.util.spec_from_file_location("qt_build", HERE / "build.py")
    b = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(b)
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    for f in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
        shutil.copy(ROOT / f, dst / f)
    for d in ("src", "benches", "examples", "tests"):
        shutil.copytree(ROOT / d, dst / d)
    b.patch_overlay(dst / "src", diag=False)
    patch_stock_fallback(dst / "src")
    if tests:
        patch_contract_tests(dst / "src")


if __name__ == "__main__":
    import sys

    # python3 contract.py DST [--tests]: build the scratch crate; then, for an arm A,
    # RUSTFLAGS="--cfg overlay --cfg A" cargo test --release --lib --features pooled-division open::
    tree(Path(sys.argv[1]).resolve(), "--tests" in sys.argv[2:])
    print("contract tree ready")
