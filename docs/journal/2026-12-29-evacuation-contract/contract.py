"""Evacuation count semantics, tested from the pinned corpus. Python 3.10+, NumPy.
Run from a mibz2 checkout. No production build, machine timing or network.
"""
from collections import Counter
from dataclasses import dataclass, replace
from enum import Enum
from itertools import combinations, product
from pathlib import Path
import argparse
import csv
import sys

HERE = Path(__file__).resolve().parent
PREV = HERE.parent / "2026-12-29-evacuation-census"
sys.path.insert(0, str(PREV))
import replay as source


class Policy(Enum):
    # Entry checks always run. The choices are post-LONG checks and settlement.
    PAGE = (False, False)
    PLAIN = (True, False)
    SETTLED = (True, True)
    SHADOW = (False, True)  # diagnostic only, not a safe way to spell


REAL = (Policy.PAGE, Policy.PLAIN, Policy.SETTLED)
SCHEMA = "mibz2/open-tour-v1:96x256,u16,inline16,strict,settle8192,unread-codes"
W = source.INLINE
assert (source.N, source.K, W) == (96, 256, 16)


@dataclass(frozen=True)
class Key:
    corpus: str
    block: int
    schema: str
    policy: Policy


@dataclass(frozen=True)
class Count:
    key: Key
    unread: int


def for_pricing(value, wanted):
    """A strict default for substitution. Deliberate contrasts remain possible."""
    if (not isinstance(value, Count) or not isinstance(wanted, Key)
            or wanted.policy not in REAL or value.key != wanted):
        raise ValueError("missing or incompatible evacuation contract")
    return value.unread


def peaks(ends, lo, hi):
    # Maximum excess with respect to the allowance already in the entry check.
    result = []
    high = 0
    start = ends[lo]
    for j in range(1, hi-lo+1):
        excess = ends[lo+j] - start - W*j
        if excess > high:
            high = excess
            result.append((high, j))
    return tuple(result)


def profile(ends, lo, hi):
    n = hi-lo
    return n, ends[hi]-ends[lo]-W*n, peaks(ends, lo, hi)


def compose(left, right):
    """Within ONE page. No intervening entry check or settlement."""
    n, delta, a = left
    m, extra, b = right
    high = a[-1][0] if a else 0
    return (n+m, delta+extra,
            a+tuple((h+delta, j+n) for h, j in b if h+delta > high))


def first(room, rises):
    if room < 0:
        return 0
    for height, j in rises:
        if height > room:
            return j
    return None


def exhaustive():
    # Oracle tests only after LONG, with explicit d and remaining code count.
    trials = 0
    for size in range(1, 6):
        for widths in product((1, 15, 16, 17, 20), repeat=size):
            ends = [0]
            for width in widths:
                ends.append(ends[-1]+width)
            rises = peaks(ends, 0, size)
            for cut in range(size+1):
                assert compose(profile(ends, 0, cut), profile(ends, cut, size)) == profile(ends, 0, size)
            for room in range(-1, 4*size+2):
                expected = 0 if room < 0 else next(
                    (j for j, w in enumerate(widths, 1)
                     if w > W and ends[j]+W*(size-j) > W*size+room), None)
                assert first(room, rises) == expected
                trials += 1
            for i, (_, j) in enumerate(rises):
                witness = rises[i-1][0] if i else 0
                assert first(witness, rises) == j
                assert first(witness, rises[:i]+rises[i+1:]) != j
    # Equal total, peak and peak position, different first crossings.
    a, b = peaks([0, 17, 33, 52], 0, 3), peaks([0, 16, 33, 52], 0, 3)
    assert a[-1] == b[-1] == (4, 3) and (first(0, a), first(0, b)) == (1, 2)
    assert first(1, a) == 3 and first(4, a) is None
    print("synthetic page/budget comparisons", trials)


def committed_shifts(raw, ends, pages, top):
    """One RLE1 pass, independent of replay.cross. Only use a prefix through
    the first hit. A later shadow route never writes into the page buffer.
    """
    # The exclusive end of each five-byte group and its signed change.
    runs = [(x.end(), x[2][0]-1) for x in source.RUN.finditer(raw)]
    at = cursor = shift = 0
    for _, hi, _ in pages:
        yield shift
        end = ends[hi]
        if end - at < 8192:
            continue
        k, delta, high = cursor, 0, 0
        while k < len(runs) and runs[k][0] <= end:
            delta += runs[k][1]
            high = max(high, delta)
            k += 1
        if end+shift+high <= top:
            at = max(end-4, runs[k-1][0] if k > cursor else 0)
            cursor = k
            shift += delta


