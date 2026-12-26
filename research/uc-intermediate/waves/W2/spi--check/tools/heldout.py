"""spi--check held-out net (run only after out/FROZEN-forecast.txt): the FROZEN per-unit prices (out/FROZEN-price-train.json)
applied to HELD counts. x1 HELD = ord 117..232 (116 blocks), distinct HELD = ord % 50 == 25 (59 blocks).
Scale: x1-equivalent = HELD total x (26,567,581 / sum of HELD m), the same m-based scale as TRAIN (2.0371).
Removed is proportional to m (per-visit prices) and so stays 110.42 x1 by construction; the consumer is scaled by V
(23.57 x V_held_x1 / V_train_x1); the constructor terms by r, events, words and pieces.
usage: python3 tools/heldout.py
"""
import csv
import json

C = "/home/user/mibz2/research/uc-intermediate/waves/W2/spi--check"
F = json.load(open(f"{C}/out/FROZEN-price-train.json"))
X1_M = 26_567_581
cen = {}
for s, f in (("x1", "base-x1-all.tsv"), ("distinct", "base-distinct-all.tsv")):
    for r in csv.DictReader(open(f"/home/user/mibz2/research/uc-intermediate/census/out/{f}"), delimiter="\t"):
        cen[(s, int(r["id"]))] = r
TR = [json.loads(l) for l in open(f"{C}/out/exact/fk0-x1-train-chk.jsonl")]
V_tr_x1 = sum(d["V"] for d in TR) * 26_567_581 / 13_042_101
mc, dc = F["merge"][0], F["dfs"][0]
DV = json.load(open(f"{C}/out/price-train.json"))            # DEV-split prices (design data, computed before HELD)
dev_mc, dev_dc = DV["dev_merge_ns"], DV["dev_dfs_ns"]
CON = F["constructor"]
small = CON["front: row-order run list + per-byte run records replacing the OutQ16 push (inventor estimate, accepted)"][0] + \
    CON["roots + chunk copy (E1 Ir/4)"][0]
lines = []
for sset in ("x1", "distinct"):
    R = [json.loads(l) for l in open(f"{C}/out/exact/xport-{sset}-held-chk.jsonl")]
    if sset == "x1":
        assert all(d["id"] >= 117 for d in R)
    else:
        assert all(d["id"] % 50 == 25 for d in R)
    S = {k: sum(d[k] for d in R) for k in ("r", "events", "V", "pieces", "words", "lambda")}
    m = sum(int(cen[(sset, d["id"])]["m"]) for d in R)
    sc = X1_M / m
    pm, pd = (mc, dc) if sset == "x1" else (dev_mc, dev_dc)
    con = (S["r"] * sc * pm + S["events"] * sc * pd) / 1e6 + small + S["words"] * sc * (1.0 + 12.8 / 4 * 0.2048 + 0.4) / 1e6 + \
        S["pieces"] * sc * 0.665 / 1e6
    cons = 23.57 * S["V"] * sc / V_tr_x1
    rem = 110.42
    net1 = rem - cons - con
    net13 = rem - 1.3 * (cons + con)
    gd = 0.232 * S["events"] * sc / 1e6          # fk2 arena guard, out/guard-price.txt (post-freeze safety cost)
    net13g = rem - 1.3 * (cons + con + gd)
    lines.append(f"{sset} HELD ({len(R)} blocks): r/blk {S['r']/len(R):.0f}, events/r {S['events']/S['r']:.4f}, V/m {S['V']/m:.4f}, "
                 f"pieces/blk {S['pieces']/len(R):.0f}, words/blk {S['words']/len(R):.0f}, Lambda KiB/blk {S['lambda']/len(R)/1024:.1f}; "
                 f"x1-eq scale {sc:.4f}: constructor {con:.1f}, consumer {cons:.2f}, removed {rem}; net 1.0x {net1:.1f}, checked (1.3x) {net13:.1f}; "
                 f"with the arena guard ({gd:.2f}): checked {net13g:.1f}"
                 + ("" if sset == "x1" else f"; at DEV E1 prices ({dev_mc:.2f} ns/run, {dev_dc:.2f} ns/event): constructor {con*1e6/X1_M:.2f} ns per Open visit vs the "
                 f"consumer's distinct net of 1.794 (cost map 2.327) ns per Open visit, the most any constructor may spend there"))
print("\n".join(lines))
open(f"{C}/out/heldout.txt", "w").write("\n".join(lines) + "\n")
