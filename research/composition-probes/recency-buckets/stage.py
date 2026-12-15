import io
import subprocess as sp
import sys
import tarfile
from pathlib import Path

PIN = "d17f767699525122f1343a66b86e751d69531900"


def one(text, before, after):
    assert text.count(before) == 1, (before, text.count(before))
    return text.replace(before, after)


def build(folder, name, host):
    d = Path(folder) / name
    d.mkdir(parents=True, exist_ok=True)
    raw = sp.check_output(["git", "-C", "../../..", "archive", PIN + ":src"])
    with tarfile.open(fileobj=io.BytesIO(raw)) as t:
        t.extractall(d / "src", filter="data")
    src = d / "src"
    if not name.startswith("stock"):
        with (src / "mtf.rs").open("a") as f:
            f.write(
                "\nmod queues {\nuse super::*;\n"
                + Path("queue.rs").read_text()
                + "\n"
                + Path("core.rs").read_text()
                + "\n}\npub(crate) use queues::bucket;\n"
            )
    stage = not name.startswith(("stock", "paid"))
    if not stage and not name.startswith("stock"):
        path = src / "mtf.rs"
        line = "            return unsafe { mtf_avx2_compact(b, bytes, pos256, ll, counts) };"
        path.write_text(
            one(
                path.read_text(),
                line,
                """            if bytes.len()>=8192 && bytes[..256].iter().filter(|&&s|s>=33).count()>=128 {
                return bucket(b,ll,counts,k);
            }
"""
                + line,
            )
        )
    with (src / "lib.rs").open("a") as f:
        f.write("\n" + Path("driver.rs" if stage else "whole.rs").read_text())
    flags = {
        "nat": ["-Ctarget-cpu=native"],
        "has": [
            "-Ctarget-cpu=haswell",
            "-Cllvm-args=-x86-branches-within-32B-boundaries",
        ],
        "jcc": [
            "-Ctarget-cpu=native",
            "-Cllvm-args=-x86-branches-within-32B-boundaries",
        ],
    }[host]
    sp.run(
        [
            "rustc",
            "--edition",
            "2021",
            "-Copt-level=3",
            "-Ccodegen-units=1",
            *flags,
            "--cfg",
            'feature="out-scratch-flat"',
            "--cfg",
            'feature="pooled-division"',
            "--crate-name",
            "mibz2",
            "src/lib.rs",
            "-o",
            "probe",
        ],
        cwd=d,
        check=True,
    )


if __name__ == "__main__":
    build(*sys.argv[1:])
