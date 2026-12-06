#!/usr/bin/env python3
"""Independently audit raw TSVs and Callgrind logs for open-contracted-top3gram (v5)."""

import csv
import hashlib
import statistics
import sys
from pathlib import Path


def summarize_tsv(path: Path):
    rows = {}
    with path.open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            arm = r["arm"]
            rows.setdefault(arm, []).append(r)
    out = {}
    for arm, rs in rows.items():
        cs = sorted(float(x["c_ms"]) for x in rs)
        es = sorted(float(x["e_ms"]) for x in rs)
        ces = sorted(float(x["ce_ms"]) for x in rs)
        discs = sorted(float(x["disc_ms"]) for x in rs)
        tbls = sorted(float(x["tbl_ms"]) for x in rs)
        props = sorted(float(x["prop_ms"]) for x in rs)
        out[arm] = {
            "n": len(rs),
            "c_med": statistics.median(cs),
            "c_min": cs[0],
            "c_max": cs[-1],
            "e_med": statistics.median(es),
            "ce_med": statistics.median(ces),
            "ce_min": ces[0],
            "ce_max": ces[-1],
            "spread": ces[-1] / ces[0] if ces[0] > 0 else 0.0,
            "disc_med": statistics.median(discs),
            "tbl_med": statistics.median(tbls),
            "prop_med": statistics.median(props),
            "tot_bytes": int(rs[-1]["tot_bytes"]),
            "pk_avg_kib": float(rs[-1]["pk_avg_kib"]),
            "pk_max_kib": float(rs[-1]["pk_max_kib"]),
            "declined": int(rs[-1]["declined"]),
            "words": int(rs[-1]["words"]),
            "u1_bytes": int(rs[-1]["u1_bytes"]),
        }
    return out


def zero_overlap(a, b, key_min="c_min", key_max="c_max"):
    return a[key_max] < b[key_min]


def main():
    data_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("data")
    tsvs = sorted(data_dir.glob("*.tsv"))
    for p in tsvs:
        if p.name.startswith("callgrind_"):
            print(f"=== {p.name} (deterministic callgrind) ===")
            with p.open() as f:
                for line in f:
                    print("  " + line.rstrip("\n"))
            continue
        s = summarize_tsv(p)
        ctrl = s.get("ctrl_open_fwd_4lane")
        v4d = s.get("v4d_endpoint_direct7")
        v2 = s.get("v2_back_trie_mlp4")
        valid = ctrl is not None and ctrl["spread"] <= 1.25
        print(f"=== {p.name} (ctrl4_spread={ctrl['spread'] if ctrl else 0:.4f} {'VALID' if valid else 'VOID'}) ===")
        for arm, m in s.items():
            r_v4d = f"{m['c_med']/v4d['c_med']:.4f}" if v4d and v4d["c_med"] > 0 else "-"
            zo_v4d = str(zero_overlap(m, v4d)) if v4d and arm != "v4d_endpoint_direct7" else "-"
            r_v2 = f"{m['c_med']/v2['c_med']:.4f}" if v2 and v2["c_med"] > 0 else "-"
            r_ctrl = f"{m['ce_med']/ctrl['ce_med']:.4f}" if ctrl and ctrl["ce_med"] > 0 else "-"
            print(
                f"  {arm:22s} C={m['c_med']:7.2f} [{m['c_min']:7.2f}..{m['c_max']:7.2f}] "
                f"E={m['e_med']:6.2f} CE={m['ce_med']:7.2f} C/v4d={r_v4d} zo4={zo_v4d:5s} "
                f"C/v2={r_v2} CE/ctrl4={r_ctrl} disc={m['disc_med']:6.2f} tbl={m['tbl_med']:6.2f} "
                f"prop={m['prop_med']:6.2f} pk={m['pk_avg_kib']:6.1f}/{m['pk_max_kib']:6.1f}KiB "
                f"decl={m['declined']} totB={m['tot_bytes']} words={m['words']} u1B={m['u1_bytes']}"
            )

    # Write MANIFEST.sha256 covering all data files except MANIFEST.sha256 itself
    manifest = data_dir / "MANIFEST.sha256"
    lines = []
    for f in sorted(data_dir.iterdir()):
        if f.is_file() and f.name != "MANIFEST.sha256":
            h = hashlib.sha256(f.read_bytes()).hexdigest()
            lines.append(f"{h}  {f.name}")
    manifest.write_text("\n".join(lines) + "\n")
    print(f"Wrote {len(lines)} entries to {manifest}")


if __name__ == "__main__":
    main()