def decide(raw, ends, pages, final_shift, stats):
    """One ordered page stream, multiple first-hit queries. Store no model trace."""
    top = len(raw) - 2*source.K*len(pages)
    hits = {}
    shifts = committed_shifts(raw, ends, pages, top)
    for i, ((lo, hi, _), shift) in enumerate(zip(pages, shifts, strict=True)):
        room = top - ends[lo] - W*(hi-lo)
        mid = (lo+hi)//2
        merged = compose(profile(ends, lo, mid), profile(ends, mid, hi))
        assert merged == profile(ends, lo, hi)
        rises = merged[2]
        stats["pages"] += 1
        stats["codes"] += hi-lo
        stats["rises"] += len(rises)
        stats["nonempty"] += int(bool(rises))
        stats["long"] += sum(ends[t]-ends[t-1] > W for t in range(lo+1, hi+1))

        def ask(name, available, checks):
            if name in hits:
                return
            j = first(available, checks)
            if j is not None:
                hits[name] = (i, lo+j)

        for policy in Policy:
            post, settled = policy.value
            ask(policy, room-(shift if settled else 0), rises if post else ())
        # Deliberately lossy controls. Compare against a named reference below.
        ask("last_peak", room, rises[-1:])
        ask("first_peak", room, rises[:1])
        ask("final_delta", room-final_shift, rises)
        ask("unsigned", room-max(0, shift), rises)
        ask("nonstrict", room-1, rises)
    return hits


def read_table(path):
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def evaluate(stream, *, explain=False):
    ledger = {int(r["block"]): r for r in read_table(PREV/"blocks.tsv")}
    cost = {int(r["block"]): r for r in source.read("cost-map/results/block-costs.tsv")
            if r["is_open"] == "1"}
    logs = {int(r["block"]): tuple(int(r[k]) for k in ("loads", "stores", "bytes"))
            for r in source.read("distillate/results/footprint-233.tsv") if r["stage"] == "evac"}
    assert ledger.keys() == cost.keys() == logs.keys() and len(cost) == 233
    stats = Counter()
    all_counts = {}
    tests = {"last_peak": Policy.PLAIN, "first_peak": Policy.PLAIN,
             "final_delta": Policy.SETTLED, "unsigned": Policy.SETTLED,
             "nonstrict": Policy.PLAIN}
    errors = {key: [] for key in tests}
    result = []
    for block, (raw, ends, pages) in stream:
        # Only the final_delta negative control takes an end-of-block value.
        final_shift = int(cost[block]["out_bytes"])-len(raw)
        hits = decide(raw, ends, pages, final_shift, stats)
        m = len(ends)-1
        assert m == int(cost[block]["m"])
        key = Key(source.SPEC["corpus_sha256"], block, SCHEMA, Policy.PAGE)
        counts = {p: Count(replace(key, policy=p), m-hits[p][1]) for p in Policy}
        if explain and block in (166, 381):
            # Inspect the earliest page reached by any original first hit.
            i = min(hits[p][0] for p in REAL)
            lo, hi, _ = pages[i]
            boundary = len(raw) - 2*source.K*len(pages)
            shift = next(v for idx, v in enumerate(committed_shifts(raw, ends, pages, boundary))
                         if idx == i)
            print("block", block, "page", i, "unread at entry", m-lo,
                  "raw room", boundary-ends[lo]-W*(hi-lo), "shift", shift,
                  "final shift", final_shift, "records (word, bytes)",
                  [(j, h) for h, j in peaks(ends, lo, hi)])
        row = ledger[block]
        for p, col, ordinal in ((Policy.PAGE, "page_only", "page_at"),
                                (Policy.PLAIN, "plain", "plain_at"),
                                (Policy.SETTLED, "settled", "settled_at")):
            assert counts[p].unread == int(row[col]) and hits[p][0] == int(row[ordinal]), (block, p)
        assert counts[Policy.PLAIN].unread == int(cost[block]["evac_codes"])
        assert source.logged(pages, *hits[Policy.SETTLED]) == logs[block]
        for name, p in tests.items():
            if name not in hits or hits[name][1] != hits[p][1]:
                errors[name].append(block)
        assert block not in all_counts
        all_counts[block] = counts
        result.append([block] + [counts[p].unread for p in Policy]
                      + [int(block in errors[n]) for n in tests])
    assert ledger.keys() == all_counts.keys()
    return all_counts, stats, errors, result


