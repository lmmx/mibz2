import io
import subprocess as sp
import sys
import tarfile
from pathlib import Path

PIN = "fa58a02f948b4ba323f9a0353b4d52ce56875512"


def build(folder, name, host="has"):
    d = Path(folder) / name
    d.mkdir(parents=True, exist_ok=True)
    raw = sp.check_output(["git", "-C", "../../..", "archive", PIN + ":src"])
    with tarfile.open(fileobj=io.BytesIO(raw)) as t:
        t.extractall(d / "src", filter="data")
    src = d / "src"
    paid = name.startswith(("paid-", "stock"))
    form = name.removeprefix("paid-")
    if not name.startswith("stock"):
        path = src / "bwt.rs"
        text = path.read_text()
        if paid:
            old = "    room_segments::<FLAGGED_LANES, PREFETCH, true>(tt, orig_ptr, s, FLAGGED_SEGMENTS);\n    s.assemble_reversed_with(out, k);"
            assert text.count(old) == 1
            text = text.replace(old, "    ramp_walk(tt, orig_ptr, out, s, k);")
        if form == "bounded":
            tail = (
                Path("stop.rs")
                .read_text()
                .replace("pub(super) fn ramp_walk", "pub(crate) fn ramp_walk")
            )
            text += "\nmod stop {\n" + tail + "\n}\npub(crate) use stop::ramp_walk;\n"
        path.write_text(
            text
            + "\n"
            + (
                ""
                if form == "bounded"
                else Path(
                    "bounds.rs"
                    if form in ("safe", "proof", "mask")
                    else "ribbon.rs"
                    if form in ("r", "r64", "edge", "bank", "load", "burst", "rotate")
                    else "ramp.rs"
                ).read_text()
            )
        )
    with (src / "lib.rs").open("a") as f:
        f.write("\n" + Path("whole.rs" if paid else "driver.rs").read_text())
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
            f'--cfg=form="{form}"',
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
