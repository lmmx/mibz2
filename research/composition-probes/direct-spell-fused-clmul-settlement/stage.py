"""Stage ONLY committed files under target/, including the isolated ab child."""
from pathlib import Path
import os
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROBE = HERE.relative_to(ROOT)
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
SWITCH = '    mibz2::configure_direct_spell_arm(arm);\n'
CHECK_STOCK = """    let out = mibz2::decode_parallel(&data, 10).unwrap();
    assert_eq!(out.len(), DS_X4_OUT);
    assert_eq!(
        sha(&out),
        "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
    );
    let mut h = Hash::new();
    h.update(&out);
    assert_eq!(h.finish(), "0bb184f44d120804");
    eprintln!("direct-spell stock x4 exact, {} bytes", out.len());"""
CHECK_PROBE = """    for arm in ["direct", "unfused", "fused"] {
        mibz2::configure_direct_spell_arm(arm);
        let out = mibz2::decode_parallel(&data, 10).unwrap();
        assert_eq!(out.len(), DS_X4_OUT);
        assert_eq!(
            sha(&out),
            "02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf"
        );
        let mut h = Hash::new();
        h.update(&out);
        assert_eq!(h.finish(), "0bb184f44d120804");
        eprintln!("direct-spell {arm} x4 exact, {} bytes", out.len());
    }"""


def stage(dest, stock):
    dest = dest.resolve()
    if ROOT / "target" not in dest.parents:
        raise ValueError("stage inside target/")
    dest.mkdir(parents=True)
    archive = subprocess.check_output(["git", "archive", "HEAD", *INPUTS, PROBE], cwd=ROOT)
    subprocess.run(["tar", "-x", "-C", dest], check=True, input=archive)
    probe = dest / PROBE
    if not stock:
        subprocess.run(
            ["git", "apply", str(probe / "candidate.patch")],
            cwd=dest,
            check=True,
            env={
                "PATH": os.environ["PATH"],
                "GIT_CEILING_DIRECTORIES": str(dest.parent),
            },
        )
        shutil.copyfile(probe / "tests.rs", dest / "src/open/direct_spell_tests.rs")
    driver = (
        (probe / "driver.rs")
        .read_text()
        .replace(
            "// SWITCH",
            'assert_eq!(arm, "stock");' if stock else SWITCH,
        )
        .replace(
            "// CHECK_LOOP",
            CHECK_STOCK if stock else CHECK_PROBE,
        )
    )
    ab = dest / "examples/ab.rs"
    enum_needle = "enum Decoder {\n    Mibz2,"
    parse_needle = "            _ => match occ_arm(name) {"
    decode_needle = "        Decoder::Mibz2 if threads == 1 => drain(mibz2::BzReader::new(open()?), h, last),"
    cmd_needle = '        Some("child") => {\n'
    parse_arms = (
        '            "stock" => Decoder::DirectSpell("stock"),\n'
        if stock
        else (
            '            "direct" => Decoder::DirectSpell("direct"),\n'
            '            "unfused" => Decoder::DirectSpell("unfused"),\n'
            '            "fused" => Decoder::DirectSpell("fused"),\n'
        )
    )
    source = ab.read_text()
    if (
        source.count(enum_needle) != 1
        or source.count(parse_needle) != 1
        or source.count(decode_needle) != 1
        or source.count(cmd_needle) != 1
        or "fn direct_spell_run" in source
    ):
        raise ValueError("unexpected ab child")
    source = source.replace(enum_needle, "enum Decoder {\n    DirectSpell(&'static str),\n    Mibz2,", 1)
    source = source.replace(parse_needle, parse_arms + parse_needle, 1)
    source = source.replace(
        decode_needle,
        "        Decoder::DirectSpell(name) => direct_spell_run(name, threads, path, h, last),\n"
        + decode_needle,
        1,
    )
    source = source.replace(
        cmd_needle,
        '        Some("check-direct-spell-x4") => check_direct_spell_x4(),\n' + cmd_needle,
        1,
    )
    ab.write_text(source + "\n" + driver)


if __name__ == "__main__":
    stage(Path(sys.argv[1]), sys.argv[2] == "stock")