def corpus_stream(path):
    # Do not call the earlier crossing logic. Only reuse its input reconstruction.
    data = source.corpus(path)
    checks = {int(x["block"]): x for x in source.read("distillate/checks.tsv")}
    for block, b in enumerate(source.blocks(data)):
        if block in checks:
            assert f"{b.crc:08x}" == checks[block]["crc"]
            yield block, source.reconstruct(b)


def report(all_counts, stats, errors):
    print("blocks", len(all_counts), "structural totals", dict(stats))
    for p in Policy:
        print(p.name, sum(row[p].unread for row in all_counts.values()))
    print("page midpoint compositions checked", stats["pages"])
    print("reference matches: 699 counts and page ordinals, 233 cost-map counts, 233 EVAC triples")
    good = refused = coincident = 0
    for row in all_counts.values():
        for p in REAL:
            a = row[p]
            assert for_pricing(a, a.key) == a.unread
            good += 1
        for p, q in combinations(REAL, 2):
            try:
                for_pricing(row[p], row[q].key)
            except ValueError:
                refused += 1
                coincident += row[p].unread == row[q].unread
            else:
                raise AssertionError("unlabelled substitution")
    print("within-policy accepted", good, "cross-policy refused", refused,
          "of which equal values", coincident)
    for p, q in combinations(Policy, 2):
        changes = [b for b, row in all_counts.items() if row[p].unread != row[q].unread]
        print(p.name, "vs", q.name, len(changes), "first differing block", changes[0] if changes else "-")
    for name, blocks in errors.items():
        print("ablation", name, "count mismatches", len(blocks), "first five", blocks[:5])
    a = all_counts[1][Policy.PLAIN]
    for invalid, request in ((a.unread, a.key), (a, replace(a.key, schema="unknown")),
                             (a, replace(a.key, block=19)), (a, replace(a.key, corpus="other")),
                             (all_counts[1][Policy.SHADOW], all_counts[1][Policy.SHADOW].key)):
        try:
            for_pricing(invalid, request)
        except ValueError:
            pass
        else:
            raise AssertionError("bad input passed")
    # Search for the smallest distinguishing and mutation-detecting panels.
    for group in (REAL, tuple(Policy)):
        def separates(bs):
            return len({tuple(all_counts[b][p].unread for b in bs) for p in group}) == len(group)
        assert not any(separates([b]) for b in all_counts)
        pairs = [bs for bs in combinations(all_counts, 2) if separates(bs)]
        assert pairs
        print("policy count", len(group), "separating singletons 0, pairs", len(pairs), "example", pairs[0])
    panels = [bs for bs in pairs if all(set(bs).intersection(bad) for bad in errors.values())]
    print("pairs separating all four and detecting all five ablations", panels)
    for b in panels[0]:
        print("witness", b, [all_counts[b][p].unread for p in Policy])
    interaction = {}
    for b, row in all_counts.items():
        page, plain, settled, shadow = (row[p].unread for p in Policy)
        d = (settled-shadow)-(plain-page)
        if d:
            interaction[b] = d
    print("interaction by block", interaction, "sum", sum(interaction.values()))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Use Python with assertions enabled")
    ap = argparse.ArgumentParser()
    ap.add_argument("source", type=Path, help="pinned wikidata.bz2 or directory of wNN.bin files")
    ap.add_argument("--tsv", action="store_true")
    args = ap.parse_args()
    rows, stats, errors, results = evaluate(corpus_stream(args.source), explain=not args.tsv)
    if args.tsv:
        out = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
        out.writerow(["block"] + [p.name.lower() for p in Policy] + list(errors))
        out.writerows(results)
    else:
        exhaustive()
        report(rows, stats, errors)
