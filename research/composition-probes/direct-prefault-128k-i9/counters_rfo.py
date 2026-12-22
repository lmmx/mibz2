#!/usr/bin/env python3
"""Separate unmultiplexed Comet Lake RFO/L2 hardware counter pass for bench-direct-prefault-128k-i9.

Runs AFTER all timing rounds so `perf stat` never perturbs `api_s` or `wall`.
Raw Intel SDM encodings match bench/counters.py (Skylake/Comet Lake core PMU, <=3 programmable
counters per group so enabled% == 100.0% without multiplexing).

Subcommands:
  counters_rfo.py --validate --out OUT.jsonl
  counters_rfo.py run --ab AB --threads 10 --reps 4 --files F1 F2 --out OUT.jsonl [--build default]
  counters_rfo.py summarize DEFAULT.jsonl [JCC32.jsonl]
"""

import argparse
import json
import os
import shutil
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ARMS = ["direct-plain", "direct-mpw-block", "direct-mpw-128k"]
KNOWN_HASH = {
    "wikidata-x4": ("0bb184f44d120804", 838_800_784),
    "wikidata-distinct-1200": ("4a44f05c9ad89fd6", 853_199_974),
}


def raw(name, event, umask, cmask=0):
    cm = f",cmask={cmask}" if cmask else ""
    return f"cpu/event={event:#04x},umask={umask:#04x}{cm},name={name}/"


# Each group keeps <= 3 programmable events alongside fixed cycles/instructions/SW events.
GROUPS = {
    "l2_rfo": [
        "cycles",
        "instructions",
        raw("l2_miss", 0x24, 0x3F),
        raw("l2_rfo_miss", 0x24, 0x22),
        raw("l2_all_rfo", 0x24, 0xE2),
        "page-faults",
    ],
    "offcore_rfo": [
        "cycles",
        "instructions",
        raw("offcore_demand_rfo", 0xB0, 0x02),
        raw("llc_misses", 0x2E, 0x41),
        "minor-faults",
    ],
    "priv_cycles": [
        "cycles",
        "cycles:u",
        "cycles:k",
        "task-clock",
    ],
}


def label(event):
    if event.startswith("cpu/") and "name=" in event:
        return event.split("name=", 1)[1].split(",", 1)[0].rstrip("/")
    return event


def parse_perf_csv(text, events):
    """Parse `perf stat -x,` output into ({label: value}, {label: enabled_pct}, missing_list)."""
    labels = [label(e) for e in events]
    by_name = {}
    enabled = {}
    ordered = []
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split(",")
        if len(parts) < 3:
            continue
        val_s, _, ev = parts[0].strip(), parts[1].strip(), parts[2].strip()
        pct_s = parts[4].strip() if len(parts) >= 5 else "100.00"
        try:
            pct = float(pct_s) if pct_s else 100.0
        except ValueError:
            pct = 0.0
        if val_s in ("<not supported>", "<not counted>", ""):
            val = None
        else:
            try:
                val = float(val_s)
            except ValueError:
                val = None
        ev_clean = ev.split("/", 1)[1] if ev.startswith("cpu/") and ev.endswith("/") else ev
        if ev in labels:
            key = ev
        elif ev_clean in labels:
            key = ev_clean
        else:
            key = ev
        by_name[key] = val
        enabled[key] = pct
        ordered.append((val, pct))

    if all(l in by_name for l in labels):
        counts = {l: by_name[l] for l in labels}
        en = {l: enabled[l] for l in labels}
    elif len(ordered) == len(labels):
        counts = {l: ordered[i][0] for i, l in enumerate(labels)}
        en = {l: ordered[i][1] for i, l in enumerate(labels)}
    else:
        counts = {l: by_name.get(l) for l in labels}
        en = {l: enabled.get(l, 0.0) for l in labels}
    missing = [l for l in labels if counts.get(l) is None]
    return counts, en, missing


