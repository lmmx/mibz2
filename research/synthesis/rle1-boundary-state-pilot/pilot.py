#!/usr/bin/env python3
"""RLE1 boundary-state pilot (grothendieckian-synthesis--rle1-boundary-state-pilot).

mibz2's RLE1 rule (src/rle.rs, unrle_scalar): four equal bytes, then a count byte of 0..255
further copies; the run counter restarts after the count; a block that ends after a run's
four bytes with no count is refused (RunUnfinished). Modelled here over a small alphabet
{0..q-1}, a count byte v meaning v further copies (the state structure does not depend on
the count range).

Everything is exhaustive over bounded lengths and printed; nothing is sampled. Standard
library only.

    python3 pilot.py            # the full report (checked against report.txt)
"""
from __future__ import annotations

import itertools
import sys
from functools import lru_cache

ERR = "ERR"
OK = "OK"


# ---------------------------------------------------------------- the rule, two ways

def scalar(w: tuple[int, ...]) -> tuple[tuple[int, ...], bool]:
    """unrle_scalar, transcribed: (bytes written to `out`, ok). On RunUnfinished the bytes
    written are those before the unfinished run's first byte."""
    out: list[int] = []
    i, n = 0, len(w)
    while i < n:
        c = w[i]
        if i + 3 < n and w[i + 1] == c and w[i + 2] == c and w[i + 3] == c:
            if i + 4 >= n:
                return tuple(out), False
            out += [c] * (4 + w[i + 4])
            i += 5
        else:
            out.append(c)
            i += 1
    return tuple(out), True


START = ("S",)


def step(state, b):
    """The counting automaton: S; (c, k) after k = 1..3 equal bytes c; ("P", c) after four.
    Returns (state', bytes emitted on this input byte, bytes still provisional)."""
    if state == START:
        return (b, 1)
    if state[0] == "P":
        return START
    c, k = state
    if b == c:
        return ("P", c) if k == 3 else (c, k + 1)
    return (b, 1)


def emitted_len(state, b) -> int:
    """Bytes the rule commits on reading `b` in `state` (success semantics: literals and
    the run's four bytes count when read; a count byte adds its value)."""
    if state != START and state[0] == "P":
        return b
    return 1


def run(w, state=START):
    """(final state, bytes emitted) of the counting automaton from `state`."""
    total = 0
    for b in w:
        total += emitted_len(state, b)
        state = step(state, b)
    return state, total


def decode(w):
    """The automaton's verdict on a whole block: (length, ok) with ok False iff it ends in P."""
    s, n = run(w)
    return n, not (s != START and s[0] == "P")


def words(q, upto):
    for n in range(upto + 1):
        yield from itertools.product(range(q), repeat=n)


def check_equivalence(q, upto):
    """The automaton and the scalar rule agree on validity and length on every input."""
    for w in words(q, upto):
        out, ok = scalar(w)
        n, ok2 = decode(w)
        assert ok == ok2, w
        if ok:
            assert len(out) == n, w
    return sum(1 for _ in words(q, upto))


# ---------------------------------------------------------------- consumers

def f_len(w):
    out, ok = scalar(w)
    return len(out) if ok else None  # None: outside the consumer's domain


def f_bytes(w):
    out, ok = scalar(w)
    return out if ok else None


def f_atomic(w):
    out, ok = scalar(w)
    return out + (OK,) if ok else (ERR,)  # libbzip2 refuses the whole block


def f_stream(w):
    out, ok = scalar(w)
    return out + ((OK,) if ok else (ERR,))  # the bytes unrle_scalar wrote, then the verdict


def f_len_stream(w):
    out, ok = scalar(w)
    return (len(out), OK if ok else ERR)  # the count delivered so far, then the verdict


def lcp(seqs):
    seqs = list(seqs)
    if not seqs:
        return ()
    m = min(len(s) for s in seqs)
    i = 0
    while i < m and all(s[i] == seqs[0][i] for s in seqs):
        i += 1
    return seqs[0][:i]


def residual(f, w, conts, numeric):
    """The residual of prefix w: for each continuation in the domain, what remains after
    removing what every continuation guarantees (the minimum for lengths, the longest
    common prefix for sequences). Choffrut: distinct residuals are the states of the minimal
    subsequential transducer."""
    vals = {s: f(w + s) for s in conts}
    vals = {s: v for s, v in vals.items() if v is not None}
    if numeric == "pair":
        g = min(v[0] for v in vals.values())
        return frozenset((s, (v[0] - g, v[1])) for s, v in vals.items())
    if numeric:
        g = min(vals.values())
        return frozenset((s, v - g) for s, v in vals.items())
    g = lcp(vals.values())
    return frozenset((s, v[len(g):]) for s, v in vals.items())


