"""Stage isolated `stock` and `spell` (`#3492 B3_movups`) trees with `#3528` placement semantics.

Both binaries are staged from the exact pinned 0.5.30 baseline `src/` tree (avoiding double module
definitions once `#3528` lands on `master`), overlaid with the verified `#3486`/`#3528` contiguous
placement modules (`linear.rs`, `budget.rs`, `zero.rs`, `tests.rs`), and wired into `examples/ab.rs`
with two whole-output arms:
  - `mibz2-whole`: unmodified shipped `mibz2::decode_parallel(d, threads)`
  - `direct`: `#3528` corrected production placement dispatch
    (`parallel::pool_workers_here(threads, Kernels::detect()).is_some()` eligibility test, passing
    requested `threads` into `attempt_budget` so the measured worker counts 10/10/8/8/3 apply —
    never the old pool's 9 — with exact whole-attempt refusal fallback to `mibz2::decode_parallel`).

In the `spell` variant, Stage E (`#3492 B3_movups`, 100%-safe `#![forbid(unsafe_code)]`
`SelfDesc16` spelling) is applied on top of the exact same staged tree.
"""
import argparse
import hashlib
import shutil
import subprocess as sp
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROBE = HERE.relative_to(ROOT)
PLACEMENT_PROBE = Path("research/composition-probes/prefix-budget-placement")
WS_B3MOVUPS_REL = Path("research/composition-probes/width-stratified-swar-osf-spell/ws_b3movups.rs")

# Pinned 0.5.30 master baseline (src/ tree cc0a5166d95e35bfe32f4796361e71a1a8c2c2f5).
BASELINE = "000b09a1a5fc816284ee3a19eee502b195338b5e"
SRC_TREE = "cc0a5166d95e35bfe32f4796361e71a1a8c2c2f5"
# The registered run's exact pin (bench/workstation-queue.txt, ready/bench-cross-stage-spell-direct-i9).
# Everything but the baseline `src/` is staged from it, not from the working tree: the run at the pin
# stages the same bytes as before, and a later `examples/ab.rs` (a dry run on a later master) can
# neither move the transfer's insertion points nor reach for library API the baseline lacks.
PIN = "00c6424c7273da38a392b0f978c2fa28a205ba0c"

FILES = (
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
    "examples",
    "tests",
    "benches",
    "research/composition-probes/cycle-tape-emitter-i9/src",
)

PLACEMENT_DIGESTS = {
    "linear.rs": "628ec062586de83d2efe658157dcd08768bc4ae801cc69582ead11283558e31a",
    "budget.rs": "046969096ea41dfcfcc6214ab4c6ab481c06cd38ab4856e0b883652f41e7def8",
    "zero.rs": "e6a813d141bcc26883f92786bac1105544daf173f57496c8ecd186e175553de5",
    "tests.rs": "8616d3e36b2a3c1ea012382a72b6adda327d86548eea031245eaa45842946267",
}
WS_B3MOVUPS_DIGEST = "8d4b9feb2b62e34ce643db0aef153a123dfca806b9360b4f9b3b43e16ab28fdc"

DIRECT_ROUTE = """        Decoder::Direct => whole(path, h, last, |d| {
            let (out, width) = mibz2::placed::contiguous::budget::guarded(d, threads)
                .map_err(|e| e.to_string())?;
            // Verify observed worker count after the API clock stops (matching #3528).
            let expected = match (
                threads,
                std::path::Path::new(path).file_name().and_then(|f| f.to_str()),
            ) {
                (4, _) => 0,
                (10 | 20, Some("wikidata.bz2" | "wikidata-x4.concat")) => 10,
                (10 | 20, Some("text.bz2" | "text-x8.bz2")) => 8,
                (10 | 20, Some("random.bz2")) => 3,
                _ => return Err("unregistered placement cell".to_owned()),
            };
            if width != expected {
                return Err(format!("placement width {width}, expected {expected}"));
            }
            Ok(out)
        }),
"""


def _git(*args):
    return sp.check_output(["git", *args], cwd=ROOT)


def _sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _before(path: Path, needle: str, insert: str) -> None:
    data = path.read_text()
    if data.count(needle) != 1:
        raise ValueError(f"expected one insertion point {needle!r} in {path}")
    path.write_text(data.replace(needle, insert + needle))


def _append(path: Path, data: str) -> None:
    with path.open("a") as file:
        file.write("\n" + data + "\n")


def _archive_baseline_src() -> bytes:
    """Return a tar archive of baseline `src/`, avoiding network when HEAD already matches."""
    head_tree = _git("rev-parse", "HEAD:src").decode().strip()
    if head_tree == SRC_TREE:
        return _git("archive", "HEAD", "src")
    try:
        base_tree = _git("rev-parse", f"{BASELINE}:src").decode().strip()
    except sp.CalledProcessError:
        sp.run(
            ["git", "fetch", "--no-tags", "--depth=1", "origin", BASELINE],
            cwd=ROOT,
            check=True,
        )
        base_tree = _git("rev-parse", f"{BASELINE}:src").decode().strip()
    if base_tree != SRC_TREE:
        raise ValueError(f"unexpected baseline src tree {base_tree} != {SRC_TREE}")
    return _git("archive", BASELINE, "src")


