#!/usr/bin/env python3
"""Proof and checker for the AT-1 elementary-step comparison.

Run from selective_phi with Python 3 and assertions enabled. All constructor
inputs are ordered pairs [integer symbol, positive width] for a primitive
column, and a primary rank. Use 'query' for one JSON input on stdin,
'suite' for aggregate TSV, 'rows' for detailed TSV and 'families' for
structured examples. Oracle expansion is confined to the test code.
"""

import argparse
from collections import Counter
from itertools import product
import json
from math import prod
import sys

from selective_phi import charts, runs
from phi_paths import paths, place
from port_groups import paths as grouped
from regroup import paths as regroup


def closed(records):
    """Unmarked right-end contraction. Include the final unit closure."""
    n, strips = charts(records)
    top = list(range(len(strips)))
    bot = sorted(top, key=lambda i: strips[i][1])
    widths = [band[2] for band in strips]
    total = broad = strict = gstrict = phases = vanishing = 0
    last = None
    while len(top) > 1:
        x, y = top[-1], bot[-1]
        assert x != y
        a, d = widths[x], widths[y]
        v = min(a, d)
        total += v
        broad += v > 1
        if a == d:
            top.pop()
            bot.pop()
            top[top.index(y)] = x
            last = None
            continue
        winner, loser, active = (x, y, bot) if a > d else (y, x, top)
        strict += 1
        if last != winner:
            phases += 1
            vanishing += widths[winner] == 2 and v == 1
        last = winner
        widths[winner] -= v
        gstrict += (v > 1) + (widths[winner] > 1)
        removed = active.pop()
        assert removed == loser
        active.insert(active.index(winner) + 1, loser)
    assert total + 1 == n and widths[top[0]] == 1
    return dict(
        F=len(strips) + strict,
        K=strict,
        M=broad,
        full_phases=phases,
        dropped=vanishing,
        predicted_strict=gstrict,
    )


def model(records, primary, selected=None):
    """Return the full result with all mark offsets, and matched counts."""
    r = len(records)
    n = sum(w for _, w in records)
    cert, owner, cost = paths(records, primary, selected)
    cert2, owner2, packed = grouped(records, primary, selected)
    assert (cert, owner) == (cert2, owner2)
    cert3, owner3, dyn = regroup(records, primary, selected)
    assert (cert, owner) == (cert3, owner3)

    # Confirm scalar completion order after the initial unit intersection.
    def completed(out):
        return [h for h, rec in out.items() if rec[0] > 1]

    assert completed(cert) == completed(cert2) == completed(cert3)
    t = closed(records)
    b, s = cost["b"], cost["s"]
    C = cost["ties"] + cost["strict"]
    assert sum(c for c, e, j in cert.values()) == n
    assert cost["ties"] == b + s
    assert cost["strict"] == t["predicted_strict"]
    assert cost["strict"] == dyn["inner"] + dyn["port_losses"]
    assert C - dyn["actions"] == (
        dyn["port_losses"] - dyn["port_steps"] + s - dyn["z"] + dyn["revisits"]
    )
    assert C == t["K"] + s + t["M"] == packed["scalar"]
    assert cost["phases"] == t["full_phases"] - t["dropped"]
    assert 2 ** cost["phases"] <= prod(w - 1 for _, w in records if w > 1)
    assert packed["steps"] == b + packed["z"] + packed["K_i"]
    assert packed["distinct"] <= packed["steps"] <= C
    return (
        cert,
        owner,
        dict(
            n=n,
            r=r,
            b=b,
            s=s,
            K=t["K"],
            M=t["M"],
            F=t["F"],
            G=C,
            PF=t["full_phases"],
            PG=cost["phases"],
            z=packed["z"],
            Ki=packed["K_i"],
            B=packed["steps"],
            D=packed["distinct"],
            A=dyn["actions"],
            merges=dyn["merges"],
            splits=dyn["splits"],
            P=dyn["port_losses"],
            J=dyn["port_steps"],
            Z=dyn["z"],
            R=dyn["revisits"],
        ),
    )