def classes(f, q, L, K, numeric=False):
    conts = list(words(q, K))
    seen: dict = {}
    for w in words(q, L):
        seen.setdefault(residual(f, w, conts, numeric), w)
    return seen


def guaranteed(f, w, conts, numeric):
    vals = [v for v in (f(w + s) for s in conts) if v is not None]
    if numeric == "pair":
        return min(v[0] for v in vals)
    if numeric:
        return min(vals)
    return lcp(vals)


CONSUMERS = (
    # name, function, residual kind, what the consumer observes at end of input
    ("length", f_len, True, "the decoded length; valid blocks only (a refused block is outside its contract)"),
    ("bytes", f_bytes, False, "the decoded bytes; valid blocks only"),
    ("length+streaming error", f_len_stream, "pair", "the count unrle_scalar delivered, then OK or RunUnfinished"),
    ("bytes+streaming error", f_stream, False, "the bytes unrle_scalar wrote (before an unfinished run's first byte), then OK or RunUnfinished"),
    ("bytes+atomic error", f_atomic, False, "the decoded bytes and OK, or RunUnfinished alone (libbzip2 refuses the block)"),
)


def quotient(f, q, L, K, numeric):
    """The minimal sequential transducer built from residual classes (Choffrut): states are
    residuals, a transition on byte b goes to the class of w+b and outputs the growth of the
    guaranteed part, the final output is the residual at the empty continuation. Returns
    (classes, run function) for checking against the reference."""
    conts = list(words(q, K))
    rep: dict = {}
    for w in words(q, L):
        rep.setdefault(residual(f, w, conts, numeric), w)
    cls = {r: i for i, r in enumerate(rep)}
    of = lambda w: cls[residual(f, w, conts, numeric)]
    trans, fin = {}, {}
    for r, w in rep.items():
        i = cls[r]
        fin[i] = dict(r).get(())
        for b in range(q):
            gw, gwb = guaranteed(f, w, conts, numeric), guaranteed(f, w + (b,), conts, numeric)
            if numeric:
                inc = gwb - gw
            else:
                assert gwb[: len(gw)] == gw
                inc = gwb[len(gw):]
            trans[i, b] = (of(w + (b,)), inc)

    def apply(w):
        st = cls[residual(f, (), conts, numeric)]
        acc = 0 if numeric else ()
        for b in w:
            st, inc = trans[st, b]
            acc = acc + inc
        end = fin[st]
        if end is None:
            return None
        if numeric == "pair":
            return (acc + end[0], end[1])
        return acc + end

    return rep, apply


def separations(f, q, L, K, numeric):
    """For every pair of classes, the shortest continuation whose residual values differ."""
    conts = sorted(words(q, K), key=lambda s: (len(s), s))
    rep: dict = {}
    for w in words(q, L):
        rep.setdefault(residual(f, w, conts, numeric), w)
    reps = list(rep.items())
    rows = []
    for (r1, w1), (r2, w2) in itertools.combinations(reps, 2):
        d1, d2 = dict(r1), dict(r2)
        sep = next(s for s in conts if d1.get(s) != d2.get(s))
        rows.append((w1, w2, sep, d1.get(sep), d2.get(sep)))
    return rows


# ---------------------------------------------------------------- interval summaries

def states(q):
    return [START] + [(c, k) for c in range(q) for k in (1, 2, 3)] + [("P", c) for c in range(q)]


def sigma(u, q):
    """The state-only summary of an interval: entering state -> leaving state."""
    return tuple(run(u, s)[0] for s in states(q))


def tau(u, q):
    """The state-and-count summary: entering state -> (leaving state, bytes emitted)."""
    return tuple(run(u, s) for s in states(q))


def tau_shape(u, q):
    """tau up to one constant added to every count (what a global offset cannot fix)."""
    t = tau(u, q)
    m = min(n for _, n in t)
    return tuple((s, n - m) for s, n in t)


# ---------------------------------------------------------------- report

