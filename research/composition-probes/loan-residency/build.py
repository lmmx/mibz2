"""Build a private copy of the registered evaluator with externally selected cuts."""

import bz2
import hashlib
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASE = HERE.parent / "island-loans-i9"
OUT = HERE.parents[2] / "target/loan-residency"


def check(data, expected):
    """Keep the measured driver's inputs fixed."""
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError("input digest")


def main():
    """Reuse the actual reader, both loans, expansion, CRC and fold."""
    OUT.mkdir(parents=True, exist_ok=True)
    data = Path("corpora/wikidata.bz2").read_bytes()
    check(data, "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915")
    raw = bz2.decompress(data)
    check(raw, "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf")
    (OUT / "ref").write_bytes(raw)
    files = {
        "main.rs": "96d00c9a7818ea600f40b7eddc9576f4e76cada384aa46769f5e3888be747ca4",
        "cursor.rs": "22b35a5c3db203507257146dbf4f87744114f7eec2953bc0d43b02e9c93b15be",
        "tape.rs": "bbef99b1a8b649c3978de283df6695bec0676b025bbf2a467cf22dc0af0a9adb",
        "lap.rs": "7fcc0f67df1715348bd8dadb3c8c784228fca2413341e9826c1e01dcf97fca64",
    }
    for f, digest in files.items():
        check((BASE / f).read_bytes(), digest)
        if f != "main.rs":
            shutil.copyfile(BASE / f, OUT / f)
    original = (BASE / "main.rs").read_text()
    code = original[: original.index("fn prepare(")]
    code += original[
        original.index("#[derive(Default)]\nstruct Loan") : original.index("fn main()")
    ]
    code = code.replace("group: bool,", "cuts: &[usize], flags: &[u8],")
    start = code.index("        let mut i = 0;", code.index("let mut groups"))
    stop = code.index("        let (mut total", start)
    code = (
        code[:start]
        + """
        let mut i=0;
        for &j in cuts {
            assert!(i<j && j<=data.len());
            assert!(data[i..j].iter().map(|e|e.t.n).sum::<usize>()<=1350000);
            groups.push(&data[i..j]);
            i=j;
        }
        assert_eq!(i,data.len());
    """
        + code[stop:]
    )
    # The two loan queues and the worker assignment remain exactly as in P.
    code = (
        code.replace(
            "let mut channels = vec![];",
            """
                    let mut channels = vec![];
                    let mut gates = vec![];
    """,
        )
        .replace(
            "let work = groups.iter()",
            """
                    let gate = std::sync::Arc::new(Returns::default());
                    gates.push(gate.clone());
                    let work = groups.iter()""",
        )
        .replace(
            "for &batch in work {",
            """
                        for (ordinal, &batch) in work.enumerate() {
                            if !flags.is_empty() && ordinal>0 {
                                gate.before(ordinal,flags[id+(ordinal-1)*w]);
                            }
    """,
        )
        .replace(
            "give.send(b).unwrap();",
            """
                    give.send(b).unwrap();
                    if !flags.is_empty() {gates[i%w].returned();}
    """,
        )
    )
    if code.count("gate.before(") != 1 or code.count(".returned();") != 1:
        raise ValueError("permission hooks")
    (OUT / "main.rs").write_text(code + (HERE / "driver.rs").read_text())
    subprocess.run(["cargo", "build", "--release", "--locked", "--lib", "--offline"], check=True)
    subprocess.run(
        [
            "rustc",
            "--edition=2021",
            "-O",
            "--extern",
            "mibz2=target/release/libmibz2.rlib",
            OUT / "main.rs",
            "-o",
            OUT / "check",
        ],
        check=True,
    )


if __name__ == "__main__":
    main()
