"""Build a pristine control and a separate research export. Run from this directory."""
import os
from pathlib import Path
import shutil
import subprocess as sp
import sys

TAG = "139e39d32f452fc86df4fcc0b93f2b9b2301da32"


def replace(path, anchor, replacement):
    data = path.read_text()
    assert data.count(anchor) == 1, anchor
    path.write_text(data.replace(anchor, replacement))


def build(which):
    assert which in ("stock", "experiment")
    assert sp.check_output(["git", "rev-parse", "v0.5.42^{}"], text=True).strip() == TAG
    dest = Path("work", which)
    dest.mkdir(parents=True)
    files = "Cargo.toml Cargo.lock rust-toolchain.toml README.md examples benches tests src"
    archive = sp.check_output(["git", "archive", TAG, *files.split()], cwd="../../..")
    sp.run(["tar", "xf", "-", "-C", dest], input=archive, check=True)
    shutil.copy("probe.rs", dest / "examples")
    cmd = ["cargo", "+1.99.1", "build", "--release", "--locked", "--example", "probe"]
    if which == "experiment":
        src = dest / "src"
        shutil.copy("dose_model.rs", src)
        with (src / "lib.rs").open("a") as f:
            f.write("\npub mod dose_model;\n")
        p = src / "parallel.rs"
        # Dose before Issued so measured service includes it.
        a = "let mut st = shared.lock();\n                let place = st.issued;"
        replace(p, a, "crate::dose_model::scan();\n                " + a)
        replace(p, "mark!(DecodeStart, place);",
                "mark!(DecodeStart, place); crate::dose_model::worker(place);")
        # Record publication inside its lock to prevent a Taken-before-Ready artefact.
        replace(p, "mark!(Ready, place, ready_bytes, 0);", "")
        a = "let ready_bytes = st.ready.bytes;"
        replace(p, a, a + "\n        mark!(Ready, place, ready_bytes, 0);")
        t = src / "trace.rs"
        replace(t, "let clocks = matches!(kind, Kind::DecodeStart | Kind::DecodeEnd);",
                "let clocks = true;")
        replace(t, "    InputWait,", "    FeedStart, FeedSend, FeedDone, InputWait,")
        r = src / "read.rs"
        for anchor, kind in [("let mut buf = d.spare();", "FeedStart"),
                             ("if d.write(buf).is_err() {", "FeedSend"),
                             ("                d.close();", "FeedDone")]:
            replace(r, anchor, f"crate::trace::mark(crate::trace::Kind::{kind}, 0);\n" + anchor)
        cmd += ["--features", "trace"]
    sp.run(cmd, cwd=dest, check=True, env=dict(os.environ, CARGO_BUILD_JOBS="2"))


if __name__ == "__main__":
    build(sys.argv[1])
