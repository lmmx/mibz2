#!/usr/bin/env python3
"""Run Valgrind Cachegrind across i9-10900K per-worker L3 shares and parse totals + top functions.

Geometry matches i9-10900K:
  L1i = 32 KiB, 8-way, 64 B lines
  L1d = 32 KiB, 8-way, 64 B lines
  LL  = 2 MiB 16-way (10W share of 20 MiB L3)
      = 2.5 MiB 20-way (8W share)
      = 4 MiB 16-way (5W share)
      = 16 MiB 16-way (1W uncontended)
"""
import argparse, json, re, subprocess, sys
from pathlib import Path

GEOMS = [
    ("2M_10w",  "2097152,16,64"),
    ("2.5M_8w", "2621440,20,64"),
    ("4M_5w",   "4194304,16,64"),
    ("16M_1w",  "16777216,16,64"),
]

def run_one(exe: str, corpus: str, workers: int, label: str, geom_name: str, ll: str, out_dir: Path):
    cg_out = out_dir / f"{label}_{geom_name}.cg"
    cmd = [
        "valgrind", "--tool=cachegrind", "--cache-sim=yes",
        f"--I1=32768,8,64", f"--D1=32768,8,64", f"--LL={ll}",
        f"--cachegrind-out-file={cg_out}",
        exe, corpus, str(workers),
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    text = res.stderr
    def grab(pat):
        m = re.search(pat, text)
        return int(m.group(1).replace(",", "")) if m else None
    row = {
        "label": label,
        "geom": geom_name,
        "ll": ll,
        "stdout": res.stdout.strip(),
        "Ir": grab(r"I refs:\s+([\d,]+)"),
        "Dr": grab(r"D refs:\s+([\d,]+)\s+\("),
        "D1mr": grab(r"D1 misses:\s+[\d,]+\s+\(\s*([\d,]+)\s+rd"),
        "D1mw": grab(r"D1 misses:\s+[\d,]+\s+\(\s*[\d,]+\s+rd\s+\+\s*([\d,]+)\s+wr"),
        "DLmr": grab(r"LLd misses:\s+[\d,]+\s+\(\s*([\d,]+)\s+rd"),
        "DLmw": grab(r"LLd misses:\s+[\d,]+\s+\(\s*[\d,]+\s+rd\s+\+\s*([\d,]+)\s+wr"),
        "ILmr": grab(r"LLi misses:\s+([\d,]+)"),
    }
    m = re.search(r"D refs:\s+[\d,]+\s+\(\s*([\d,]+)\s+rd\s+\+\s*([\d,]+)\s+wr", text)
    if m:
        row["Dr"] = int(m.group(1).replace(",", ""))
        row["Dw"] = int(m.group(2).replace(",", ""))
    return row

def top_funcs(cg_file: Path, sort_col: str = "DLmw", limit: int = 20):
    res = subprocess.run(
        ["cg_annotate", f"--sort={sort_col}", "--threshold=0.1", str(cg_file)],
        capture_output=True, text=True, check=True,
    )
    lines = res.stdout.splitlines()
    return "\n".join(lines[: limit + 25])

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("exe")
    ap.add_argument("corpus")
    ap.add_argument("label")
    ap.add_argument("--workers", type=int, default=1)
    ap.add_argument("--out-dir", default="target/cg")
    ap.add_argument("--geoms", default="all")
    args = ap.parse_args()
    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    geoms = GEOMS if args.geoms == "all" else [g for g in GEOMS if g[0] in args.geoms.split(",")]
    rows = []
    for gname, ll in geoms:
        print(f"Running {args.label} @ {gname} ({ll})...", file=sys.stderr, flush=True)
        r = run_one(args.exe, args.corpus, args.workers, args.label, gname, ll, out_dir)
        rows.append(r)
        mb_r = r["DLmr"] * 64 / 1e6
        mb_w = r["DLmw"] * 64 / 1e6
        print(f"  {gname:8s} Ir={r['Ir']:13,} Dr={r['Dr']:12,} Dw={r['Dw']:12,} "
              f"DLmr={r['DLmr']:9,} ({mb_r:6.1f} MB x1 / {mb_r*4:6.1f} MB x4) "
              f"DLmw={r['DLmw']:9,} ({mb_w:6.1f} MB x1 / {mb_w*4:6.1f} MB x4) | {r['stdout']}", flush=True)
    (out_dir / f"{args.label}.json").write_text(json.dumps(rows, indent=2))
    if any(r["geom"] == "2M_10w" for r in rows):
        txt = top_funcs(out_dir / f"{args.label}_2M_10w.cg", "DLmw", 22)
        (out_dir / f"{args.label}_2M_DLmw.txt").write_text(txt)

if __name__ == "__main__":
    main()
