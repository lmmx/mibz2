"""Stage 1 deterministic Valgrind Callgrind causal attribution on real Wikidata w00.bz2 (37 blocks)."""
import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DATA = HERE / "data"
DATA.mkdir(exist_ok=True)


def parse_callgrind_out(path: Path):
    events = []
    totals = []
    for line in path.read_text(errors="replace").splitlines():
        if line.startswith("events:"):
            events = line.split(":", 1)[1].split()
        elif line.startswith("summary:"):
            totals = [int(x) for x in line.split(":", 1)[1].split()]
            break
    return dict(zip(events, totals))


def run_one(exe: Path, arm: str, w00: Path, ll_cfg: str, out_file: Path):
    cmd = [
        "valgrind",
        "--tool=callgrind",
        "--cache-sim=yes",
        "--branch-sim=yes",
        "--I1=32768,8,64",
        "--D1=32768,8,64",
        f"--LL={ll_cfg}",
        f"--callgrind-out-file={out_file}",
        str(exe),
        "w00",
        arm,
        str(w00),
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    # Verify exact bytes and fold
    out_line = [l for l in res.stdout.splitlines() if l.startswith("W00 ")][0]
    m = parse_callgrind_out(out_file)
    return out_line, m


def main():
    w00 = Path(sys.argv[1])
    stock_exe = ROOT / "target/stage-stock/target/release/examples/bench_probe"
    probe_exe = ROOT / "target/stage-probe/target/release/examples/bench_probe"

    arms = [
        ("stock", stock_exe),
        ("base", probe_exe),
        ("m1a", probe_exe),
        ("m1b", probe_exe),
        ("m1c", probe_exe),
        ("m3a", probe_exe),
        ("m3b", probe_exe),
        ("m3c", probe_exe),
        ("m3d", probe_exe),
        ("u1b", probe_exe),
    ]
    caches = [
        ("L2_256K", "262144,8,64"),
        ("L3_2M", "2097152,16,64"),
    ]

    rows = []
    cols = ["cache", "arm", "Ir", "Dr", "Dw", "D1mr", "D1mw", "DLmr", "DLmw", "Bc", "Bcm"]
    print("\t".join(cols), flush=True)
    ref_fold = None
    for cname, ll_cfg in caches:
        for arm, exe in arms:
            cg_out = Path(f"/tmp/cg_{cname}_{arm}.out")
            w00_line, m = run_one(exe, arm, w00, ll_cfg, cg_out)
            fold = re.search(r"fold=(\d+)", w00_line).group(1)
            if ref_fold is None:
                ref_fold = fold
            else:
                assert fold == ref_fold, f"fold mismatch on {arm}: {fold} != {ref_fold}"
            row = [cname, arm] + [str(m.get(k, 0)) for k in cols[2:]]
            rows.append(row)
            print("\t".join(row), flush=True)

            # Save top-20 function breakdown for L3_2M key arms
            if cname == "L3_2M" and arm in ("stock", "m1b", "m1c", "m3a", "m3b", "m3c", "u1b"):
                ann = subprocess.check_output(
                    ["callgrind_annotate", "--auto=no", "--threshold=98", str(cg_out)],
                    text=True,
                )
                (DATA / f"cg_funcs_{arm}.txt").write_text("\n".join(ann.splitlines()[:55]) + "\n")
            cg_out.unlink(missing_ok=True)

    (DATA / "callgrind_stage1.tsv").write_text(
        "\t".join(cols) + "\n" + "\n".join("\t".join(r) for r in rows) + "\n"
    )


if __name__ == "__main__":
    main()
