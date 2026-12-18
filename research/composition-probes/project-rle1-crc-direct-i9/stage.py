"""Stage ONLY committed files under target/, including the isolated ab children."""
from __future__ import annotations

import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROBE = HERE.relative_to(ROOT)
# The source inputs come from released v0.5.32, the tree `baseline-0531.patch` was written
# against, not from HEAD: the patch reverses that tree to 0.5.31, so a later change to src/
# (the 0.5.33 Qbase port) must not move the probe's baseline. The probe's own files stay at HEAD.
V0532 = "5d90372e61ac18445aeae3bed08ead16aebf898e"
V0531_SRC_SHA256 = "7a2b91f991caaf19610b70bb273dd9744534b927af9f37263430afc43c2c11a3"
PROJECT_SRC_SHA256 = "40965062f967c836727a9edf015dff7d2113cf36e52fdcc212f818dc6b4c5510"

INPUTS = (
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
    "src",
    "examples",
    "tests",
    "benches",
    "research/composition-probes/cycle-tape-emitter-i9/src",
)

SWITCH_PROJECT = "    mibz2::configure_project_arm(arm);\n"

CHECK_SINGLE = """    let out = mibz2::decode_parallel(&data, 10).unwrap();
    assert_eq!(out.len(), PQ_X4_OUT);
    assert_eq!(
        sha(&out),
        "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
    );
    let mut h = Hash::new();
    h.update(&out);
    assert_eq!(h.finish(), "0bb184f44d120804");
    eprintln!("project-qual {label} x4 exact, {{}} bytes", out.len());"""

CHECK_PROJECT = """    for arm in ["carried", "lifetime", "project"] {
        mibz2::configure_project_arm(arm);
        let out = mibz2::decode_parallel(&data, 10).unwrap();
        assert_eq!(out.len(), PQ_X4_OUT);
        assert_eq!(
            sha(&out),
            "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
        );
        let mut h = Hash::new();
        h.update(&out);
        assert_eq!(h.finish(), "0bb184f44d120804");
        eprintln!("project-qual {arm} x4 exact, {} bytes", out.len());
    }"""


def tree_manifest(root: Path) -> str:
    h = hashlib.sha256()
    for p in sorted(root.rglob("*")):
        if p.is_file():
            rel = p.relative_to(root).as_posix()
            h.update(rel.encode() + b"\0" + hashlib.sha256(p.read_bytes()).digest() + b"\n")
    return h.hexdigest()


def _apply_patch(dest: Path, patch_path: Path) -> None:
    subprocess.run(
        ["git", "apply", str(patch_path)],
        cwd=dest,
        check=True,
        env={
            "PATH": os.environ["PATH"],
            "GIT_CEILING_DIRECTORIES": str(dest.parent),
        },
    )


def stage(dest: Path, kind: str) -> None:
    if kind not in ("stock", "prod3491", "project"):
        raise ValueError(f"unknown stage kind: {kind!r}")
    dest = dest.resolve()
    if ROOT / "target" not in dest.parents:
        raise ValueError("stage inside target/")
    dest.mkdir(parents=True)
    if subprocess.run(["git", "cat-file", "-e", f"{V0532}^{{commit}}"], cwd=ROOT).returncode:
        subprocess.run(["git", "fetch", "--no-tags", "--depth=1", "origin", V0532], cwd=ROOT, check=True)
    archive = subprocess.check_output(["git", "archive", V0532, *INPUTS], cwd=ROOT)
    subprocess.run(["tar", "-x", "-C", str(dest)], check=True, input=archive)
    archive = subprocess.check_output(["git", "archive", "HEAD", str(PROBE)], cwd=ROOT)
    subprocess.run(["tar", "-x", "-C", str(dest)], check=True, input=archive)
    probe = dest / PROBE

    if kind in ("stock", "project"):
        _apply_patch(dest, probe / "baseline-0531.patch")
        got_base = tree_manifest(dest / "src")
        if got_base != V0531_SRC_SHA256:
            raise ValueError(f"v0.5.31 baseline src digest mismatch: {got_base} != {V0531_SRC_SHA256}")

    if kind == "project":
        _apply_patch(dest, probe / "candidate-0531.patch")
        got_cand = tree_manifest(dest / "src")
        if got_cand != PROJECT_SRC_SHA256:
            raise ValueError(f"project candidate src digest mismatch: {got_cand} != {PROJECT_SRC_SHA256}")
        shutil.copyfile(probe / "tests.rs", dest / "src/open/project_qual_tests.rs")

    if kind == "stock":
        switch = '    assert_eq!(arm, "stock");\n'
        check_loop = CHECK_SINGLE.format(label="stock")
        parse_arms = '            "stock" => Decoder::ProjectQual("stock"),\n'
    elif kind == "prod3491":
        switch = '    assert_eq!(arm, "prod3491");\n'
        check_loop = CHECK_SINGLE.format(label="prod3491")
        parse_arms = '            "prod3491" => Decoder::ProjectQual("prod3491"),\n'
    else:
        switch = SWITCH_PROJECT
        check_loop = CHECK_PROJECT
        parse_arms = (
            '            "carried" => Decoder::ProjectQual("carried"),\n'
            '            "lifetime" => Decoder::ProjectQual("lifetime"),\n'
            '            "project" => Decoder::ProjectQual("project"),\n'
        )

    driver = (
        (probe / "driver.rs")
        .read_text()
        .replace("// SWITCH", switch)
        .replace("// CHECK_LOOP", check_loop)
    )
    ab = dest / "examples/ab.rs"
    enum_needle = "enum Decoder {\n    Mibz2,"
    ab_text = ab.read_text()
    # the eager occupancy arms (0.5.33 recalibration recipe) widen the parse fallthrough
    parse_needle = next(
        (n for n in ("            _ => match (occ_arm(name), oce_arm(name)) {",
                     "            _ => match occ_arm(name) {") if ab_text.count(n) == 1),
        "            _ => match occ_arm(name) {",
    )
    decode_needle = "        Decoder::Mibz2 if threads == 1 => drain(mibz2::BzReader::new(open()?), h, last),"
    cmd_needle = '        Some("child") => {\n'
    source = ab.read_text()
    if (
        source.count(enum_needle) != 1
        or source.count(parse_needle) != 1
        or source.count(decode_needle) != 1
        or source.count(cmd_needle) != 1
        or "fn project_qual_run" in source
    ):
        raise ValueError("unexpected ab child structure")
    source = source.replace(enum_needle, "enum Decoder {\n    ProjectQual(&'static str),\n    Mibz2,", 1)
    source = source.replace(parse_needle, parse_arms + parse_needle, 1)
    source = source.replace(
        decode_needle,
        "        Decoder::ProjectQual(name) => project_qual_run(name, threads, path, h, last),\n"
        + decode_needle,
        1,
    )
    source = source.replace(
        cmd_needle,
        '        Some("check-project-x4") => check_project_x4(),\n' + cmd_needle,
        1,
    )
    ab.write_text(source + "\n" + driver)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(f"usage: {sys.argv[0]} <dest> <stock|prod3491|project>")
    stage(Path(sys.argv[1]), sys.argv[2])
