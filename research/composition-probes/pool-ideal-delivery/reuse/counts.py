"""Observe initialized length extensions in copies of the two paid reader builds."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

import stage
from stage import build

import study
from analyse import require

COUNTERS = """
#[doc(hidden)]
pub mod fills {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static HITS: AtomicUsize = AtomicUsize::new(0);
    static BYTES: AtomicUsize = AtomicUsize::new(0);
    static LARGE: AtomicUsize = AtomicUsize::new(0);

    pub(crate) fn count(n: usize) {
        HITS.fetch_add(1, Ordering::Relaxed);
        BYTES.fetch_add(n, Ordering::Relaxed);
        LARGE.fetch_add(usize::from(n >= 800 * 1024), Ordering::Relaxed);
    }

    pub fn report() {
        eprintln!("{} {} {}",
            HITS.swap(0, Ordering::Relaxed),
            BYTES.swap(0, Ordering::Relaxed),
            LARGE.swap(0, Ordering::Relaxed)
        );
    }
}
"""


def change(file: Path, marker: str, new: str):
    """Modify exactly one source location in the private counter build."""
    source = file.read_text()
    require(source.count(marker) == 1, f"ambiguous counter location in {file}")
    file.write_text(source.replace(marker, new))


def instrument(kind: str) -> Path:
    """Keep the matched builds unchanged and put counters only into private copies."""
    root = stage.TARGET / kind
    work = stage.TARGET / ("counts-" + kind)
    work.mkdir(exist_ok=False)
    for name in ("decoder", "src"):
        shutil.copytree(root / name, work / name)
    for name in ("Cargo.lock", "Cargo.toml"):
        shutil.copyfile(root / name, work / name)
    with (work / "decoder/src/lib.rs").open("a") as lib:
        lib.write(COUNTERS)
    resize = "        out.resize(n as usize + INLINE, 0);"
    change(
        work / "decoder/src/open.rs",
        resize,
        "        crate::fills::count((n as usize + INLINE).saturating_sub(out.len()));\n" + resize,
    )
    for marker in (
        "assert!(warm.bytes > 0);",
        "assert_eq!(span, warm);",
        "assert_eq!(checked, span);",
    ):
        change(work / "src/main.rs", marker, marker + "\n    mibz2::fills::report();")
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in {"CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"}
    }
    subprocess.run(
        ["cargo", "build", "--release", "--locked", "--offline"], cwd=work, env=env, check=True
    )
    return work / "target/release/pool-study"


def observe(path: Path):
    """Record three complete passes per API and keep instrumented timings out."""
    build.validate_inputs()
    record = json.loads((stage.TARGET / "build.json").read_text())
    require(record == stage.identity(), "input build drift")
    bins = {kind: instrument(kind) for kind in stage.BINS}
    size, compressed, length, expected = study.INPUTS["vm"]
    result = {"control_build": record, "corpus": compressed, "output": expected, "rows": []}
    with TemporaryDirectory(dir=stage.TARGET) as temp:
        source = study.corpus("vm", path, Path(temp))
        for kind, exe in bins.items():
            for api in ("real-default", "paid-lend"):
                proc = subprocess.run(
                    [str(exe), str(source), "3", api, expected],
                    text=True,
                    capture_output=True,
                    check=True,
                    timeout=180,
                )
                counters = [list(map(int, line.split())) for line in proc.stderr.splitlines()]
                outcome = json.loads(proc.stdout)
                require(outcome["termination"] == "success" and outcome["observed"] == api, "API")
                require(outcome["out"] == length and outcome["hash"] == expected, "output")
                require(outcome["workers"] == 2 and outcome["window"] == 8, "plan")
                require(outcome["loans"] == (431 if api == "paid-lend" else 0), "loans")
                require(len(counters) == 3 and all(len(v) == 3 for v in counters), "passes")
                require(all(v[0] == 233 and v[1] >= 0 and v[2] <= 233 for v in counters), "route")
                result["rows"].append(
                    {"kind": kind, "api": api, "binary": build.sha(exe), "passes": counters}
                )
        require(source.stat().st_size == size and build.sha(source) == compressed, "corpus")
        require(build.sha(source.with_name(expected + ".raw")) == expected, "reference")
    return result


if __name__ == "__main__":
    import sys

    print(json.dumps(observe(Path(sys.argv[1])), indent=2))
