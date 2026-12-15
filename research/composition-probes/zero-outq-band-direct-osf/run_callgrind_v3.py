"""Targeted Stage 1.5 Callgrind batch for M2b / U3 / fixed U2_full on w00.bz2."""
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DATA = HERE / "data"
DATA.mkdir(exist_ok=True)

EVENTS = ["Ir", "Dr", "Dw", "D1mr", "D1mw", "DLmr", "DLmw", "Bc", "Bcm", "Bi", "Bim"]


def run_cg(exe: Path, mode: str, arm: str, corpus: Path, ll_spec: str, out_file: Path, func_out: Path | None = None):
    cmd = [
        "valgrind", "--tool=callgrind",
        "--cache-sim=yes", "--branch-sim=yes",
        "--I1=32768,8,64", "--D1=32768,8,64", f"--LL={ll_spec}",
        f"--callgrind-out-file={out_file}",
        str(exe), mode, arm, str(corpus), "1",
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    ann = subprocess.run(
        ["callgrind_annotate", "--auto=no", "--threshold=98", str(out_file)],
        capture_output=True, text=True, check=True,
    ).stdout
    if func_out is not None:
        func_out.write_text(ann)
    header = None
    totals = None
    for line in ann.splitlines():
        if line.strip().startswith("Ir ") and "Dr" in line and "Dw" in line and header is None:
            header = line.split()
        elif "PROGRAM TOTALS" in line:
            cleaned = re.sub(r"\([^)]*\)", "", line.split("PROGRAM TOTALS")[0])
            nums = re.findall(r"[\d,]+", cleaned)
            totals = [int(x.replace(",", "")) for x in nums]
            break
    assert header and totals and len(totals) >= len(header), f"parse fail for {arm}"
    ev = dict(zip(header, totals))
    return {k: ev.get(k, 0) for k in EVENTS}


def main():
    corpus = Path(sys.argv[1])
    mode = sys.argv[2]  # w00 or fresh1
    ll_name = sys.argv[3]  # L2_256K or L3_2M
    arms = sys.argv[4].split(",")
    ll_spec = "262144,8,64" if ll_name == "L2_256K" else "2097152,16,64"
    stock_exe = ROOT / "target/stage-stock/target/release/examples/bench_probe"
    probe_exe = ROOT / "target/stage-probe/target/release/examples/bench_probe"
    out_tsv = DATA / f"callgrind_v3_{mode}_{ll_name}.tsv"
    lines = ["mode\tcache\tarm\t" + "\t".join(EVENTS)]
    print(f"\n=== CALLGRIND {mode} {ll_name} ===")
    print(f"{'arm':<10} {'Ir(M)':>8} {'Dw(M)':>8} {'D1mr(K)':>8} {'D1mw(K)':>8} {'DLmr(K)':>8} {'DLmw(K)':>8} {'Bcm(K)':>8} {'Bi(K)':>8}")
    for arm in arms:
        exe = stock_exe if arm == "stock" else probe_exe
        cg_file = DATA / f"cg3_{mode}_{ll_name}_{arm}.out"
        func_file = DATA / f"cg3_{mode}_{ll_name}_funcs_{arm}.txt" if arm in ("stock", "m2b", "u3_full", "u2_full") else None
        ev = run_cg(exe, mode, arm, corpus, ll_spec, cg_file, func_file)
        cg_file.unlink(missing_ok=True)
        lines.append(f"{mode}\t{ll_name}\t{arm}\t" + "\t".join(str(ev[k]) for k in EVENTS))
        print(
            f"{arm:<10} {ev['Ir']/1e6:8.2f} {ev['Dw']/1e6:8.2f} "
            f"{ev['D1mr']/1e3:8.1f} {ev['D1mw']/1e3:8.1f} "
            f"{ev['DLmr']/1e3:8.1f} {ev['DLmw']/1e3:8.1f} "
            f"{ev['Bcm']/1e3:8.1f} {ev['Bi']/1e3:8.1f}",
            flush=True,
        )
    out_tsv.write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
