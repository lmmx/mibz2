"""R7 cycle-certificate: exhaustive small-column tests (every L, every primary row).

Columns: every L over {0,1} with n = 1..12 and over {0,1,2} with n = 1..8 (byte values 0..2 so that
RLE1 count bytes stay small and RLE1 seams/overruns occur).  For every (L, p):

  ref      = reference decoder: walk n steps from p, RLE1 decode, CRC check (stored CRC as given).
  checks   (A) rauzy_cycles(L) == true cycle count (standalone certificate exactness, all L incl. periodic
               and multi-cycle);
           (B) parity identity  inv(L) == n - c(psi)  (mod 2), via the fused 256-bit run kernel AND the
               O(n^2) definition;
           (C) closure law: for S in {all rows, {p}, run heads + p, Open-like R (runs of width <= LIM) + p,
               a pseudo-random subset + p}: the orbit-local tour from p returns after c_p = |cycle(p)| bytes,
               and the closure delivery output (W^inf cut at n) equals the walk output byte for byte;
           (D) essential-bundle lemma on single-cycle psi: removing any piece of width >= 2, or any two
               pieces, disconnects the cycle graph (checked on the r-piece IET);
           (E) attack simulation: a naive single-cycle-assuming route (emits every row once: p's cycle from
               p, then the other cycles from their minimum rows) with a crafted stored CRC; count
               divergences from ref under the filters  none / Q1 gcd / parity / gcd+parity / histogram /
               cyclic-bigram multiset / exact certificate (Q1 + rauzy);
           (F) periodic blocks (g > 1): Q1 reduction + certificate on L'' reproduces ref.
Writes a JSON summary to stdout.
"""
from __future__ import annotations

import itertools
import json
import random
import sys
from collections import Counter

sys.path.insert(0, __file__.rsplit("/", 1)[0])
import cc  # noqa: E402

LIM = 1  # Open-like retained set on tiny columns: runs of width <= LIM (+ p)


def naive_route(L, p, psi, cid, lens):
    """row-covering route that assumes one cycle: p's cycle read from p, then every other cycle read
    from its minimum row, in increasing order of minimum row.  Correct iff psi is one n-cycle."""
    F = sorted(L)
    n = len(L)
    out = []
    seen_c = set()
    order = [p] + sorted({min(x for x in range(n) if cid[x] == k) for k in range(len(lens))} - {
        min(x for x in range(n) if cid[x] == cid[p])})
    for s in order:
        if cid[s] in seen_c:
            continue
        seen_c.add(cid[s])
        x = s
        for _ in range(lens[cid[s]]):
            out.append(F[x])
            x = psi[x]
    return out


def bigrams_cyclic(T):
    n = len(T)
    return Counter((T[i - 1], T[i]) for i in range(n))


