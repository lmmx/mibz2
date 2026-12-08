#!/usr/bin/env python3
"""Independent integer audit of the frozen multi-interval census; no timings."""
import csv
import hashlib
from pathlib import Path
from statistics import median

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "research/permutation-product-probes/return-bands-multi-interval"
PRIOR = ROOT / "research/permutation-product-probes/return-bands-sparse-limits"


def rows(path):
    with path.open() as stream:
        return [
            {key: (int(value) if value.isdecimal() else value) for key, value in row.items()}
            for row in csv.DictReader(stream, delimiter="\t")
        ]


def totals(group):
    result = {key: sum(row[key] for row in group) for key in group[0] if key != "family"}
    result["tot4"] = 16 * result["b_bal"] + result["dict_bytes"] + 4 * (result["distinct_words"] + len(group))
    result["tot8"] = 16 * result["b_bal"] + result["dict_bytes"] + 8 * result["distinct_words"]
    result["edge8"] = 4 * result["m"] + result["dict_bytes"] + 8 * result["distinct_words"]
    result["median4"] = median(
        (16 * row["b_bal"] + row["dict_bytes"] + 4 * (row["distinct_words"] + 1)) / 1024
        for row in group
    )
    return result


data = rows(SOURCE / "data/census.tsv")
assert len(data) == 431 * 12
assert len({(r["block"], r["family"]) for r in data}) == len(data)
families = sorted({r["family"] for r in data})
assert len(families) == 12
for row in data:
    assert row["b0"] == row["a"] + row["d_reach"] + row["e_reach"]
    assert row["a"] <= row["k_used"] + 2
    assert row["e_reach"] <= 2 * row["a"]
    assert row["c_max_fin"] <= 4 and row["ff_max"] <= 4
    assert 0 <= row["s_fin"] <= row["s0"] <= row["b0"] - row["a"]
    assert row["splits"] <= max(0, row["s0"] // 2 - 1)
    assert row["b_bal"] == row["b0"] + row["splits"]
    assert row["visits"] == row["m"]
    assert row["dict_bytes"] == row["one_use_dict_bytes"] + row["reused_dict_bytes"]
    assert row["one_use_visits"] == row["one_use_words"]
    assert row["lit_visits"] + row["one_use_dict_bytes"] <= row["n"]
    if row["family"].startswith("t3_1g"):
        assert row["k23_steps"] == row["u1_inc"] == row["dict_inc"] == 0

prior = {(r["block"], r["family"]): r for r in rows(PRIOR / "data/census.tsv") if r["d"] == 2}
controls = [r for r in data if r["family"] in ("top_2gram", "top_3gram")]
keys = ("n", "r", "primary", "held_out", "m", "a", "d_reach", "e_reach", "b0", "b_bal", "dict_bytes", "distinct_words", "one_use_dict_bytes", "visits", "ff_steps")
for row in controls:
    old = prior[row["block"], row["family"]]
    assert all(row[key] == old[key] for key in keys), (row["block"], row["family"])
print(f"Rows: {len(data)}; invariant failures: 0; continuity controls: {len(controls)}/862")
print(f"One-gram greedy steps across all rows: {sum(r['k1_steps'] for r in data)}")
print(f"Pure one-gram steps: {sum(r['k1_steps'] for r in data if r['family'].startswith('t3_1g'))}")
print(f"Mixed one-gram steps: {sum(r['k1_steps'] for r in data if not r['family'].startswith('t3_1g'))}")
for row in data:
    if row["u1_inc"] or row["dict_inc"]:
        print(f"Increase row: block={row['block']} family={row['family']} U1={row['u1_inc']} dict={row['dict_inc']}")

for population, count in (("primary", 233), ("held_out", 116)):
    groups = {family: [r for r in data if r[population] and r["family"] == family] for family in families}
    assert all(len(group) == count for group in groups.values())
    sums = {family: totals(group) for family, group in groups.items()}
    control = sums["top_3gram"]
    print(f"\n{population}: {count} blocks, n={control['n']}, r={control['r']}")
    for family, value in sums.items():
        if family.startswith("top_"):
            continue
        maximum = int(family.rsplit("k", 1)[1])
        gates = (
            value["visits"] / value["n"] <= 0.055,
            value["one_use_dict_bytes"] / value["n"] <= 0.10 and value["one_use_visits"] / value["visits"] <= 0.06,
            value["b_bal"] / value["r"] <= 0.20 and value["ff_steps"] / value["visits"] <= 1.2,
            value["tot4"] < control["tot4"] and value["tot8"] < control["tot8"],
            all(r["a"] <= maximum + 2 for r in groups[family]),
        )
        print(f"{family}: fail={[i + 1 for i, passed in enumerate(gates) if not passed]} U1/n={100 * value['one_use_dict_bytes'] / value['n']:.3f}% one-use/vis={100 * value['one_use_visits'] / value['visits']:.3f}% tot4={value['tot4']} tot8={value['tot8']} edge8={value['edge8']} median4={value['median4']:.3f}KiB")
        assert not all(gates)
    if population == "held_out":
        for maximum in (8, 16):
            fixed = sums[f"frozen_mix_l32_k{maximum}"]
            adaptive = sums[f"t3_mix_l32_k{maximum}"]
            ratio = (control["one_use_dict_bytes"] - fixed["one_use_dict_bytes"]) / (control["one_use_dict_bytes"] - adaptive["one_use_dict_bytes"])
            assert ratio < 0.80
            print(f"Frozen k={maximum} U1-reduction transfer: {100 * ratio:.6f}%")

print("\nSource digests:")
for name in ("registration.md", "data/census.tsv", "data/finite_check.txt", "data/frozen_vocab.txt"):
    print(hashlib.sha256((SOURCE / name).read_bytes()).hexdigest(), name)
