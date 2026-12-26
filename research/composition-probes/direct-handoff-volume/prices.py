#!/usr/bin/env python3
"""Paper screen only. Import the shared provisional prices and composition rule."""
import csv
import sys
from pathlib import Path

sys.dont_write_bytecode = True
root = Path(__file__).resolve().parents[3]
cost_map = root / "research" / "cost-map"
sys.path.insert(0, str(cost_map))
from plan import COMPOSITION_OVERLAP_ALPHA, CostPlanner, apply_composition_overlap

wall = 125.7675
p = CostPlanner(release="0.5.35")
with (cost_map / "results" / "block-costs.tsv").open() as f:
    blocks = list(csv.DictReader(f, delimiter="\t"))
full = [r for r in blocks if int(r["is_open"])]
other = [r for r in blocks if not int(r["is_open"])]
assert (len(full), len(other)) == (233, 198)
print("Historical counts for pricing, x4")
for col in ["m", "bands", "strips", "huff_syms", "out_bytes", "num_pages", "rle1_runs"]:
    a, b = (4*sum(int(r[col]) for r in part) for part in (full, other))
    print(col, "Open", a, "other", b)
    if col in p.c4:
        assert a == p.c4[col]

table = p._base_stage_table("10t_direct")
old = p._historical_stage_table("10t_direct")
plain = p._base_stage_table("10t_par_fused")


def ms(t, stage):
    return p.c4[t[stage]["unit_key"]] * t[stage]["ns"] / 1e6 / 10


wire = ms(table, "wiring")
wire_old = ms(old, "wiring")
plain_wire = ms(plain, "wiring")
bands = int(p.c4["bands"])
aa = 41886*4  # EW_V4 census, pending verification on current code
b = 932
print(f"wire projected {wire:.4f} historical {wire_old:.4f} plain-proxy {plain_wire:.4f}")
print(f"per-band allocation {bands*p.band_ns/1e7:.4f}")
print("MHz", p.ghz_10t*1000, "overlap", COMPOSITION_OVERLAP_ALPHA)
scan = ms(table, "magic_scan") * 0.39
print(f"scan projected {scan:.4f}")
# Conversion to equivalent ten-worker wall ms, before overlap.
# Search price includes previous-band and loop overhead by charging six ns a probe.
s_charge = (400*b*6 + aa*6 + 256*b*2) / 1e7 + 0.025
f = 232/233
print(f"S charge {s_charge:.4f} wire break-even {wire - s_charge / f:.4f}")
# key, ceiling, practical gross, extra, what is paid and why.
rows = [
    ("S", wire_old, (wire - plain_wire)*f, s_charge,
     "Read ordered band endpoints sparsely after the plain writer. Pay probes and exact AA list."),
    ("L", wire_old, (wire - plain_wire)*f + .10, .64,
     "No AA list. Query while editing. Pay two ordered searches, suffix case and direct-band decoding."),
    ("Q", wire_old, (wire - plain_wire)*f, .88,
     "Find diagonal cuts in compact queues. Pay chunk links, high-bit cuts and a band search."),
    ("R", wire_old, (wire - plain_wire)*f, 2.32,
     "Plain wire then exhaustive endpoint replay. Pay seven ns per band plus loop setup."),
    ("A", 1.55, .92, 1.45,
     "Give each byte a rank directory at the front. Pay at least two cache-line streams and checks."),
    ("T", 1.50, .69, .14,
     "Reuse the discovery team through the first epoch. Pay handover, wakeup, and changed-width exits."),
    ("D", .99, .48, .01,
     "Read target and quota once on direct admission. Pay original predicates and overrides."),
    ("E", scan, .54, .83,
     "Seed chains from a few magics. Pay multiple cursors, lost order and uncertain budget."),
    ("G", 1.80, .61, .82,
     "Interleave incremental stripe scans with blocks. Pay stripe publication and changing capacity."),
    ("H", .11, .030, .018,
     "Fuse header sniff with budgeting. Pay one stream-start flag per candidate."),
    ("F", .10, .025, .019,
     "Use confirmed magic while validating the chain. Pay equality and end-marker fallback."),
    ("K", .035, .010, .008,
     "Pass kernel dispatch from caller through setup. Pay extra argument and branch."),
    ("B", .45, .14, .10,
     "Combine job return and fetch under one lock. Pay a longer guard and cancellation checks."),
    ("N", .41, .07, .09,
     "Count sleepers to avoid broadcasts. Pay counter updates and wake discipline."),
    ("I", .25, .07, .06,
     "Claim adjacent tiny jobs together. Pay classification, dynamic splitting and prefix accounting."),
    ("Z", 1.25, .40, .41,
     "Balance the last window by compressed length. Pay sorting and head-of-line delay."),
    ("J", 1.25, .48, .85,
     "Split only the last finish. Pay segment lengths, CRC joins and one more dispatch."),
    ("U", 2.00, .51, .62,
     "Prefer original planner for a ready finish without waiting. Pay queue search and lost flexibility."),
    ("P", .40, .12, .08,
     "Replace full pending array by a ring. Pay wrap, slot identity and extra indexing."),
    ("V", 1.30, .28, .33,
     "Recycle buffers by previous writer. Pay owner tracking and displacement of fresher buffers."),
    ("M", 3.15, 1.10, 1.32,
     "Limit simultaneous fresh writers. Pay throttling, queue debt and extra live programs."),
    ("Y", 2.50, .32, .66,
     "Dephase planner and finisher bursts by active counts. Pay feedback and delayed reuse."),
    ("X", .32, .08, .34,
     "Give one worker the boundary page of adjacent chunks. Pay staging and ordering."),
    ("C", .81, .22, .18,
     "Replace the strip copy by exchanging backing vectors. Pay retained capacity and rebuild on refusal."),
    ("O", 1.25, .30, .58,
     "Move large dictionaries on a separate ready queue. Pay classification, waiting and cache pressure."),
    ("W", .60, .18, .26,
     "Inline tiny literal bytes in the pending record. Pay larger records and variable fallback."),
    ("Y2", .21, .04, .13,
     "Replace shrink with a tighter reservation. Pay estimates and growth on underestimation."),
    ("B2", .19, .06, .15,
     "Piggyback combined CRC on prefix assignment. Pay serial work under the shared lock."),
]
print("ms at ten workers. Standalone net is gross less extra. Adj applies composition discount.")
print("id  ceiling   gross   extra     net     adj   T(adj)  explanation")
for key, ceiling, gross, charge, why in rows:
    assert charge >= 0 and ceiling >= gross >= 0
    net = gross - charge
    adj, _ = apply_composition_overlap(wall, wall - net)
    print(f"{key:2s} {ceiling:8.3f} {gross:7.3f} {charge:7.3f} {net:7.3f} "
          f"{wall-adj:7.3f} {adj:8.3f}  {why}")
assert len({r[0] for r in rows}) == len(rows)
print("rows", len(rows))
for price in [wire, wire_old]:
    for factor in [.65, .75, .90, 1]:
        saving = (price - price*factor)*f - s_charge
        adjusted, _ = apply_composition_overlap(wall, wall-saving)
        print(f"S sensitivity base={price:.4f} ratio={factor:.2f} net={saving:.4f} adjusted={wall-adjusted:.4f}")