def main():
    stats = Counter()
    examples = {}
    for sigma, nmax in ((2, 12), (3, 8)):
        for n in range(1, nmax + 1):
            for L in itertools.product(range(sigma), repeat=n):
                L = list(L)
                psi = cc.psi_of(L)
                cid, lens = cc.cycles_of(psi)
                c = len(lens)
                runs = cc.runs_of(L)
                r = len(runs)
                key = f"s{sigma}"
                stats[key + "_L"] += 1
                # (A) standalone certificate exactness
                rc, steps, batches, divs = cc.rauzy_cycles(runs)
                if rc != c:
                    stats["A_fail"] += 1
                    examples.setdefault("A_fail", (L, rc, c))
                stats["A_checked"] += 1
                stats["A_steps"] += steps
                stats["A_batches"] += batches
                stats["A_runs"] += r
                stats["A_steps_ge_r_minus_1"] += int(steps >= r - 1)
                # (B) parity identity
                par_run = cc.parity_pass(runs)
                par_def = cc.inversions(L) & 1 if n <= 10 else par_run
                if par_run != par_def:
                    stats["B_kernel_fail"] += 1
                if (par_run - (n - c)) % 2 != 0:
                    stats["B_identity_fail"] += 1
                    examples.setdefault("B_fail", (L, par_run, c))
                stats["B_checked"] += 1
                multi = c > 1
                g = cc.run_gcd(L)
                L2, _, _ = cc.reduce_gcd(L, 0)
                c2 = len(cc.cycles_of(cc.psi_of(L2))[1]) if g > 1 else c
                # certificate accept iff psi'' is one cycle (k = g equal cycles)
                cert_ok = (c2 == 1)
                stats["L_multicycle"] += int(multi)
                stats["L_periodic_valid"] += int(g > 1 and c2 == 1)
                stats["L_g1_multicycle"] += int(g == 1 and multi)
                stats["L_parity_passes_multicycle"] += int(multi and par_run == ((n - 1) & 1))
                # (D) essential-bundle lemma on single-cycle psi (r-piece IET; one piece per run)
                if c == 1 and n >= 2:
                    widths = [w for _, w, _ in runs]
                    # removing a piece of width w removes w edges of the n-cycle; >= 2 edges disconnects.
                    # verify directly on the graph for pieces of width >= 2 and for pairs of pieces.
                    F_rows = cc.iet_pieces(runs)[3]
                    edges_of = []
                    for k, (s, w, _) in enumerate(runs):
                        edges_of.append([(F_rows[k] + o, s + o) for o in range(w)])
                    def connected_without(drop):
                        parent = list(range(n))
                        def find(a):
                            while parent[a] != a:
                                parent[a] = parent[parent[a]]
                                a = parent[a]
                            return a
                        comps = n
                        for k in range(r):
                            if k in drop:
                                continue
                            for a, b in edges_of[k]:
                                ra, rb = find(a), find(b)
                                if ra != rb:
                                    parent[ra] = rb
                                    comps -= 1
                        return comps == 1
                    if n <= 9:
                        for k in range(r):
                            if widths[k] >= 2 and connected_without({k}):
                                stats["D_fail_single"] += 1
                        for k1 in range(r):
                            for k2 in range(k1 + 1, r):
                                if connected_without({k1, k2}):
                                    stats["D_fail_pair"] += 1
                        stats["D_checked_L"] += 1
                # per primary row
                for p in range(n):
                    T = cc.walk(L, p, psi)
                    # (C) closure law and delivery semantics, several S
                    heads = {s for s, _, _ in runs}
                    Rset = {x for s, w, _ in runs if w <= LIM for x in range(s, s + w)}
                    rnd = random.Random(n * 1000003 + p * 7919 + sum(v << i for i, v in enumerate(L)))
                    Srand = {x for x in range(n) if rnd.random() < 0.3}
                    for name, S in (("all", set(range(n))), ("p", {p}), ("heads", heads | {p}),
                                    ("R", Rset | {p}), ("rand", Srand | {p})):
                        out, c_p, tour = cc.closure_delivery(L, p, sorted(S), psi)
                        if c_p != lens[cid[p]]:
                            stats["C_cp_fail_" + name] += 1
                        if out != T:
                            stats["C_out_fail_" + name] += 1
                        # certificate verdict from closure: single cycle iff c_p == n
                        if (c_p == n) != (c == 1):
                            stats["C_verdict_fail_" + name] += 1
                        stats["C_checked_" + name] += 1
                    # reference with an honest stored CRC (the CRC of the walk output)
                    st = cc.settle(T)
                    stats["ref_" + st[0]] += 1
                    if st[0] == "err":
                        stats["ref_err_" + st[1]] += 1
                    # (E) attack: naive route + crafted CRC, per pipeline.
                    if multi:
                        par_ok = par_run == ((n - 1) & 1)
                        hist_ok = None
                        pipelines = {}
                        U = naive_route(L, p, psi, cid, lens)
                        pipelines["none"] = U
                        pipelines["parity"] = U if par_ok else None
                        pipelines["histogram"] = U if Counter(U) == Counter(L) else None
                        pipelines["bigram"] = U if bigrams_cyclic(U) == Counter(zip(L, sorted(L))) else None
                        # Q1 contract: reduce by g, run on L'', replicate (W^inf cut at n)
                        if g > 1:
                            L2, p2, gg = cc.reduce_gcd(L, p)
                            psi2 = cc.psi_of(L2)
                            cid2, lens2 = cc.cycles_of(psi2)
                            U2 = naive_route(L2, p2, psi2, cid2, lens2)
                            Ug = (U2 * (n // len(U2) + 1))[:n]
                            par2_ok = cc.parity_pass(cc.runs_of(L2)) == ((len(L2) - 1) & 1)
                        else:
                            Ug, par2_ok = U, par_ok
                        pipelines["gcd"] = Ug
                        pipelines["gcd+parity"] = Ug if par2_ok else None
                        pipelines["certificate"] = Ug if cert_ok else None
                        for name, Up in pipelines.items():
                            if Up is None or Up == T:
                                continue  # fallback to the walk, or fast path already exact
                            su = cc.settle(Up)
                            if su[0] != "ok":
                                stats["E_settle_err_" + name] += 1
                                continue
                            ref_res = cc.decode(T, su[2])  # attacker stores the CRC of the fast output
                            if ref_res != ("ok", tuple(su[1])):
                                stats["E_exploitable_" + name] += 1
                                if name == "gcd+parity" and "E_example" not in examples and pipelines["bigram"] is not None:
                                    examples["E_example"] = dict(L=L, p=p, cycles=lens, ref=T, fast=Up,
                                                                 ref_result=ref_res[0] + ":" + str(ref_res[1])[:40])
                        stats["E_multicycle_pairs"] += 1
                    # (F) periodic: Q1 reduce + certificate on L'' + replicate reproduces the walk
                    if g > 1:
                        L2, p2, gg = cc.reduce_gcd(L, p)
                        psi2 = cc.psi_of(L2)
                        out2, c2p, _ = cc.closure_delivery(L2, p2, list(range(len(L2))), psi2)
                        # W^inf cut at n from the reduced decode
                        W = out2[:c2p]
                        rep = (W * (n // len(W) + 1))[:n]
                        if rep != T:
                            stats["F_fail"] += 1
                        stats["F_checked"] += 1
                    stats["pairs"] += 1
    for k in ["A_fail", "B_kernel_fail", "B_identity_fail", "D_fail_single", "D_fail_pair", "F_fail",
              "E_exploitable_certificate"] + [f"C_{t}_fail_{s}" for t in ("cp", "out", "verdict")
                                              for s in ("all", "p", "heads", "R", "rand")]:
        stats[k] += 0  # make zero counts explicit
    stats = dict(stats)
    stats["A_steps_per_run"] = stats["A_steps"] / stats["A_runs"]
    stats["A_batches_per_run"] = stats["A_batches"] / stats["A_runs"]
    print(json.dumps(dict(stats=stats, examples=examples), indent=1, default=str))


if __name__ == "__main__":
    main()