def _pin() -> str:
    """The registered pin, fetched once if this checkout lacks it (a shallow CI clone)."""
    if sp.run(["git", "cat-file", "-e", f"{PIN}^{{commit}}"], cwd=ROOT).returncode:
        sp.run(["git", "fetch", "--no-tags", "--depth=1", "origin", PIN], cwd=ROOT, check=True)
    return PIN


def stage(dest: Path, variant: str) -> None:
    if variant not in ("stock", "spell"):
        raise ValueError(f"unknown variant {variant!r}")
    dest = dest.resolve()
    if (ROOT / "target").resolve() not in dest.parents:
        raise ValueError("choose a fresh directory in target/")
    dest.mkdir(parents=True)

    placement_files = [PLACEMENT_PROBE / name for name in PLACEMENT_DIGESTS]
    archive = _git(
        "archive",
        _pin(),
        *FILES,
        *placement_files,
        PROBE / "x4.rs",
        WS_B3MOVUPS_REL,
    )
    sp.run(["tar", "-x", "-C", dest], check=True, input=archive)
    sp.run(["tar", "-x", "-C", dest], check=True, input=_archive_baseline_src())

    src = dest / "src"
    place_dir = dest / PLACEMENT_PROBE
    for name, expected in PLACEMENT_DIGESTS.items():
        got = _sha256(place_dir / name)
        if got != expected:
            raise ValueError(f"digest mismatch for {name}: {got} != {expected}")
    ws_src = dest / WS_B3MOVUPS_REL
    if _sha256(ws_src) != WS_B3MOVUPS_DIGEST:
        raise ValueError("digest mismatch for ws_b3movups.rs")

    # Apply #3486/#3528 contiguous placement overlay (production semantics via budget::guarded).
    module = src / "placed/contiguous"
    (module / "budget").mkdir(parents=True)
    shutil.copyfile(place_dir / "linear.rs", module.with_suffix(".rs"))
    shutil.copyfile(place_dir / "budget.rs", module / "budget.rs")
    shutil.copyfile(place_dir / "tests.rs", module / "budget/pooled_budget_tests.rs")
    shutil.copyfile(place_dir / "zero.rs", src / "demand_zero.rs")
    _append(src / "lib.rs", '#[cfg(feature = "pooled-division")]\nmod demand_zero;')
    _append(src / "placed.rs", "#[doc(hidden)]\npub mod contiguous;")
    _append(module.with_suffix(".rs"), "pub mod budget;")
    _append(module / "budget.rs", "#[cfg(all(test, not(miri)))]\nmod pooled_budget_tests;")
    for helper in ("bzip2", "text"):
        _before(src / "placed.rs", f"fn {helper}(", "pub(super) ")

    # Apply Stage E (#3492 B3_movups, 100%-safe SelfDesc16 spelling) only for `spell`.
    if variant == "spell":
        sys.path.insert(0, str(HERE))
        import stage as stage_mod

        old_ws = stage_mod.WS_B3MOVUPS
        stage_mod.WS_B3MOVUPS = ws_src
        try:
            stage_mod.patch_c_and_e(src, with_c=False, with_e=True)
        finally:
            stage_mod.WS_B3MOVUPS = old_ws

    # Wire x4.concat support and the `direct` arm into examples/ab.rs.
    ab = dest / "examples/ab.rs"
    s = ab.read_text()
    old = (
        "    let data = std::fs::read(path).map_err(|e| e.to_string())?;\n"
        "    marks().read = Some(Instant::now());\n"
        "    let out = call(&data)?;\n"
        "    marks().api = Some(Instant::now());"
    )
    if s.count(old) != 1:
        raise ValueError("expected one read/api timing block in examples/ab.rs")
    s = s.replace(
        old,
        """    let data = compressed_input(path)?;
    marks().read = Some(Instant::now());
    let out = call(&data)?;
    marks().api = Some(Instant::now());
    if is_repeat(path) && out.len() != X4_OUT {
        return Err("wrong x4 output length".to_string());
    }""",
    )
    ab.write_text(s)
    _append(ab, (dest / PROBE / "x4.rs").read_text())
    _before(ab, '        Some("child") => {\n', '        Some("check-x4") => check_x4(),\n')
    _before(ab, "    WholeFirsttouch,\n", "    Direct,\n")
    _before(
        ab,
        '            "mibz2-whole" => Decoder::Whole,',
        '            "direct" => Decoder::Direct,\n',
    )
    _before(ab, "        Decoder::Whole => whole(path, h, last, |d| {", DIRECT_ROUTE)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("variant", choices=["stock", "spell"])
    ap.add_argument("dest", type=Path)
    args = ap.parse_args()
    stage(args.dest, args.variant)


if __name__ == "__main__":
    main()
