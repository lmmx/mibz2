#!/usr/bin/env python3
"""Prepare the immutable pricing harness with timing removed; writes only target/."""
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[3]
PIN = "eeb0fa4ee174026d8ac4f2f6546337d8380f9793"
BENCH = "a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a"
OUT = ROOT / "target/opencells-review"
DATA = ROOT / "target/opencells-review-data"


def blob(path, pin=PIN):
    return subprocess.check_output(["git", "show", f"{pin}:{path}"], cwd=ROOT)


def main():
    (OUT / "src").mkdir(parents=True, exist_ok=True)
    (DATA / "windows").mkdir(parents=True, exist_ok=True)
    src = blob("research/permutation-valuation-probes/2026-12-02-opencells-price/src/main.rs").decode()
    for name in ("open_core", "constructors"):
        rel = f"research/permutation-constructor-probes/top3gram-flat-c32/src/{name}.rs"
        dest = OUT / "src" / f"{name}.rs"
        dest.write_bytes(blob(rel))
        src = src.replace(f"../../../permutation-constructor-probes/top3gram-flat-c32/src/{name}.rs", str(dest))
    start = src.index("    // -----------------------------------------------------------------------\n    // 2. Interleaved")
    end = src.index("\nfn main()", start)
    src = src[:start] + '''    std::fs::write("target/opencells-review-data/heldout116.bz2", &heldout_bz2).unwrap();
    std::fs::write("target/opencells-review-data/decoded.bin", &expected_stream_out).unwrap();
}
''' + src[end:]
    (OUT / "src/main.rs").write_text(src)
    (OUT / "Cargo.toml").write_text(
        '[package]\nname="opencells-review"\nversion="0.1.0"\nedition="2021"\n'
        '[features]\nideal-construction=["mibz2/ideal-construction"]\n'
        '[dependencies]\nmibz2={path=' + json.dumps(str(ROOT)) + '}\n[workspace]\n'
    )
    for i in range(12):
        (DATA / "windows" / f"w{i:02}.bin").write_bytes(blob(f"windows/wikidata-20261019/w{i:02}.bin", BENCH))


if __name__ == "__main__":
    main()