def preflight_groups():
    """Probe each event group on this host via `perf stat`. Never fails hard on missing events."""
    if shutil.which("perf") is None:
        return False, "perf binary not found", {}
    available = {}
    reasons = []
    for gname, events in GROUPS.items():
        cmd = ["perf", "stat", "-x,", "-e", ",".join(events), "--", "true"]
        try:
            p = subprocess.run(cmd, capture_output=True, text=True, timeout=10)
        except Exception as exc:
            reasons.append(f"{gname}: {exc}")
            available[gname] = False
            continue
        if p.returncode != 0:
            reasons.append(f"{gname}: rc={p.returncode} {p.stderr.strip()[:160]}")
            available[gname] = False
            continue
        counts, _en, missing = parse_perf_csv(p.stderr, events)
        if missing:
            reasons.append(f"{gname}: missing {missing}")
            available[gname] = False
        else:
            available[gname] = True
    any_ok = any(available.values())
    return any_ok, "; ".join(reasons) if reasons else "ok", available


def arm_perm(rep):
    perms = [
        [0, 1, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
        [1, 0, 2],
        [0, 2, 1],
    ]
    return [ARMS[i] for i in perms[rep % len(perms)]]


def run_cmd(args):
    any_ok, reason, avail = preflight_groups()
    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    meta = {
        "kind": "meta",
        "build": args.build,
        "perf_available": any_ok,
        "groups_available": avail,
        "reason": reason,
    }
    if not any_ok:
        out_path.write_text(json.dumps(meta) + "\n")
        print(f"counters_rfo ({args.build}): unavailable ({reason}); skipping counter collection")
        return 0

    lines = [json.dumps(meta)]
    ab = str(Path(args.ab).resolve())
    for fpath in args.files:
        corpus = Path(fpath).stem
        for rep in range(args.reps):
            for arm in arm_perm(rep):
                for gname, events in GROUPS.items():
                    if not avail.get(gname):
                        continue
                    csv_tmp = out_path.with_suffix(f".{gname}.tmp.csv")
                    cmd = [
                        "perf",
                        "stat",
                        "-x,",
                        "-o",
                        str(csv_tmp),
                        "-e",
                        ",".join(events),
                        "--",
                        ab,
                        "child",
                        arm,
                        str(args.threads),
                        str(fpath),
                    ]
                    env = os.environ.copy()
                    env.pop("PROV128_FORCE_WORKERS", None)
                    p = subprocess.run(cmd, capture_output=True, text=True, env=env, timeout=300)
                    csv_text = csv_tmp.read_text() if csv_tmp.exists() else ""
                    if csv_tmp.exists():
                        csv_tmp.unlink()
                    child_line = next(
                        (l.strip() for l in reversed(p.stdout.splitlines()) if l.strip().startswith("{")),
                        "",
                    )
                    child = json.loads(child_line) if child_line else {}
                    counts, en, missing = parse_perf_csv(csv_text, events)
                    multiplexed = any(v < 99.9 for v in en.values())
                    ok = p.returncode == 0 and not missing and not multiplexed and not child.get("err")
                    if corpus in KNOWN_HASH:
                        h, sz = KNOWN_HASH[corpus]
                        ok = ok and child.get("hash") == h and child.get("out") == sz
                    ok = ok and child.get("used_direct") is True and child.get("forced_workers") is None
                    rec = {
                        "kind": "sample",
                        "build": args.build,
                        "corpus": corpus,
                        "rep": rep,
                        "arm": arm,
                        "group": gname,
                        "ok": ok,
                        "rc": p.returncode,
                        "missing": missing,
                        "multiplexed": multiplexed,
                        "enabled": en,
                        "counts": counts,
                        "out": child.get("out"),
                        "hash": child.get("hash"),
                        "used_direct": child.get("used_direct"),
                        "forced_workers": child.get("forced_workers"),
                        "api_s": child.get("api_s"),
                        "provision_calls": child.get("provision_calls"),
                        "provision_bytes": child.get("provision_bytes"),
                    }
                    lines.append(json.dumps(rec))
    out_path.write_text("\n".join(lines) + "\n")
    samples = [json.loads(l) for l in lines[1:]]
    bad = sum(1 for s in samples if not s["ok"])
    print(f"counters_rfo ({args.build}): collected {len(samples)} samples ({bad} flagged)")
    return 0


def summarize_file(path: Path):
    rows = [json.loads(l) for l in path.read_text().splitlines() if l.strip()]
    meta = next((r for r in rows if r.get("kind") == "meta"), {})
    if not meta.get("perf_available"):
        return f"\n## RFO/L2 Counters ({path.name})\n\nUnavailable: {meta.get('reason', 'unknown')}\n"
    samples = [r for r in rows if r.get("kind") == "sample" and r.get("ok")]
    if not samples:
        return f"\n## RFO/L2 Counters ({path.name})\n\nNo valid unmultiplexed samples.\n"

    by_corpus = defaultdict(lambda: defaultdict(lambda: defaultdict(list)))
    for s in samples:
        out_b = float(s.get("out") or 1)
        for ev, val in s["counts"].items():
            if val is not None:
                by_corpus[s["corpus"]][ev][s["arm"]].append((s["rep"], val, out_b))

    metrics = [
        "l2_miss",
        "l2_rfo_miss",
        "l2_all_rfo",
        "offcore_demand_rfo",
        "llc_misses",
        "cycles:k",
        "cycles:u",
        "instructions",
        "minor-faults",
    ]
    out_lines = [f"\n## RFO/L2 Counters ({meta.get('build', path.name)})\n"]
    for corpus in sorted(by_corpus):
        out_lines.append(f"### {corpus}\n")
        out_lines.append(
            "| metric | plain / MiB | block / MiB | 128k / MiB | block/plain | 128k/plain | 128k/block |"
        )
        out_lines.append("|---|--:|--:|--:|--:|--:|--:|")
        evmap = by_corpus[corpus]
        for m in metrics:
            if m not in evmap:
                continue
            meds = {}
            paired = {}
            for arm in ARMS:
                vals = evmap[m].get(arm, [])
                if not vals:
                    continue
                meds[arm] = statistics.median(v / (b / 1048576.0) for _, v, b in vals)
                paired[arm] = {r: v for r, v, _ in vals}
            if len(meds) < 3:
                continue

            def med_ratio(a, b):
                reps = sorted(set(paired[a]) & set(paired[b]))
                ratios = [paired[a][r] / paired[b][r] for r in reps if paired[b][r] > 0]
                return f"{statistics.median(ratios):.4f}" if ratios else "n/a"

            out_lines.append(
                f"| {m} | {meds[ARMS[0]]:.0f} | {meds[ARMS[1]]:.0f} | {meds[ARMS[2]]:.0f} | "
                f"{med_ratio(ARMS[1], ARMS[0])} | {med_ratio(ARMS[2], ARMS[0])} | {med_ratio(ARMS[2], ARMS[1])} |"
            )
        # Derived L2 RFO hit rate if both l2_all_rfo and l2_rfo_miss are present.
        if "l2_all_rfo" in evmap and "l2_rfo_miss" in evmap:
            rates = []
            for arm in ARMS:
                a_map = {r: v for r, v, _ in evmap["l2_all_rfo"].get(arm, [])}
                m_map = {r: v for r, v, _ in evmap["l2_rfo_miss"].get(arm, [])}
                reps = sorted(set(a_map) & set(m_map))
                rs = [1.0 - (m_map[r] / a_map[r]) for r in reps if a_map[r] > 0]
                rates.append(f"{100.0 * statistics.median(rs):.1f}%" if rs else "n/a")
            out_lines.append(
                f"| l2_rfo_hit_rate | {rates[0]} | {rates[1]} | {rates[2]} | — | — | — |"
            )
        out_lines.append("")
    return "\n".join(out_lines)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--validate", action="store_true")
    ap.add_argument("--out", default="")
    sub = ap.add_subparsers(dest="cmd")

    p_run = sub.add_parser("run")
    p_run.add_argument("--ab", required=True)
    p_run.add_argument("--threads", type=int, default=10)
    p_run.add_argument("--reps", type=int, default=4)
    p_run.add_argument("--files", nargs="+", required=True)
    p_run.add_argument("--out", required=True)
    p_run.add_argument("--build", default="default")

    p_sum = sub.add_parser("summarize")
    p_sum.add_argument("files", nargs="+")

    args = ap.parse_args()
    if args.validate:
        any_ok, reason, avail = preflight_groups()
        rec = {
            "kind": "meta",
            "validate": True,
            "perf_available": any_ok,
            "groups_available": avail,
            "reason": reason,
        }
        if args.out:
            Path(args.out).parent.mkdir(parents=True, exist_ok=True)
            Path(args.out).write_text(json.dumps(rec) + "\n")
        print(f"counters_rfo validate: perf_available={any_ok} groups={avail} reason={reason}")
        return 0
    if args.cmd == "run":
        return run_cmd(args)
    if args.cmd == "summarize":
        for f in args.files:
            print(summarize_file(Path(f)))
        return 0
    ap.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main())
