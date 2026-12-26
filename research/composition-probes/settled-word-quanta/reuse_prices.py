"""F31. Price equality of pending edits separately from repeated output use."""

from __future__ import annotations

import argparse
import csv
import io
import json
from collections import Counter
from dataclasses import asdict
from functools import cache

from lab import FLAGS
from prices import ANCHOR, X1, Ledger, wall
from reuse_census import ROOT, events, old_paths
from reuse_rules import assign, rules
from spill_prices import MISS, REAL


def placement(t, aliases):
    """Conservative increased line pressure. No credit for better alignment."""
    moved = 0
    removed = 0
    q = Counter()
    for i, (e, j) in enumerate(zip(t["edits"], aliases, strict=True)):
        n = e["n"]
        hit = i != j
        if n > 16:
            tail = max(0, (n - 128 + 63) // 64)
            if hit or (moved % 32):
                # A displaced 130-byte head may split two previously
                # aligned AVX loads and touch an extra length line.
                q["head_splits"] += 2 * int(t["active"])
                q["head_line"] += int(t["active"])
            if hit or (removed % 32):
                q["tail_splits"] += tail if t["active"] else (n + 63) // 64
                if t["active"] and not hit:
                    q["prepare_splits"] += 2 + ((n + 63) // 64 if n > 128 else 0)
        if hit:
            moved += 1
            removed += n * (n > 16)
    return q


def block(t, rule):
    targets, q = assign(rule, t)
    data = t["edits"]
    q.update(
        programs=1,
        active=t["active"],
        output=t["output"],
        stock=t["stock"],
        rows=len(data),
        hits=sum(x["grouped"] for x in data),
        starts=int(bool(data)),
    )
    if rule.strategy == "directory":
        # Slot includes the representative, proof, result, length and stamp.
        cells = rule.size or t["raw_words"]
        q.update(table_bytes=24 * cells)
    elif rule.strategy == "marks":
        q.update(mark_bytes=2 * sum(a["grouped"] for a in data))
    if rule.physical:
        q.update(placement(t, targets))
    for i, (x, j) in enumerate(zip(data, targets, strict=True)):
        n = x["n"]
        use = t["active"]
        q["wide_tests"] += use * (n > 128)
        q["active_edits"] += use
        if i == j:
            continue
        q["affected_hits"] += x["grouped"]
        if rule.skip:
            q.update(
                edit_bytes=n,
                source_bytes=x["w"] - x["grouped"],
                repeat_bytes=n - x["w"] + x["grouped"],
            )
        if rule.physical:
            for l in FLAGS:
                # Comparing edit_buf can only avoid the slot construction.
                # Do not include the original final append of the last slice.
                tag = "normal" if n <= 16 else "long"
                ops = x["slots"][l] if rule.skip else max(0, old_paths()[l][tag]["ops"] - 11)
                assert ops >= 30
                q["caller_" + l] += ops - 30
            q.update(
                pairs=1,
                short=n <= 16,
                tape=n * (n > 16),
                copy_inline=n * (n <= 16),
                heads=use,
                holes=use * (n <= 16),
            )
        if n > 128 and use:
            vec = (n + 15) // 16
            q.update(
                seed=1, seed_bytes=n, seed_vectors=vec, partial=n % 16 != 0, products=2 * vec + 1
            )
    assert q["tape"] + q["copy_inline"] == sum(
        x["n"] for i, x in enumerate(data) if rule.physical and targets[i] != i
    )
    assert q["edit_bytes"] == q["source_bytes"] + q["repeat_bytes"]
    q["scratch"] = (
        q["table_bytes"] + q["mark_bytes"] + (24 * rule.size if rule.strategy == "recent" else 0)
    )
    return q


@cache
def volume(split, rule):
    total = Counter()
    peak = 0
    for t in events(split):
        q = block(t, rule)
        peak = max(peak, q["scratch"])
        total.update(q)
    total["peak"] = peak
    return total


def budget(f, q):
    """Detection and retained work in issue slots, beyond the reserved 30 on every match."""
    strategy = f.strategy
    skip = f.skip
    apply = f.physical
    rows = q["rows"] if apply else q["active_edits"]
    hits = q["hits"]
    n = q["taken"]
    programs = q["starts"] if apply else q["active"]
    tries = q["tries"]
    charges = Counter()
    # Absorb possible changes to the search, guard and scalar fallback.
    # Compare this reserve to the separately inspected binary later.
    if apply:
        charges["earlier"] = 12 * hits + 12 * programs
        charges["unmatched"] = 8 * (rows - n)
        charges["stop"] = rows + 2 * programs
        charges["physical"] = 2 * n
    else:
        charges["prepare"] = 3 * rows + 5 * programs
    if skip:
        charges["singleton"] = q["simple"] * 12 + q["letter"] * 3 + q["zero_checks"] * 3
        charges["sequence"] = q["lists"] * 15 + q["compares"] * 12 + q["norm"] * 5
        charges["boundary"] = q["end_check"] * 7
    if strategy == "following":
        charges["start"] = 7 * (rows - n) + 3 * programs
        charges["replay"] = 11 * n + 5 * q["run_start"]
    elif strategy == "previous":
        charges["start"] = 8 * rows + 4 * programs
        charges["retain"] = 9 * (rows - n) + 4 * n
    elif strategy == "sequence":
        charges["start"] = 9 * (rows - n) + 5 * programs
        charges["replay"] = 10 * n + 5 * q["run_start"]
    elif strategy == "hybrid":
        charges["start"] = 14 * (rows - n) + 7 * programs
        charges["replay"] = 13 * n + 7 * q["run_start"]
    elif strategy == "marks":
        charges["route"] = 10 * rows + 9 * hits + 8 * programs
        charges["mark"] = 8 * n + 4 * q["run_start"]
    elif strategy == "directory":
        charges["table"] = 11 * q["table_read"] + 10 * q["table_write"] + 22 * programs
        charges["replay"] = 6 * n
    elif strategy == "recent":
        charges["start"] = 6 * rows + 8 * programs
        charges["retain"] = (7 + 4 * f.size) * q["remember"] + 6 * tries
    elif strategy == "buffer":
        charges["buffer"] = 6 * rows + 13 * tries + 9 * q["memcmp"] + 5 * n
    elif strategy == "seed":
        charges["seed"] = 7 * q["wide_tests"] + 15 * tries + 9 * q["memcmp"] + 6 * n
    else:
        raise ValueError(strategy)
    if f.proof == "source":
        charges["source"] = 5 * rows + 3 * tries
    if f.gate != "all":
        charges["gate"] = 3 * (rows - n if strategy in ("sequence", "following") else rows)
    return charges


def risk(f, q):
    # Count both outcomes. A long run gives a start and an end, never
    # a free branch merely because a test happens to succeed frequently.
    mix = Counter()
    if f.strategy in ("following", "sequence", "hybrid"):
        mix["exit"] = q["run_start"] + q["fail"]
        mix["leading"] = q["out_of_line"]
    else:
        mix["decision"] = q["minority"]
        mix["probes"] = q["test_misses"]
    if f.strategy in ("hybrid", "marks", "sequence", "recent"):
        mix["multi"] = q["out_of_line"]
    if f.gate != "all":
        mix["gate"] = q["activity"]
    if f.strategy in ("seed", "buffer"):
        mix["compare"] = min(q["memcmp"], q["tries"] - q["memcmp"])
    return mix


def gross(f, q, r, l):
    u, c, h, m = [r[k] for k in ("issue", "clk", "hot", "copy")]
    return {
        "editor": q["caller_" + l] * u,
        "payload": (q["edit_bytes"] + q["tape"] + q["copy_inline"]) * m,
        "pairs": q["pairs"] * 17 * m,
        "preparation": q["heads"] * (6 * u + 132 * m + 128 * h),
        "vectors": q["seed_vectors"] * (13 * u + 16 * h),
        "partial": q["partial"] * (10 * u + 16 * h),
        "finish": q["seed"] * (36 * u + 4 * c + 8 * h),
    }


def added(f, q, r, slots, exposure):
    u, c, h, m, local = [r[k] for k in ("issue", "clk", "hot", "copy", "l1")]
    fees = {k: v * u for k, v in slots.items()}
    fees["hits read"] = (12 * q["tries"] + 12 * q["compares"]) * h if f.skip else 0
    fees["empty check"] = q["norm"] * local
    fees["two operands"] = 2 * q["compared"] * h
    fees["table memory"] = (
        q["table_bytes"] * r["zero"] + 24 * m * q["table_write"] + local * q["table_read"]
    )
    fees["mark traffic"] = q["mark_bytes"] * (h + m)
    fees["live records"] = 24 * m * q["remember"] + local * q["tries"] * int(f.strategy == "recent")
    fees["head line"] = local * q["head_line"]
    fees["load alignment"] = 0.25 * c * (q["head_splits"] + q["tail_splits"] + q["prepare_splits"])
    fees["risk"] = r["miss"] * sum(exposure.values()) * MISS
    if f.strategy == "seed":
        fees["seed write"] = 8 * m * q["taken"]
        if f.proof == "source":
            fees["source memory"] = 4 * m * q["rows"] + 4 * h * q["active_edits"]
    return fees


@cache
def control(split, l):
    path = ROOT.parent / f"f27/base-{split}.json"
    return json.loads(path.read_bytes())[l]["before"]


def quote(split, l, f):
    q = volume(split, f)
    old = control(split, l)
    assert q["output"] == old["output"] and q["active"] == old["programs"]
    assert old["products"] == 1 - old["multiplications"] / q["stock"]
    b = Ledger(q["output"], l)
    slots = budget(f, q)
    exposure = risk(f, q)
    free = gross(f, q, b.rates, l)
    fees = added(f, q, b.rates, slots, exposure)
    save = {k: REAL * v for k, v in free.items()}
    b.price(f.key, f.note, free, save, fees, f.strategy, "Only established command equivalences")
    price = b.entries[f.key]
    rm = old["removed"] + price["cost"]["removed"]
    ad = old["added"] + price["cost"]["added"]
    total = ANCHOR - wall(rm, ad)
    gain = total - old["estimate"]
    high = (1 - MISS) * sum(exposure.values()) * b.rates["miss"] * X1 / q["output"] / 1e6
    gate = 1 - (old["multiplications"] - q["products"]) / q["stock"]
    assert gate >= old["products"] and old["read"] >= 0
    return dict(
        plan=asdict(f),
        counts=q,
        slots=slots,
        exposure=exposure,
        charge=price,
        removed=rm,
        added=ad,
        total=total,
        parent=old["estimate"],
        gain=gain,
        high=ANCHOR - wall(rm, ad + high) - old["estimate"],
        stress=ANCHOR - wall(0.9 * rm, 1.25 * ad),
        read=old["read"],
        products=gate,
    )


def rank(cells, ids):
    def floor(k, metric):
        return min(cells[l][k][metric] for l in FLAGS)

    def sortkey(k):
        g = [cells[l][k]["gain"] for l in FLAGS]
        return -min(g), -max(g), cells["D"][k]["counts"]["peak"], k

    order = sorted(ids, key=sortkey)
    leaders = {}
    for k in order:
        if floor(k, "gain") > 0 and floor(k, "total") > 0:
            leaders.setdefault(cells["D"][k]["plan"]["strategy"], k)
    choices = list(leaders.values())
    assert len(choices) >= 2
    take = choices[:2]
    if (
        len(choices) >= 3
        and floor(choices[2], "gain") >= 0.85 * floor(choices[0], "gain")
        and floor(choices[2], "high") > 0
    ):
        take.append(choices[2])
    return dict(ranked=order, leaders=leaders, picked=take)


def table(cells, order):
    s = io.StringIO()
    w = csv.writer(s, delimiter="\t", lineterminator="\n")
    w.writerow(
        "id strategy edits pairs tape heads vectors products peak free_D free_J CPU_added_D CPU_added_J D J high_D high_J total_D total_J stress_D stress_J description".split()
    )
    for k in order:
        d = cells["D"][k]
        q = d["counts"]
        row = [
            k,
            d["plan"]["strategy"],
            q["taken"],
            q["pairs"],
            q["tape"],
            q["heads"],
            q["seed_vectors"],
            q["products"],
            q["peak"],
        ]
        for name in ("free", "cpu", "gain", "high", "total", "stress"):
            for l in FLAGS:
                cell = cells[l][k]
                x = (
                    cell["charge"]["free_ms"]
                    if name == "free"
                    else cell["charge"]["cost"]["added"]
                    if name == "cpu"
                    else cell[name]
                )
                row.append(f"{x:.8f}")
        w.writerow([*row, d["plan"]["note"]])
    return s.getvalue()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", choices=("train", "held", "c07", "c06"), default="train")
    a = p.parse_args()
    forms = rules()
    by_id = {q.key: q for q in forms}
    if a.split == "train":
        selected = list(by_id)
    else:
        selected = json.loads((ROOT / "choice.json").read_bytes())["picked"]
    cells = {l: {k: quote(a.split, l, by_id[k]) for k in selected} for l in FLAGS}

    def save(file, data):
        (ROOT / file).write_text(json.dumps(data, sort_keys=True, indent=1) + "\n")

    if a.split == "train":
        order = rank(cells, selected)
        selected = order["ranked"]
        save("choice.json", order)
        print(order["leaders"], order["picked"])
    save(a.split + ".json", cells)
    sheet = table(cells, selected)
    (ROOT / (a.split + ".tsv")).write_text(sheet)
    for line in sheet.splitlines()[:5]:
        print(line[:193])


if __name__ == "__main__":
    main()
