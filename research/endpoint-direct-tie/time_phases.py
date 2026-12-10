#!/usr/bin/env python3
"""Snapshot-only boundary clocks on the actual root Open constructor; no kernel rewrite."""

import argparse
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASE = "265fda0fa1b6011afbb741360404b22ff3601e32"
CANDIDATE = "e347d8d4238e04210591acbfff691d804696d365"
PINS = {"base": BASE, "candidate": CANDIDATE}
MODULE = """use std::cell::Cell;
thread_local! { static NS: Cell<[u128; 7]> = const { Cell::new([0; 7]) }; }
pub fn induced(v: [u128; 4]) { NS.with(|s| { let mut x=s.get(); for i in 0..4 {x[i]+=v[i];} x[5]+=1; s.set(x); }); }
pub fn wire(v: u128) { NS.with(|s| { let mut x=s.get(); x[4]+=v; x[6]+=1; s.set(x); }); }
pub fn take() -> [u128; 7] { NS.with(|s| s.replace([0;7])) }
"""


def once(s, before, after):
    """Replace exactly one expected snapshot boundary, rejecting source drift."""
    assert s.count(before) == 1, (before, s.count(before))
    return s.replace(before, after)


def instrument(endpoint, opened):
    """Add phase boundary clocks to the actual production constructor snapshot."""
    # Restrict to the production induced_with body; the research redesign is untouched.
    start = endpoint.index("    fn induced_with<L: Links>(")
    end = endpoint.index('\n#[cfg(feature = "a6b-endpoint-redesign")]\nmod redesign')
    part = endpoint[start:end]
    part = once(
        part,
        "        let Kernel {",
        "        let tie_t0 = std::time::Instant::now();\n        let Kernel {",
    )
    part = once(
        part,
        "        while !if spirals {",
        "        let tie_t1 = std::time::Instant::now();\n        while !if spirals {",
    )
    part = once(
        part,
        "        stats.steps = steps;",
        "        let tie_t2 = std::time::Instant::now();\n        stats.steps = steps;",
    )
    part = once(
        part,
        "        e.assign_bottom(stats.retained as u32);",
        "        e.assign_bottom(stats.retained as u32);\n        let tie_t3 = std::time::Instant::now();",
    )
    part = once(
        part,
        "        assert_eq!(id, 0);\n        cursors",
        """        assert_eq!(id, 0);
        let tie_t4 = std::time::Instant::now();
        crate::tie_phase::induced([
            tie_t1.duration_since(tie_t0).as_nanos(),
            tie_t2.duration_since(tie_t1).as_nanos(),
            tie_t3.duration_since(tie_t2).as_nanos(),
            tie_t4.duration_since(tie_t3).as_nanos(),
        ]);
        cursors""",
    )
    endpoint = endpoint[:start] + part + endpoint[end:]
    opened = once(
        opened,
        "        stats.bands = self.bands.len();",
        "        let tie_wire_start = std::time::Instant::now();\n        stats.bands = self.bands.len();",
    )
    opened = once(
        opened,
        "        (stats, mark, bits)\n    }",
        "        crate::tie_phase::wire(tie_wire_start.elapsed().as_nanos());\n        (stats, mark, bits)\n    }",
    )
    return endpoint, opened


def build(arm):
    """Build an instrumented exact-source snapshot in a new target directory."""
    dest = ROOT / "target/endpoint-direct-tie" / (arm + "-time")
    dest.mkdir()
    archive = subprocess.check_output(
        [
            "git",
            "archive",
            PINS[arm],
            "Cargo.toml",
            "Cargo.lock",
            "src",
            "examples",
            "tests",
            "benches",
            "README.md",
        ],
        cwd=ROOT,
    )
    tarfile.open(fileobj=io.BytesIO(archive)).extractall(dest, filter="data")
    e, o = instrument(
        (dest / "src/open/endpoint.rs").read_text(), (dest / "src/open.rs").read_text()
    )
    (dest / "src/open/endpoint.rs").write_text(e)
    (dest / "src/open.rs").write_text(o)
    with (dest / "src/lib.rs").open("a") as f:
        f.write("\npub mod tie_phase;\n")
    (dest / "src/tie_phase.rs").write_text(MODULE)
    driver = (ROOT / "examples/endpoint_direct_tie.rs").read_text()
    driver = once(
        driver,
        '    eprintln!(\n        "blocks {}',
        '    eprintln!("TIE_PHASE {:?}", mibz2::tie_phase::take());\n    eprintln!(\n        "blocks {}',
    )
    (dest / "examples/endpoint_direct_tie.rs").write_text(driver)
    env = {
        **os.environ,
        "RUSTUP_TOOLCHAIN": "1.99.1",
        "RUSTUP_AUTO_INSTALL": "0",
        "CARGO_BUILD_JOBS": "4",
    }
    env.pop("CARGO_PROFILE_RELEASE_DEBUG", None)
    with (HERE / "results" / f"{arm}-time-build.log").open("w") as f:
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "--release",
                "--manifest-path",
                str(dest / "Cargo.toml"),
                "--example",
                "endpoint_direct_tie",
            ],
            cwd=ROOT,
            env=env,
            stdout=f,
            stderr=subprocess.STDOUT,
            check=True,
        )
    return dest / "target/release/examples/endpoint_direct_tie"


def run():
    """Run the frozen warmup and twelve interleaved paired real-corpus rounds."""
    import re
    import time

    rows = []
    windows = sorted(str(p) for p in (ROOT / "windows/wikidata-20261019").glob("*.bin"))
    for round in range(13):  # one discarded matched warmup, then twelve fixed paired rounds
        for arm in ("base", "candidate") if round % 2 == 0 else ("candidate", "base"):
            exe = (
                ROOT
                / "target/endpoint-direct-tie"
                / f"{arm}-time/target/release/examples/endpoint_direct_tie"
            )
            p = subprocess.run(
                [str(exe), "1", *windows],
                cwd=ROOT,
                capture_output=True,
                text=True,
                check=True,
                timeout=30,
            )
            ns = json.loads(re.search(r"TIE_PHASE (\[.*\])", p.stderr)[1])
            block = re.search(r"blocks (\d+) bytes (\d+) fold (\w+) ms ([\d.]+)", p.stderr)
            assert (block[1], block[2], block[3]) == ("431", "209700196", "ea01be46014b9a05")
            assert ns[5] == 233 and ns[6] == 233, ns
            row = {
                "round": round - 1,
                "warmup": round == 0,
                "arm": arm,
                "setup_ns": ns[0],
                "elimination_ns": ns[1],
                "bottom_ns": ns[2],
                "dictionary_bands_ns": ns[3],
                "wiring_ns": ns[4],
                "induced_ns": sum(ns[:4]),
                "constructor_and_wire_ns": sum(ns[:5]),
                "constructors": ns[5],
                "wires": ns[6],
                "decode_ms": float(block[4]),
                "stderr": p.stderr,
            }
            rows.append(row)
            with (HERE / "results" / "phase-times.jsonl").open("a") as f:
                f.write(json.dumps(row) + "\n")
    return rows


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("action", choices=["build-base", "build-candidate", "run"])
    args = ap.parse_args()
    if args.action.startswith("build-"):
        print(build(args.action.removeprefix("build-")))
    else:
        path = HERE / "results" / "phase-times.jsonl"
        assert not path.exists(), "never append another experiment to existing timings"
        run()
