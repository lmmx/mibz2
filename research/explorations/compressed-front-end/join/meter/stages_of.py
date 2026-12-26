"""Counts by stage from a Callgrind file of dumps, one dump a mark, each named after the stage that ended.

usage: stages_of.py FILE KEY
"""
import re
import sys

text = open(sys.argv[1], errors="replace").read()
names = re.search(r"^events: (.*)$", text, re.M)[1].split()
WANT = "Ir Dr Dw I1mr D1mr D1mw DLmr DLmw Bc Bcm Bi Bim".split()
stages, on = {}, False
# (the trigger's line comes before the totals of the same dump)
found = re.findall(r"^(?:desc: Trigger|totals): (.*)$", text, re.M)
assert len(found) % 2 == 0
for trigger, totals in zip(found[::2], found[1::2]):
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