def main() -> int:
    out = []
    p = out.append
    for q, upto in ((2, 12), (3, 8)):
        p(f"q={q}: automaton = scalar rule on all {check_equivalence(q, upto)} inputs up to length {upto}")
    p("")
    p("Minimal boundary states (distinct residuals; prefixes up to L, continuations up to K)")
    for q in (2, 3):
        nq = len(states(q))
        p(f"q={q}: the decoder's own states: {nq} (S, (c,1..3), P(c))")
        for name, f, num, _ in CONSUMERS:
            row = []
            for L, K in ((6, 6), (8, 6), (10, 6)) if q == 2 else ((5, 5), (6, 5), (7, 5)):
                row.append(f"L={L},K={K}: {len(classes(f, q, L, K, num))}")
            p(f"  {name:24s} " + "; ".join(row))
    p("")
    p("End-of-input observation per consumer")
    for name, _, _, obs in CONSUMERS:
        p(f"  {name}: {obs}")
    p("")
    p("Minimal transducers built from the classes, checked against the reference rule")
    sep_rows = []
    for q, L, K, N in ((2, 8, 6, 12), (3, 6, 5, 8)):
        for name, f, num, _ in CONSUMERS[:4]:
            rep, apply = quotient(f, q, L, K, num)
            bad = sum(1 for w in words(q, N) if apply(w) != f(w))
            seps = separations(f, q, L, K, num)
            sep_rows += [(q, name, *r) for r in seps]
            p(f"  q={q} {name}: {len(rep)} states; reproduces the reference on all inputs up to length {N}: {'yes' if bad == 0 else f'NO ({bad} differ)'}; "
              f"{len(seps)} pairs separated, longest separating continuation {max((len(r[2]) for r in seps), default=0)}")
    with open("separations.tsv", "w") as fh:
        fh.write("q\tconsumer\tprefix_a\tprefix_b\tseparating_continuation\tresidual_a\tresidual_b\n")
        for q, name, w1, w2, sep, a1, a2 in sep_rows:
            j = lambda t: "".join(map(str, t)) if isinstance(t, tuple) else str(t)
            fh.write(f"{q}\t{name}\t{j(w1) or '-'}\t{j(w2) or '-'}\t{j(sep) or '-'}\t{a1}\t{a2}\n")
    p("  (every separating continuation: separations.tsv)")
    # the atomic consumer is not subsequential: an explicit unbounded family
    q = 2
    fam = [(0, 1) * n for n in range(1, 7)]
    conts = list(words(q, 6))
    res = [residual(f_atomic, w, conts, False) for w in fam]
    p(f"bytes+atomic error: prefixes (01)^n, n=1..6, pairwise distinct residuals: {len(set(res)) == len(res)}; "
      f"guaranteed output of each: {[len(guaranteed(f_atomic, w, conts, False)) for w in fam]}")
    p("")
    # interval summaries
    p("Composable interval summaries (all words up to length n)")
    for q, n in ((2, 12), (3, 8)):
        sig, tsh = set(), set()
        for u in words(q, n):
            sig.add(sigma(u, q))
            tsh.add(tau_shape(u, q))
        p(f"q={q}, n<={n}: distinct state maps {len(sig)}; distinct state-and-count maps up to a global offset {len(tsh)}")
    # the separating witness: same state map, counts differing by a non-constant function
    q = 2
    best = None
    by_sigma: dict = {}
    for u in words(q, 10):
        s, t = sigma(u, q), tau_shape(u, q)
        for v, tv in by_sigma.get(s, []):
            if tv != t:
                cand = (len(u) + len(v), v, u)
                if best is None or cand < best:
                    best = cand
        by_sigma.setdefault(s, []).append((u, t))
    _, v, u = best
    p(f"smallest pair with the same state map and different count maps (q=2): u={''.join(map(str, v))!r}, v={''.join(map(str, u))!r}")
    for s in states(q):
        (s1, n1), (s2, n2) = run(v, s), run(u, s)
        p(f"  from {s}: -> {s1} emitting {n1} | -> {s2} emitting {n2}")
    # constant runs never synchronise
    q = 3
    for c in range(q):
        imgs = []
        for n in range(1, 21):
            imgs.append(len({run((c,) * n, s)[0] for s in states(q)}))
        p(f"constant runs c^n (q={q}, c={c}): image sizes of the state map for n=1..20: {imgs}")
        spread = [len({run((c,) * n, s)[1] for s in states(q) if run((c,) * n, s)}) for n in range(1, 21)]
        p(f"  distinct byte counts emitted by c^n across entering states, n=1..20: {spread}")
    # which decoder states the length consumer merges
    for q, L, K in ((2, 8, 6), (3, 6, 5)):
        conts = list(words(q, K))
        groups: dict = {}
        for w in words(q, L):
            groups.setdefault(residual(f_len, w, conts, True), set()).add(run(w)[0])
        merged = [sorted(map(str, g)) for g in groups.values() if len(g) > 1]
        p(f"q={q}: decoder states sharing one length residual: {merged}")
    print("\n".join(out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