def solve(records, primary, selected=None, threshold=None):
    """Public placement contract. No SA, ISA or full psi input or oracle."""
    assert records and all(w > 0 for x, w in records)
    assert all(a[0] != b[0] for a, b in zip(records, records[1:]))
    assert 0 <= primary < sum(w for _, w in records)
    assert selected is None or threshold is None
    keep = None if selected is None else set(selected)
    cert, owner, counts = model(records, primary, keep)
    if keep is None:
        keep = {h for h, (c, e, j) in cert.items() if h and c >= (threshold or 1)}
    assert keep <= set(cert) - {0}
    q, p = place(cert, owner, primary, keep)
    output = []
    for h in sorted(keep):
        c, e, nxt = cert[h]
        root, off = owner[h - 1]
        output.append(
            dict(
                head=h,
                length=c,
                terminal=e,
                next_head=nxt,
                source_head=root,
                source_offset=off,
                destination=q[h],
                source=p[h],
                signed_shift=p[h] - q[h],
                delta=(p[h] - q[h]) % counts["n"],
            )
        )
    return dict(
        primary_owner=owner[primary],
        answers=output,
        counts=counts,
        ranking_hops=len(keep),
        splices=len(cert) - len(keep) if keep else 0,
    )


def oracle_setup(col):
    """Independent full walk, used solely in the checker."""
    n = len(col)
    psi = sorted(range(n), key=col.__getitem__)
    at, sa = 0, {}
    for t in range(n):
        if at in sa:
            return None
        sa[at] = t
        at = psi[at]
    assert at == 0
    H = {0} | {i for i in range(1, n) if col[i] != col[i - 1]}
    owner, cert = {}, {}
    for h in H:
        i, c = h, 0
        while True:
            owner[i] = (h, c)
            e, c, i = i, c + 1, psi[i]
            if i in H:
                break
        cert[h] = c, e, i
    assert len(owner) == n
    return sa, owner, cert


def check(col, all_primary=False, rho=0):
    data = oracle_setup(col)
    if data is None:
        return
    n, rec = len(col), runs(col)
    sa, full_owner, full_cert = data
    for p in range(n) if all_primary else [rho]:
        cert, owner, counts = model(rec, p)
        assert cert == full_cert
        assert set(owner) == {(h - 1) % n for h in cert} | {p}
        assert all(full_owner[x] == t for x, t in owner.items())
        for keep in (set(cert) - {0}, {h for h, t in cert.items() if h and t[0] >= 3}):
            q, src = place(cert, owner, p, keep)
            assert set(q) == set(src) == keep
            assert all(
                q[h] == (sa[h] - sa[p]) % n and src[h] == (sa[h - 1] - sa[p]) % n for h in keep
            )
        yield p, counts


def exhaustive(rows):
    header = True
    for sig, limit in ((2, 14), (3, 9)):
        for n in range(1, limit + 1):
            totals = Counter()
            words = columns = 0
            for col in product(range(sig), repeat=n):
                for primary, counts in check(col, True):
                    if header:
                        keys = list(counts)
                        print(
                            *(
                                ["alphabet", "column", "rho"]
                                if rows
                                else ["alphabet", "length", "columns", "words"]
                            ),
                            *keys,
                            sep="\t",
                        )
                        header = False
                    columns += primary == 0
                    words += 1
                    totals.update(counts)
                    if rows:
                        print(sig, "".join(map(str, col)), primary, *counts.values(), sep="\t")
            if not rows:
                print(sig, n, columns, words, *(totals[k] for k in keys), sep="\t")


def debruijn(q, order):
    a, word = [0] * (q * order + 1), []

    def visit(t, p):
        if t > order:
            if order % p == 0:
                word.extend(a[1 : p + 1])
            return
        a[t] = a[t - p]
        visit(t + 1, p)
        for j in range(a[t - p] + 1, q):
            a[t] = j
            visit(t + 1, t)

    visit(1, 1)
    assert len(word) == q**order
    return word


