"""Stage 1.5 deterministic Valgrind Callgrind matrix on refined M1d, M2a, M3b/e/f, U1/U2 arms."""
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DATA = HERE / "data"
DATA.mkdir(exist_ok=True)


def parse_callgrind_out(path: Path):
    events, totals = [], []
    for line in path.read_text(errors="replace").splitlines():
        if line.startswith("events:"):
            events = line.split(":", 1)[1].split()
        elif line.startswith("summary:"):
            totals = [int(x) for x in line.split(":", 1)[1].split()]
            break
    return dict(zip(events, totals))


def run_one(exe: Path, mode: str, arm: str, w00: Path, ll_cfg: str, out_file: Path):
    args = [mode, arm, str(w00)]
    if mode == "fresh1":
        args.append("1")
    cmd = [
        "valgrind", "--tool=callgrind", "--cache-sim=yes", "--branch-sim=yes",
        "--I1=32768,8,64", "--D1=32768,8,64", f"--LL={ll_cfg}",
        f"--callgrind-out-file={out_file}",
        str(exe), *args,
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    m = parse_callgrind_out(out_file)
    return res.stdout.strip(), m


def main():
    w00 = Path(sys.argv[1])
    stock_exe = ROOT / "target/stage-stock/target/release/examples/bench_probe"
    probe_exe = ROOT / "target/stage-probe/target/release/examples/bench_probe"

    arms = [
        ("stock", stock_exe),
        ("m1d", probe_exe),
        ("m2a", probe_exe),
        ("m3b", probe_exe),
        ("m3e", probe_exe),
        ("m3be", probe_exe),
        ("m3f", probe_exe),
        ("u1_safe", probe_exe),
        ("u1_dedup", probe_exe),
        ("u2_uninit", probe_exe),
        ("u2_full", probe_exe),
    ]

    cols = ["regime", "cache", "arm", "Ir", "Dr", "Dw", "D1mr", "D1mw", "DLmr", "DLmw", "Bc", "Bcm", "Bi"]
    rows = []
    print("\t".join(cols), flush=True)

    # 1. Borrowed pool w00 under L2_256K and L3_2M
    for cname, ll_cfg in [("L2_256K", "262144,8,64"), ("L3_2M", "2097152,16,64")]:
        for arm, exe in arms:
            cg_out = Path(f"/tmp/cg2_{cname}_{arm}.out")
            _, m = run_one(exe, "w00", arm, w00, ll_cfg, cg_out)
            row = ["pool_w00", cname, arm] + [str(m.get(k, 0)) for k in cols[3:]]
            rows.append(row)
            print("\t".join(row), flush=True)
            if cname == "L3_2M" and arm in ("stock", "m1d", "m2a", "m3e", "m3be", "m3f", "u1_safe", "u2_uninit", "u2_full"):
                ann = subprocess.check_output(
                    ["callgrind_annotate", "--auto=no", "--threshold=98", str(cg_out)],
                    text=True,
                )
                (DATA / f"cg2_funcs_{arm}.txt").write_text("\n".join(ann.splitlines()[:55]) + "\n")
            cg_out.unlink(missing_ok=True)

    # 2. Fresh-Vec whole-output w00 under L3_2M (isolates M2a memset elimination!)
    for arm, exe in [("stock", stock_exe), ("m1d", probe_exe), ("m2a", probe_exe), ("m3e", probe_exe), ("u1_safe", probe_exe), ("u2_uninit", probe_exe), ("u2_full", probe_exe)]:
        cg_out = Path(f"/tmp/cg2_fresh_{arm}.out")
        _, m = run_one(exe, "fresh1", arm, w00, "2097152,16,64", cg_out)
        row = ["fresh_w00", "L3_2M", arm] + [str(m.get(k, 0)) for k in cols[3:]]
        rows.append(row)
        print("\t".join(row), flush=True)
        if arm in ("stock", "u2_uninit", "u2_full"):
            ann = subprocess.check_output(
                ["callgrind_annotate", "--auto=no", "--threshold=98", str(cg_out)],
                text=True,
            )
            (DATA / f"cg2_fresh_funcs_{arm}.txt").write_text("\n".join(ann.splitlines()[:55]) + "\n")
        cg_out.unlink(missing_ok=True)

    (DATA / "callgrind_stage15.tsv").write_text(
        "\t".join(cols) + "\n" + "\n".join("\t".join(r) for r in rows) + "\n"
    )


if __name__ == "__main__":
    main()
