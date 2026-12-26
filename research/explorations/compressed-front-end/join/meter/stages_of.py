"""Counts by stage from a Callgrind file of dumps, one dump a mark, each named after the stage that ended.

usage: stages_of.py FILE KEY
"""
import re
import sys

text = open(sys.argv[1], errors="replace").read()
names = re.search(r"^events: (.*)$", text, re.M)[1].split()
WANT = "Ir Dr Dw I1mr D1mr D1mw DLmr DLmw Bc Bcm Bi Bim".split()
stages, on = {}, False
# A dump's lines are its trigger, `summary` and `totals`. The summary is what was counted. The totals are what was given to functions, where
# this Valgrind takes the lanes of a masked store for instructions.
found = re.findall(r"^(desc: Trigger|summary|totals): (.*)$", text, re.M)
assert [x[0] for x in found] == ["desc: Trigger", "summary", "totals"] * (len(found) // 3)
for (_, trigger), (_, totals) in zip(found[::3], found[1::3]):
    stage = trigger.removeprefix("Client Request: ")
    v = dict(zip(names, map(int, totals.split())))
    if stage == "begin":
        assert not stages
        on = True
    elif stage == "end":
        on = False
    elif on:
        s = stages.setdefault(stage, dict.fromkeys(WANT, 0))
        for k in WANT:
            s[k] += v.get(k, 0)
assert stages and not on, "no counted range"
for stage, s in stages.items():
    print(sys.argv[2], stage, *(s[k] for k in WANT), sep="\t")
