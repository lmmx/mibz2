"""Stage ONLY committed files under target/ for `bench-interval-rle1-tilecrc-i9`."""
from __future__ import annotations

from pathlib import Path
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROBE = HERE.relative_to(ROOT)
# Pinned v0.5.31 baseline `src/` tree (pre-#3577) so staged builds and
# `validate-bench-interval-rle1-tilecrc-i9` remain exact on post-#3577 `master`.
BASELINE = "a264d6e965dd982982eafc67d75472ea60091b70"
SRC_TREE = "e5899f22d6c01ed581c0dabf81cb70fa24aa944d"
# The registered run's exact pin (its queue row, bench-interval-rle1-tilecrc-i9). Everything staged from the
# checkout besides the baseline `src/` comes from it, not from the working tree: the run at
# the pin stages the same bytes as before, and a later `examples/ab.rs` (a dry run on a later
# master) can neither move the staging's insertion points nor reach for library API the
# baseline lacks.
PIN = "f7ade6543baff2a1d865cdfb5b79994a136ae425"

INPUTS = (
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
    "examples",
    "tests",
    "benches",
    "research/composition-probes/cycle-tape-emitter-i9/src",
)

sys.path.insert(0, str(HERE))
import build_probe as bp  # noqa: E402



def _pin():
    """The registered pin, fetched once if this checkout lacks it (a shallow CI clone)."""
    if subprocess.run(["git", "cat-file", "-e", f"{PIN}^{{commit}}"], cwd=ROOT).returncode:
        subprocess.run(["git", "fetch", "--no-tags", "--depth=1", "origin", PIN], cwd=ROOT, check=True)
    return PIN

def replace_once(text: str, old: str, new: str, label: str) -> str:
    cnt = text.count(old)
    if cnt != 1:
        raise ValueError(f"{label}: expected 1 match, found {cnt}")
    return text.replace(old, new, 1)


def _archive_baseline_src() -> bytes:
    """Return a tar archive of pinned v0.5.31 `src/`, avoiding network when local."""
    head_tree = subprocess.check_output(
        ["git", "rev-parse", "HEAD:src"], cwd=ROOT, text=True
    ).strip()
    if head_tree == SRC_TREE:
        return subprocess.check_output(["git", "archive", "HEAD", "src"], cwd=ROOT)
    try:
        base_tree = subprocess.check_output(
            ["git", "rev-parse", f"{BASELINE}:src"], cwd=ROOT, text=True
        ).strip()
    except subprocess.CalledProcessError:
        subprocess.run(
            ["git", "fetch", "--no-tags", "--depth=1", "origin", BASELINE],
            cwd=ROOT,
            check=True,
        )
        base_tree = subprocess.check_output(
            ["git", "rev-parse", f"{BASELINE}:src"], cwd=ROOT, text=True
        ).strip()
    if base_tree != SRC_TREE:
        raise ValueError(f"unexpected baseline src tree {base_tree} != {SRC_TREE}")
    return subprocess.check_output(["git", "archive", BASELINE, "src"], cwd=ROOT)


def stage(dest: Path, kind: str) -> None:
    if kind not in ("stock", "w", "e", "ew"):
        raise ValueError(f"unknown stage kind: {kind}")
    dest = dest.resolve()
    if ROOT / "target" not in dest.parents:
        raise ValueError("stage inside target/")
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    archive = subprocess.check_output(["git", "archive", _pin(), *INPUTS, str(PROBE)], cwd=ROOT)
    subprocess.run(["tar", "-x", "-C", str(dest)], check=True, input=archive)
    subprocess.run(["tar", "-x", "-C", str(dest)], check=True, input=_archive_baseline_src())
    probe = dest / PROBE
    if kind != "stock":
        bp.apply_overlay(dest, include_unit_tests=False, arm_mode=kind, probe_dir=probe)
    driver = (probe / "ab_driver.rs").read_text(encoding="utf-8")
    ab = dest / "examples" / "ab.rs"
    source = ab.read_text(encoding="utf-8")
    if "fn interval_rle_run" in source:
        raise ValueError("examples/ab.rs already patched")
    source = replace_once(
        source,
        "enum Decoder {\n    Mibz2,",
        "enum Decoder {\n    Mibz2,\n    IntervalRleLent,\n    IntervalRleWhole,",
        "ab.rs Decoder enum",
    )
    parse_arms = {
        "stock": (
            '            "stock_lent" => Decoder::IntervalRleLent,\n'
            '            "stock_whole" => Decoder::IntervalRleWhole,\n'
        ),
        "w": (
            '            "w_lent" => Decoder::IntervalRleLent,\n'
            '            "w_whole" => Decoder::IntervalRleWhole,\n'
        ),
        "e": (
            '            "e_lent" => Decoder::IntervalRleLent,\n'
            '            "e_whole" => Decoder::IntervalRleWhole,\n'
        ),
        "ew": (
            '            "ew_lent" => Decoder::IntervalRleLent,\n'
            '            "ew_whole" => Decoder::IntervalRleWhole,\n'
        ),
    }[kind]
    source = replace_once(
        source,
        '            "mibz2" => Decoder::Mibz2,',
        parse_arms + '            "mibz2" => Decoder::Mibz2,',
        "ab.rs FromStr",
    )
    source = replace_once(
        source,
        "        Decoder::Mibz2 if threads == 1 => drain(mibz2::BzReader::new(open()?), h, last),",
        "        Decoder::IntervalRleLent => interval_rle_run(false, threads, path, h, last),\n"
        "        Decoder::IntervalRleWhole => interval_rle_run(true, threads, path, h, last),\n"
        "        Decoder::Mibz2 if threads == 1 => drain(mibz2::BzReader::new(open()?), h, last),",
        "ab.rs decode dispatch",
    )
    ab.write_text(source + "\n" + driver, encoding="utf-8")


if __name__ == "__main__":
    stage(Path(sys.argv[1]), sys.argv[2])
