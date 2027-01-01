#!/usr/bin/env python3
"""price.py WHOLE.json: the 0.5.42 i9 whole-output account (ten threads, Wikidata x4) applied to work removal.
WHOLE.json is research/composition-probes/c4-whole-service/data/whole.json on research/c4-whole-service-0542 at 880a799eab.
Wall = core ms / 10 x 0.8359, the planner's overlap convention, which C4 also uses."""
import json
import sys

w = json.load(open(sys.argv[1]))
s, wall = w["stages"], w["wall_ms"]
OVER, GB = 0.8359, 838_800_784
user = lambda k: s[k]["cpu_ms"] - s[k]["kernel_ms"]
ms = lambda core: core / 10 * OVER


def row(name, core):
    print(f"{name:66} {core:7.1f} {ms(core):6.2f} {100 * ms(core) / wall:5.1f}% {GB / (wall - ms(core)) / 1e6:5.2f}")


print(f"wall {wall:.2f} ms, {w['cpu_ms']:.1f} core ms; 5% of wall needs {wall * .05 / OVER * 10:.1f} core ms")
print(f"{'if it were free':66} core ms wall ms  share  GB/s")
row("rank front and pass 1, user", user("rank_front") + user("pass1"))
row("induction, user", user("induction"))
row("wiring, user", user("wiring"))
row("  literal bands only, by rows (81.6%)", user("wiring") * .816)
row("chase, user", user("chase_or_walk"))
row("spelling, user", user("spelling"))
row("CRC and RLE1, user", user("crc") + user("rle1"))
fault = s["chase_or_walk"]["kernel_ms"] + s["spelling"]["kernel_ms"]
row("kernel time in chase and spelling", fault)
pages = GB / 4096
print(f"\n{pages:.0f} output pages: {fault / pages * 1e6:.0f} ns of that kernel time a page")
print("2 MiB pages: zeroing stays, the trap does not; spelling may find the zeroed lines gone from L2/L3")
for bw in (6, 8, 12, 20):
    for miss in (0, 3, 6):
        left = GB / bw / 1e6 + GB / 64 * miss / 1e6
        row(f"  zeroing at {bw} GB/s a core, {miss} ns more a 64-byte line later", fault - left)
