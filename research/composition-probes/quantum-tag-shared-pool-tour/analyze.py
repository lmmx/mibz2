"""Analyze Stage 0 census, Stage 1 screen, Stage 2 confirmation, and diag telemetry."""

import csv
import statistics
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
RES = HERE / "results"


def load_tsv(name: str) -> list[dict[str, str]]:
    p = RES / name
    if not p.exists():
        return []
    with p.open(encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


def paired_summary(rows: list[dict[str, str]], arms: list[str], routes: list[str], rounds: int) -> str:
    by_rr: dict[tuple[str, int], dict[str, dict[str, str]]] = defaultdict(dict)
    for r in rows:
        by_rr[(r["route"], int(r["round"]))][r["arm"]] = r
    out: list[str] = []
    for route in routes:
        out.append(f"### Route `{route}` ({rounds} balanced randomized rounds)")
        out.append(
            "| Arm | Med CPU (ms) | vs `U` (wins) | Timed Ticks vs `U` | vs `FT_Ref` (wins) | Med RSS (MiB) | RSS vs `U` | Pool Cap | Spell Cap |"
        )
        out.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|")
        for a in arms:
            cpus = [float(by_rr[(route, rnd)][a]["proc_cpu_ms"]) for rnd in range(1, rounds + 1)]
            tks_u = [
                int(by_rr[(route, rnd)][a]["ticks"]) / int(by_rr[(route, rnd)]["U"]["ticks"])
                for rnd in range(1, rounds + 1)
            ]
            vs_u = [
                float(by_rr[(route, rnd)][a]["proc_cpu_ms"])
                / float(by_rr[(route, rnd)]["U"]["proc_cpu_ms"])
                for rnd in range(1, rounds + 1)
            ]
            vs_ft = [
                float(by_rr[(route, rnd)][a]["proc_cpu_ms"])
                / float(by_rr[(route, rnd)]["FT_Ref"]["proc_cpu_ms"])
                for rnd in range(1, rounds + 1)
            ]
            rss = [int(by_rr[(route, rnd)][a]["vm_hwm_kib"]) / 1024.0 for rnd in range(1, rounds + 1)]
            rss_u = [
                int(by_rr[(route, rnd)][a]["vm_hwm_kib"])
                / int(by_rr[(route, rnd)]["U"]["vm_hwm_kib"])
                for rnd in range(1, rounds + 1)
            ]
            wu = sum(1 for x in vs_u if x < 1.0)
            wft = sum(1 for x in vs_ft if x < 1.0)
            pool_kib = max(int(by_rr[(route, rnd)][a]["pool_cap"]) for rnd in range(1, rounds + 1)) // 1024
            spell_kib = max(int(by_rr[(route, rnd)][a]["spell_cap"]) for rnd in range(1, rounds + 1)) // 1024
            out.append(
                f"| `{a}` | {statistics.median(cpus):.1f} | {statistics.median(vs_u):.4f} ({wu}/{rounds}) "
                f"| {statistics.median(tks_u):.4f} | {statistics.median(vs_ft):.4f} ({wft}/{rounds}) "
                f"| {statistics.median(rss):.1f} | {statistics.median(rss_u):.4f}× "
                f"| {pool_kib} KiB | {spell_kib} KiB |"
            )
        out.append("")
    return "\n".join(out)


def diag_summary(rows: list[dict[str, str]]) -> str:
    if not rows:
        return ""
    by_ra: dict[tuple[str, str], list[dict[str, str]]] = defaultdict(list)
    for r in rows:
        by_ra[(r["route"], r["arm"])].append(r)
    routes = sorted({r["route"] for r in rows}, key=lambda x: ["seq", "bz_w3", "pool_w3"].index(x) if x in ["seq", "bz_w3", "pool_w3"] else 99)
    arms = ["C", "FT_Ref", "QT_FlatComp"]
    out = [
        "### Stage & Per-Thread `schedstat` Dissection (`diag` builds, Wikidata ×4)",
        "| Route | Arm | CPU (ms) | Open Induce (ms) | Wire (ms) | Tour Route (ms) | Tour Spell (ms) | Open Walk (ms) | Scanner Run (ms) | Worker Run (ms) | Magic Run (ms) |",
        "|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|",
    ]
    for route in routes:
        for arm in arms:
            rs = by_ra.get((route, arm), [])
            if not rs:
                continue
            def med_ms(col: str, div: float = 1e6) -> float:
                return statistics.median(float(r[col]) / div for r in rs)
            out.append(
                f"| `{route}` | `{arm}` | {med_ms('proc_cpu_ms', 1.0):.1f} "
                f"| {med_ms('induce_ns'):.1f} | {med_ms('wire_ns'):.1f} "
                f"| {med_ms('route_ns'):.1f} | {med_ms('spell_ns'):.1f} "
                f"| {med_ms('walk_ns'):.1f} | {med_ms('scanner_run_ns'):.1f} "
                f"| {med_ms('worker_run_ns'):.1f} | {med_ms('magic_run_ns'):.1f} |"
            )
    return "\n".join(out)


def main() -> None:
    s1 = load_tsv("stage1_screen.tsv")
    s2 = load_tsv("stage2_confirm.tsv")
    dg = load_tsv("diag.tsv")
    parts: list[str] = []
    if s1:
        parts.append("## Stage 1 Screen\n")
        parts.append(
            paired_summary(
                s1,
                ["U", "FT_Ref", "PT_Flat", "QT_FlatComp", "QT_SplitInduce", "QT_SelfDesc15"],
                ["seq", "bz_w2"],
                5,
            )
        )
    if s2:
        parts.append("## Stage 2 Confirmation\n")
        parts.append(
            paired_summary(
                s2,
                ["U", "FT_Ref", "QT_FlatComp", "QT_SelfDesc15"],
                ["seq", "bz_w1", "bz_w2", "bz_w3", "pool_w1", "pool_w2", "pool_w3"],
                7,
            )
        )
    if dg:
        parts.append(diag_summary(dg))
    summary = "\n".join(parts) + "\n"
    (RES / "SUMMARY.md").write_text(summary, encoding="utf-8")
    print(summary)


if __name__ == "__main__":
    main()
