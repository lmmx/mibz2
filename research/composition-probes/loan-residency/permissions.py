"""A permission buys the next group on one worker before its prior return."""

import argparse
from pathlib import Path

from cuts import MIB, distances, grouped, inputs, require


def exposure(g, w, flags):
    """Charge the entire possible unreturned set for each next-to-return group."""
    require(len(flags) == max(0, len(g) - w), "permission count")
    return [
        sum(g[j : j + w]) + sum(g[i + w] for i in range(j, min(j + w, len(flags))) if flags[i])
        for j in range(len(g))
    ]


def optimal(g, w, cap):
    """Maximise (number allowed, bits in group order), backwards by w-bit windows."""
    require(w > 0 and min(g) > 0, "costs")
    m = len(g) - w
    padded = g + [0] * (2 * w)
    states = {0: (0, 0)}
    for j in reversed(range(len(g))):
        spare = cap - sum(g[j : j + w])
        if spare < 0:
            return None
        costs = [0]
        for k in reversed(range(w)):
            c = padded[j + w + k]
            costs.extend([v + c for v in costs])
        new = {}
        for bit in (0, 1) if j < m else (0,):
            prefix = bit << (w - 1)
            value = bit << max(0, m - j - 1)
            for suffix, (score, code) in states.items():
                window = prefix | suffix
                if costs[window] <= spare:
                    key = window >> 1
                    candidate = score + bit, value | code
                    if candidate > new.get(key, (-1, 0)):
                        new[key] = candidate
        states = new
    score, bits = max(states.values())
    flags = [(bits >> (m - j - 1)) & 1 for j in range(m)]
    require(sum(flags) == score and max(exposure(g, w, flags)) <= cap, "optimum verification")
    return flags


def rotated(flags, w):
    """Apply the fixed time shift separately on each worker's cyclic sequence."""
    shifted = flags.copy()
    for i in range(w):
        row = flags[i::w]
        k = len(row) // 2
        shifted[i::w] = row[k:] + row[:k]
        require(sum(row) == sum(shifted[i::w]), "worker permissions")
    return shifted


def sweep(blocks, out):
    """Keep actual P groups and static assignment in both schedules."""
    w = 9
    sizes, prices = inputs(blocks)
    ends = grouped(sizes)
    require(len(ends) == 933, "group count")
    print(
        "cost MiB flags kept cut_max_B shifted_max_B shifted_over full_windows primary_keep primary_shift"
    )
    for tag in ("program", "mask", "mask+bits"):
        g = distances(ends, prices[tag], 1)
        for mib in (20, 19, 18):
            cap = mib * MIB
            p = optimal(g, w, cap)
            require(p is not None, "mandatory groups alone exceed budget")
            c = rotated(p, w)
            high = exposure(g, w, c)
            n = len(g) - 2 * w + 1
            over = sum(x > cap for x in high[:n])
            print(
                tag,
                mib,
                len(p),
                sum(p),
                max(exposure(g, w, p)),
                max(high),
                over,
                n,
                sum(p) * 4 >= 3 * len(p),
                10 * over >= n,
            )
            for kind, v in (("chosen", p), ("shifted", c)):
                print(f"{tag}-{mib}-{kind}", w, "@" + "".join(map(str, v)), *ends, file=out)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("blocks", type=Path)
    ap.add_argument("schedules", type=Path)
    args = ap.parse_args()
    with args.schedules.open("w") as out:
        sweep(args.blocks, out)
