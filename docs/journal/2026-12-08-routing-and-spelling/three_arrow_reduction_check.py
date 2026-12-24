"""18:25Z: ChatGPT's three-arrow reduction (each band I_i -> J_i replaced by A_i: I_i -> K_i, B_i: K_i -> H_i, C_i: H_i -> J_i,
with K_1, H_1, ..., K_d, H_d appended) on all small single-cycle columns: single cycle, reduced, every endpoint class of
positive order, zero-payment verdict of the global free closure preserved."""

import sys
import os

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from exchange_strata import *
from rauzy_pieces import single_cycle_columns
from wake_rule_check import closure_global


def three_arrow(b):
    top = sorted(b, key=lambda i: b[i].top)
    n = sum(x.width for x in b.values())
    nb = {}
    pos = n
    for i in top:
        x = b[i]
        K = pos
        H = pos + x.width
        pos += 2 * x.width
        nb[("A", i)] = Band(x.top, K, x.width)
        nb[("B", i)] = Band(K, H, x.width)
        nb[("C", i)] = Band(H, x.bottom, x.width)
    return nb


tot = cyc = red = pos_ok = verdict = 0
had_regular = 0
for col, b in single_cycle_columns(((2, 12), (3, 8), (4, 7))):
    if len(b) < 2:
        continue
    nb = three_arrow(b)
    tot += 1
    cyc += single_cycle(perm_of(nb))
    red += reduced(nb)
    _, orders = tau_classes(nb)
    pos_ok += all(o > 0 for o in orders)
    _, o0 = tau_classes(b)
    had_regular += any(o == 0 for o in o0)
    g = dict(b)
    closure_global(g)
    h = dict(nb)
    closure_global(h)
    verdict += (len(g) == 1) == (len(h) == 1)
print(
    f"{tot} columns (of which {had_regular} have a regular marked point): three-arrow image is a single cycle in {cyc}, reduced in {red}, all endpoint classes of positive order in {pos_ok}; zero-payment verdict preserved in {verdict}"
)
