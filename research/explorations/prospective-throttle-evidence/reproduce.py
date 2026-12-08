#!/usr/bin/env python3
"""Exercise the exact shipped collector and a minimal strict-time candidate."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
SOURCE_PIN = "6b4bcdfa17b7c9f056cdccd9c773a9f2bf77f56c"


def main():
    """Compile the pinned collector and compare deterministic filesystem cases."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rustc", default="rustc")
    args = parser.parse_args()
    source = subprocess.check_output(
        ["git", "show", f"{SOURCE_PIN}:examples/ab.rs"], cwd=ROOT, text=True
    )
    start = source.index("fn throttled() -> Option<(u64, u64)> {")
    end = source.index("\n}\n", start) + 2
    original = source[start:end]
    strict = original.replace("t.unwrap_or(0)", "t?")
    assert strict != original, "source changed: review the candidate before running"
    shim = r"""
extern crate std as real_std;
mod std { pub mod fs {
    pub fn read_to_string(path: &str) -> real_std::io::Result<String> {
        let root = real_std::env::args().nth(1).unwrap();
        real_std::fs::read_to_string(real_std::path::Path::new(&root).join(path.trim_start_matches('/')))
    }
}}
"""
    main_rs = '\nfn main() { println!("{:?}", throttled()); }\n'
    cases = [
        (
            "v2_complete",
            "0::/work\n",
            "sys/fs/cgroup/work/cpu.stat",
            "nr_throttled 2\nthrottled_usec 1500\n",
            "Some((2, 1500))",
        ),
        (
            "v2_zero",
            "0::/work\n",
            "sys/fs/cgroup/work/cpu.stat",
            "nr_throttled 0\nthrottled_usec 0\n",
            "Some((0, 0))",
        ),
        ("v2_absent_time", "0::/work\n", "sys/fs/cgroup/work/cpu.stat", "nr_throttled 2\n", "None"),
        (
            "v2_invalid_time",
            "0::/work\n",
            "sys/fs/cgroup/work/cpu.stat",
            "nr_throttled 0\nthrottled_usec invalid\n",
            "None",
        ),
        (
            "v2_overflow_time",
            "0::/work\n",
            "sys/fs/cgroup/work/cpu.stat",
            "nr_throttled 0\nthrottled_usec 18446744073709551616\n",
            "None",
        ),
        ("v2_absent_count", "0::/work\n", "sys/fs/cgroup/work/cpu.stat", "usage_usec 15\n", "None"),
        ("v2_missing_file", "0::/work\n", "sys/fs/cgroup/work/cpu.stat", None, "None"),
        (
            "v1_complete",
            "3:cpu,cpuacct:/work\n",
            "sys/fs/cgroup/cpu,cpuacct/work/cpu.stat",
            "nr_throttled 2\nthrottled_time 1500000\n",
            "Some((2, 1500))",
        ),
        (
            "v1_absent_time",
            "3:cpu,cpuacct:/work\n",
            "sys/fs/cgroup/cpu,cpuacct/work/cpu.stat",
            "nr_throttled 0\n",
            "None",
        ),
        (
            "v2_nonstandard_mount",
            "0::/work\n",
            "custom/cgroup/work/cpu.stat",
            "nr_throttled 0\nthrottled_usec 0\n",
            "None",
        ),
    ]
    results = []
    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td)
        bins = {}
        for variant, body in (("shipped", original), ("strict_time", strict)):
            rs = tmp / f"{variant}.rs"
            rs.write_text(shim + body + main_rs)
            binary = tmp / variant
            subprocess.run([args.rustc, "--edition=2021", str(rs), "-o", str(binary)], check=True)
            bins[variant] = binary
        for name, membership, path, stat, expected in cases:
            root = tmp / name
            cg = root / "proc/self/cgroup"
            cg.parent.mkdir(parents=True)
            cg.write_text(membership)
            if stat is not None:
                p = root / path
                p.parent.mkdir(parents=True)
                p.write_text(stat)
            row = {
                "case": name,
                "membership": membership,
                "stat_path": path,
                "cpu_stat": stat,
                "expected": expected,
            }
            for variant, binary in bins.items():
                row[variant] = subprocess.check_output([str(binary), str(root)], text=True).strip()
            assert row["strict_time"] == expected, row
            results.append(row)
    print(
        json.dumps(
            {
                "source_function_sha256": hashlib.sha256(original.encode()).hexdigest(),
                "toolchain": subprocess.check_output([args.rustc, "--version"], text=True).strip(),
                "cases": results,
            },
            indent=2,
        )
    )


if __name__ == "__main__":
    main()