def bwt(t):
    # Oracle generator for the named words only. Cyclic prefix doubling.
    n = len(t)
    keys, d = t[:], 1
    while d < n:
        pairs = [(keys[i], keys[(i + d) % n]) for i in range(n)]
        rank = {p: i for i, p in enumerate(sorted(set(pairs)))}
        keys = [rank[p] for p in pairs]
        d *= 2
    assert len(set(keys)) == n
    sa = sorted(range(n), key=keys.__getitem__)
    return [t[i - 1] for i in sa], keys[0]


def families():
    for t in ["abcabcxabcabcy", "0001100111"]:
        yield t, *bwt(list(t))
    a, b = 1, 2
    for j in range(17):
        yield "rot_%d_%d" % (a, b), [1] * a + [0] * b, 0
        a, b = b, a + b
    for q, bound in ((2, 12), (3, 7)):
        for d in range(1, bound + 1):
            yield "debruijn_%d_%d" % (q, d), *bwt(debruijn(q, d))
    for k in [2, 4, 8, 16, 32]:
        for L in [2, 8, 16, 64, 128]:
            t = [x for j in range(1, k + 1) for x in [0] * L + [j]]
            yield "unique_%d_%d" % (k, L), *bwt(t)
            if L >= k + 2:
                t = [x for j in range(1, k + 1) for x in [0] * L + [1] * j]
                yield "binary_%d_%d" % (k, L), *bwt(t)
    for k in (2, 4, 8, 16, 32, 64):
        col = [k + i for i in range(1, k + 1) for j in range(2 * k + 1)]
        col += [k] + [i for i in range(k) for j in range(2)]
        yield "separated_%d" % k, col, 0
    for k in (2, 3, 4, 8, 16, 32, 64, 128):
        col = [c for i in range(k, 0, -1) for c in [1] * (3 * i - (i == k)) + [0] * 3]
        yield "binary_stair_%d" % k, col, 0
    for a in (16, 64, 256, 1024):
        yield "unit_%d" % a, [1] + [0] * (a - 1), 0


def structured():
    for i, (name, col, rho) in enumerate(families()):
        ((_, counts),) = check(col, rho=rho)
        if name.startswith("unique_"):
            _, k, L = name.split("_")
            assert [counts[h] for h in "GBDA"] == [int(k) * (int(L) + 1) - 1, int(L) + 2, 4, 3]
        if name.startswith("binary_stair_"):
            k = int(name.split("_")[-1])
            assert counts["K"] == k * (k + 3) // 2 and counts["M"] == k * (k + 1) // 2
            assert all(counts[h] == k * (k + 3) for h in "GBDA")
        elif name.startswith("binary_"):
            k = int(name.split("_")[1])
            if k >= 4:
                assert counts["D"] == k * (k + 1) // 2 + 2
                assert counts["A"] == 2 * k
        if name.startswith("separated_"):
            k = int(name.split("_")[1])
            assert all(counts[h] == 2 * k * (k + 1) for h in "GBDA")
        if i == 0:
            print("case", *counts, sep="\t")
        print(name, *counts.values(), sep="\t")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["query", "suite", "rows", "families"])
    parser.add_argument(
        "--verify",
        action="store_true",
        help="query only: verify after construction by an explicit oracle walk",
    )
    args = parser.parse_args()
    mode = args.mode
    if mode == "query":
        query = json.load(sys.stdin)
        ans = solve(**query)
        if args.verify:
            col = [ch for ch, w in query["records"] for _ in range(w)]
            sa, loc, a = oracle_setup(col)
            origin = sa[query["primary"]]
            assert ans["primary_owner"] == loc[query["primary"]]
            for row in ans["answers"]:
                h = row["head"]
                assert a[h] == (row["length"], row["terminal"], row["next_head"])
                assert loc[h - 1] == (row["source_head"], row["source_offset"])
                assert row["source"] == (sa[h - 1] - origin) % len(col)
                assert row["destination"] == (sa[h] - origin) % len(col)
            ans["verified"] = True
        print(json.dumps(ans, indent=2))
    elif mode == "families":
        structured()
    else:
        exhaustive(mode == "rows")
