"""Recompute from the pinned corpus, never from a cache. Python 3.10+ and NumPy."""
from collections import Counter
from pathlib import Path
import argparse
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "2026-12-29-evacuation-contract"))
import contract as c

ZERO = (0, 0, 0)


def add(a, b):
    return a[0]+b[0], a[1]+b[1], a[2]+b[2]


def sub(a, b):
    return a[0]-b[0], a[1]-b[1], a[2]-b[2]


def long_cost(w):
    # Recorder LONGW. One slot bounds read, 32-byte chunks, optional
    # 16-byte chunk and an unconditional final 16 bytes (can overlap).
    if w <= 16:
        return ZERO
    chunks, r = divmod(w, 32)
    tail = 1 + int(r >= 16)
    pairs = chunks + tail
    return 1+pairs, pairs, 8+2*(32*chunks+16*tail)


def decorate(ends, lo, hi):
    # Full-work total and work BEFORE evacuation at each possible hit.
    records = []
    work = ZERO
    h = 0
    for i in range(lo, hi):
        w = ends[i+1]-ends[i]
        if w > 16:
            j = i+1-lo
            x = ends[i+1]-ends[lo]-16*j
            if x > h:
                h = x
                records.append((x, j, add(work, (1, 0, 8))))
            work = add(work, long_cost(w))
    assert tuple(r[:2] for r in records) == c.peaks(ends, lo, hi)
    return work, records


def evac(pages, i, start):
    # Fold copy fragments and metadata separately. The first fragment
    # already had its page metadata read in SPELL.
    a, b, seg = pages[i]
    assert a <= start <= b
    lengths = [b-start]
    reads = size = 0
    for a, b, s in pages[i+1:]:
        if s != seg:
            assert s == seg+1
            reads += 2
            size += 10
            seg = s
        reads += 2
        size += 4
        lengths.append(b-a)
    groups = sum((length+31)//32 for length in lengths)
    m = sum(lengths)
    return m, (reads+groups, groups, size+4*m)


def row_cost(r):
    return tuple(int(r[k]) for k in ("loads", "stores", "bytes"))


def omitted(ends, start):
    # Plain evacuated chunks in spell_evac_u16_no_settle. Only the nested
    # checked tail after a long hit lacks the patch_wt.py probe.
    hits = missing = 0
    for lo in range(start, len(ends)-1, 256):
        hi = min(lo+256, len(ends)-1)
        if ends[lo]+16*(hi-lo) > ends[-1]:
            continue  # Entire checked chunk has its own probe.
        for i in range(lo+1, hi+1):
            if ends[i]-ends[i-1] > 16 and ends[i]+16*(hi-i) > ends[-1]:
                hits += 1
                missing += sum(ends[k+1]-ends[k] > 16 for k in range(i, hi))
                break
    return hits, missing


def replay(path):
    rust = (HERE.parents[2]/"src/open/out_tail_tour.rs").read_text()
    patch = (HERE.parents[2]/"research/cost-map/patch_wt.py").read_text()
    assert patch.count("crate::cost_probe::record_long_spell();") == 3
    assert "let val = long_word(&slots[cw], long);" in rust
    assert "let val = long_word(&slots[cw], long);" not in patch
    samples = {}
    gaps = []
    ledger = {int(r["block"]): r for r in c.read_table(c.PREV/"blocks.tsv")}
    costs = {int(r["block"]): r for r in c.source.read("cost-map/results/block-costs.tsv")
             if r["is_open"] == "1"}
    logs = {(int(r["block"]), r["stage"]): row_cost(r)
            for r in c.source.read("distillate/results/footprint-233.tsv")}
    assert len(ledger) == 233 and ledger.keys() == costs.keys()
    seen = set()
    totals = Counter()
    long_all = evac_all = before = ZERO
    bad = []
    diff = []
    for block, (raw, ends, pages) in c.corpus_stream(path):
        if block in (19, 56):
            page, off = {19: (390, 118), 56: (288, 142)}[block]
            lo, hi, _ = pages[page]
            lo += off
            assert lo+6 <= hi
            sample = tuple(ends[k+1]-ends[k] for k in range(lo, lo+6))
            total, rs = decorate(ends, lo, lo+6)
            samples[block] = c.profile(ends, lo, lo+6), total, rs[0][2]
            print("slice", block, page, off, sample, samples[block])
        assert block not in seen
        seen.add(block)
        ref = ledger[block]
        boundary = len(raw)-512*len(pages)
        found = {}
        full = ZERO
        shifts = c.committed_shifts(raw, ends, pages, boundary)
        for i, ((a, b, seg), shift) in enumerate(zip(pages, shifts, strict=True)):
            totals["pages"] += 1
            work, records = decorate(ends, a, b)
            if not records and work != ZERO:
                totals["no_record_but_long"] += 1
            for policy in c.REAL:
                if policy in found:
                    continue
                post, settled = policy.value
                room = boundary-ends[a]-16*(b-a)-(shift if settled else 0)
                if room < 0:
                    found[policy] = (i, a, full)
                elif post:
                    for x, j, local in records:
                        if x > room:
                            found[policy] = (i, a+j, add(full, local))
                            break
            full = add(full, work)
        for p, field, at in zip(c.REAL, ("page_only", "plain", "settled"),
                                ("page_at", "plain_at", "settled_at")):
            i, start, _ = found[p]
            assert i == int(ref[at]) and len(ends)-1-start == int(ref[field])
        i, start, pre = found[c.Policy.SETTLED]
        m, ev = evac(pages, i, start)
        assert m == len(ends)-1-start and m > 0
        assert ev == logs[block, "evac"], (block, ev, logs[block, "evac"])
        assert full == logs[block, "long"], (block, full, logs[block, "long"])
        plain = len(ends)-1-found[c.Policy.PLAIN][1]
        assert plain == int(costs[block]["evac_codes"])
        delta = full[0]-full[1]-int(costs[block]["long_spells"])
        hits, missing = omitted(ends, found[c.Policy.PLAIN][1])
        assert missing == delta, (block, missing, delta)
        totals["nested_tail_entries"] += hits
        if delta:
            gaps.append((block, delta))
            totals["different_long_spells"] += 1
            totals["delta_long_spells"] += delta
        totals["settled"] += m
        totals["plain"] += plain
        totals["long_words"] += full[0]-full[1]
        totals["post_long_hits"] += int(start != pages[i][0])
        totals["collapsed_group_errors"] += int(ev[1] != (m+31)//32)
        totals["missed_copy_groups"] += ev[1]-(m+31)//32
        if plain != m:
            # Hypothesis: preallocate save/restore length using a plain count.
            diff.append((block, plain, m, 2*(plain-m)))
            if plain < m:
                bad.append(block)
        if block in (165, 166, 381):
            print("settled", block, "page", i, "consumed", start-pages[i][0],
                  "m", m, "LONG before", pre, "after", sub(full, pre), "EVAC", ev)
        long_all = add(long_all, full)
        evac_all = add(evac_all, ev)
        before = add(before, pre)
    assert seen == ledger.keys()
    assert samples[19][:2] == samples[56][:2] and samples[19][2] != samples[56][2]
    print("unprobed visits by block", gaps)
    print("blocks", len(seen), "all three counts and ordinals, EVAC and LONG triples matched")
    print("totals", dict(totals))
    print("EVAC", evac_all, "LONG", long_all, "before", before, "after", sub(long_all, before))
    print("block, plain, settled, plain backup slack in bytes", diff)
    print("insufficient per-block backup", bad)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Keep assertions enabled")
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path)
    replay(parser.parse_args().source)
