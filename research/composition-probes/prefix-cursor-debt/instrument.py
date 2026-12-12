"""Copy-only observer on the reader at a fixed source pin."""

import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "target/prefix-cursor-debt"
PIN = "6bb68a833"
SRC = BASE / "src"


def build():
    """Count launches at the native reader's three root sites only."""
    for ref in [PIN, "fa25974a0aa8", "6c65738016f4"]:
        subprocess.run(
            [
                "git",
                "diff",
                "--exit-code",
                ref,
                "--",
                "src/huff.rs",
                "src/block.rs",
                "src/parallel.rs",
                "src/stream.rs",
            ],
            check=True,
        )
    subprocess.run(["git", "diff", "--exit-code", PIN, "--", "src"], check=True)
    shutil.copytree(ROOT / "src", SRC, dirs_exist_ok=True)
    shutil.copyfile(HERE / "meter.rs", SRC / "meter.rs")
    with (SRC / "lib.rs").open("a") as f:
        f.write("\nmod meter;\n")

    def insert(name, after, line, n=1, start=""):
        path = SRC / (name + ".rs")
        code = path.read_text()
        i = code.index(start)
        assert code[i:].count(after) == n, after
        path.write_text(code[:i] + code[i:].replace(after, after + "\n" + line))

    insert("stream", "let base = at / 8;", "crate::meter::begin(base);")
    insert(
        "huff",
        "let e = self.lut[r.peek_live(LUT_BITS) as usize];",
        "crate::meter::root(e >> CNT_SH);",
        2,
        "pub(crate) fn decode_run(",
    )
    insert(
        "huff",
        "let e = self.lut[r.peek(data, LUT_BITS) as usize];",
        "crate::meter::root((e >> CNT_SH).min(1));",
        1,
        "pub(crate) fn decode_run(",
    )
    insert(
        "block",
        "let build_pairs = n_sel >= PAIR_GATE_SEL;",
        "let mut books = [[0u8; MAX_ALPHA]; MAX_GROUPS];",
    )
    insert(
        "block",
        "if (used_groups >> g) & 1 != 0 {",
        "books[g][..alpha].copy_from_slice(&lens[..alpha]);",
    )
    insert(
        "block",
        "\n    let eob = (alpha - 1) as u16;",
        "let begin = r.bit_pos();",
        start="pub fn read_item_with_scratch(",
    )
    insert(
        "block",
        "if let Err(err) = res {\n        fail!(err);\n    }",
        """if !br.overran() {
        crate::meter::emit(begin, br.bit_pos(), alpha, &books[..n_groups],
            &scratch.runs[..n_runs], &syms);
    }""",
        start="pub fn read_item_with_scratch(",
    )
    driver = HERE.parent / "sentinel-tour-paid/driver.rs"
    code = driver.read_text()
    assert code.count("BzReader::parallel(input, 10)") == 1
    (BASE / "driver.rs").write_text(
        code.replace(
            "BzReader::parallel(input, 10)", "BzReader::parallel_workers(input, 8, 32, k, true)"
        )
    )
    common = ["rustc", "--edition=2021", "-O", "-Ccodegen-units=1"]
    lib = BASE / "libmibz2.rlib"
    subprocess.run(
        [*common, "--crate-type=rlib", "--crate-name=mibz2", SRC / "lib.rs", "-o", lib], check=True
    )
    subprocess.run(
        [*common, "--extern", f"mibz2={lib}", BASE / "driver.rs", "-o", BASE / "driver"], check=True
    )


if __name__ == "__main__":
    build()
