"""18:25Z helpers: permutation of a band dict, single-cycle test, Veech endpoint classes with zero orders, reducedness."""

import sys, collections
import os

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rauzy_lane_packet_check import Band, moves, step, landing, footprint


def perm_of(bands):
    n = sum(b.width for b in bands.values())
    p = [None] * n
    for b in bands.values():
        for j in range(b.width):
            p[b.top + j] = b.bottom + j
    return p


def single_cycle(p):
    x = 0
    c = 1
    while p[x] != 0:
        x = p[x]
        c += 1
    return c == len(p)


def tau_classes(bands):
    top = sorted(bands, key=lambda i: bands[i].top)
    bot = sorted(bands, key=lambda i: bands[i].bottom)
    d = len(top)
    idx = {b: i + 1 for i, b in enumerate(top)}
    p = {0: 0, d + 1: d + 1}
    for j, b in enumerate(bot):
        p[idx[b]] = j + 1
    pinv = {v: k for k, v in p.items()}
    tau = {i: pinv[p[i] + 1] - 1 for i in range(0, d + 1)}
    seen = set()
    classes = []
    for i in range(d + 1):
        if i in seen:
            continue
        c = []
        x = i
        while x not in seen:
            seen.add(x)
            c.append(x)
            x = tau[x]
        classes.append(c)
    orders = [len(c) - 1 - (0 in c) - (d in c) for c in classes]
    return classes, orders


def reduced(bands):
    top = sorted(bands, key=lambda i: bands[i].top)
    bot = sorted(bands, key=lambda i: bands[i].bottom)
    A = {(top[i], top[i + 1]) for i in range(len(top) - 1)}
    B = {(bot[i], bot[i + 1]) for i in range(len(bot) - 1)}
    return not (A & B)
