"""A pinned source projection and two independent checks. Python 3.10+, git.
Run from a mibz2 checkout. Only a private temporary copy receives the patch.
No compilation, decoder execution, network, pricing fit or timing.
"""
import csv
from collections import Counter
from dataclasses import dataclass
from hashlib import sha256
from itertools import permutations, product
import json
from pathlib import Path
import re
import sys
from subprocess import run
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RUST = Path("src/open/out_tail_tour.rs")
DIST = ROOT / "research/distillate"
BASE = "2ef73351ee1a246dfd808d3fbbdb5e045e7c1e2b72ed62e483b60d4c5a9df32e"
CAND = "cf9eea11a1f67917cab431a9925c360009052c7c92248ebc9b54b3036c78e18c"


def patched():
    original = (ROOT / RUST).read_bytes()
    assert sha256(original).hexdigest() == BASE
    with TemporaryDirectory() as tmp:
        f = Path(tmp) / RUST
        f.parent.mkdir(parents=True)
        f.write_bytes(original)
        for args in (["--check"], []):
            run(["git", "apply", *args, str(HERE/"carry-tail.patch")], cwd=tmp, check=True)
        changed = f.read_bytes()
        assert sha256(changed).hexdigest() == CAND
    return original.decode(), changed.decode()


def integer(src, name):
    return int(re.search(rf"const {name}: usize = (\d+);", src)[1])


@dataclass(frozen=True)
class Site:
    tail: str     # indexed per page, cached at segment start, or argument
    skip: str     # which case returns NONE_PAGE without reading next_page


def site(body, var, seg, target):
    """Recognise just the two sites of interest in one known Rust loop."""
    pre, loop = body.split(f"while {var} != NONE_PAGE {{", 1)
    index = f"seg_tail[{seg}]"
    if f"let cnt = if {var} == {index} {{" in loop:
        tail = "page"
    else:
        expr = re.search(rf"let last = {var} == (\w+); let cnt = if last \{{", loop)[1]
        if f"let {expr} = {index};" in pre:
            tail = "segment"
        else:
            assert expr == "cur_tail" and "cur_tail: u16," in pre
            tail = "argument"
    assert f"usize::from(seg_tail_len[{seg}]) }} else {{ PAGE_CODES }};" in loop
    line = loop.split(target + " = ", 1)[1].split(";", 1)[0]
    read = f"self.next_page[usize::from({var})]"
    alternatives = {read: "never",
                    f"if last {{ NONE_PAGE }} else {{ {read} }}": "last",
                    f"if !last {{ NONE_PAGE }} else {{ {read} }}": "other"}
    return Site(tail, alternatives[line])


def recover(src):
    # Exact input digests above guard against silently ignoring a changed body.
    s = " ".join(src.split())
    a, b = s.split("fn evacuate_to_edges_u16(", 1)[1].split("fn spell_direct_no_settle(", 1)
    b, c = b.split("fn spell_direct_settle", 1)
    c = c.split("fn run_out_u16_v2_fast", 1)[0]
    rest, later = a.split("for &seg in &path[cur_idx + 1..]", 1)
    ev = site(rest, "p", "cur_seg", "p")
    other = site(later, "q", "seg", "q")
    direct = []
    for body in (b, c):
        direct.append(site(body, "p", "seg", "let next_p"))
        args = "next_p, " + ("tail, " if ev.tail == "argument" else "") + "seg_head,"
        assert body.count("self.evacuate_to_edges_u16(") == body.count(args) == 2
        assert "p = next_p;" in body
    assert direct[0] == direct[1]
    assert "let mut p = next_in_cur;" in rest and "let cur_seg = path[cur_idx];" in rest
    return direct[0], ev, other


def anchors(src):
    # These checks locate evidence. They are not proofs of the invariants.
    for line in ("self.next_page.push(NONE_PAGE);",
                 "self.next_page[usize::from(tpage)] = p;",
                 "seg_tail[part] = p;", "let path = trace_cycle(&follower)?;"):
        assert src.count(line) == 2
    assert "const NONE_PAGE: u16 = u16::MAX;" in src
    log = (DIST/"src/tour.rs").read_text()
    assert "next_page: Vec<u16>" in src and "seg_tail: &[u16; N]" in src
    assert sha256(log.encode()).hexdigest() == "2540c8340640bc87bfb3401be93ea84ea7a2d6e2b3d66a9fddbd9bec601ae861"
    assert (integer(log, "N"), integer(log, "PAGE_CODES")) == (N, K)
    assert "len, 64, EVAC, dep" in log
    for stage, n in (("SPELL", 1), ("EVAC", 2)):
        lines = [line for line in log.splitlines() if f", {stage}," in line and ".ld(" in line]
        assert sum("S_SEG_TAIL +" in line for line in lines) == n
        assert sum(".ld(np," in line for line in lines) == n
        assert sum("S_SEG_TAIL_LEN +" in line for line in lines) == (stage == "SPELL")
    lean = (ROOT/"research/composition-probes/decoder-algebra/Lanes.lean").read_text()
    for name in ("splitChase", "segment_eq", "ordered_eq", "follower_law"):
        assert f"theorem {name} " in lean
    assert "offer (spell s (chase (wire s) p ns.sum))" in lean
    assert "(wire s)^[(slot i).2] (slot i).1 = (slot (next i)).1" in lean
    costs = (ROOT/"research/lean-bwt/LeanBwt/Cost.lean").read_text()
    assert "theorem tourReadout_eq_take_tourLength " in costs


def legal(sites):
    # Under the list contract a nonterminal has a real successor.
    # At a terminal either reading its sentinel or supplying END is correct.
    for site in sites:
        for last, actual in ((False, 7), (True, END)):
            bypass = (last and site.skip == "last") or (not last and site.skip == "other")
            if (END if bypass else actual) != actual:
                return False
    return True


def work(sites, visits, heads, terminals):
    # Can eliminate the split only if the rules agree across the handoff.
    direct, cont, later = sites
    assert direct == later and cont.skip == direct.skip
    assert (direct.tail, cont.tail) in (("page", "page"), ("segment", "argument"))
    tail_reads = visits if direct.tail == "page" else heads
    skipped = {"last": terminals, "other": visits-terminals, "never": 0}[direct.skip]
    return tail_reads, visits-skipped


def layout(lengths, order):
    """Independent list specification. Use interleaved fresh IDs, not dump addresses."""
    chunks = [[min(K, size-i) for i in range(0, size, K)] for size in lengths]
    ids = [[] for _ in lengths]
    num = 0
    for i in range(max(map(len, chunks))):
        for seg, sizes in enumerate(chunks):
            if i < len(sizes):
                ids[seg].append(num)
                num += 1
    assert sorted(order) == list(range(len(lengths))) and num < END
    succ = {p: q for chain in ids for p, q in zip(chain, chain[1:]+[END])}
    spec = [(seg, p, count) for seg in order for p, count in zip(ids[seg], chunks[seg])]
    return ids, succ, spec


def observe(sites, data, order, cross=None, stop=None):
    """Return logical page spans and the two load families. cross is zero-based.
    The triggering page got its successor in direct spelling, even for a
    mid-page transfer. Its remaining bytes need no second metadata lookup.
    """
    ids, succ, spec = data
    tail_lengths = {seg: cnt for seg, _, cnt in spec}
    spans, loads = [], Counter()
    evacuated = False
    for seg in order:
        page = ids[seg][0]
        rule = sites[2 if evacuated else 0]
        phase = "evac" if evacuated else "spell"
        if rule.tail == "segment":
            cached = ids[seg][-1]
            loads[phase, "tail"] += 1
        while page != END:
            assert len(spans) < len(spec), "cycle"
            if rule.tail == "page":
                cached = ids[seg][-1]
                loads[phase, "tail"] += 1
            last = page == cached
            cnt = tail_lengths[seg] if last else K
            if rule.skip == ("last" if last else "other"):
                nxt = END
            else:
                nxt = succ[page]
                loads[phase, "next"] += 1
            spans.append((seg, page, cnt))
            if len(spans) == stop:
                return spans, loads
            if len(spans)-1 == cross:
                evacuated, phase, rule = True, "evac", sites[1]
                assert rule.tail in ("page", "argument")
            page = nxt
    return spans, loads


def compare(data, order, cross=None, stop=None):
    spec = data[2][:stop]
    before, x = observe(old, data, order, cross, stop)
    after, y = observe(new, data, order, cross, stop)
    assert before == after == spec
    # Closed form from the list, independent of the load observer.
    v = len(spec)
    h = len({seg for seg, _, _ in spec})
    t = sum(p == data[0][seg][-1] for seg, p, _ in spec)
    assert sum(x.values()) == 2*v and sum(y.values()) == h + v - t
    for sites, loads in ((old, x), (new, y)):
        by_site = tuple(loads["spell", k]+loads["evac", k] for k in ("tail", "next"))
        assert by_site == work(sites, v, h, t)
    return x, y


def cases(src):
    total = 0
    for sizes in product((1, K, K+1, 2*K, 2*K+3), repeat=3):
        for order in permutations(range(3)):
            data = layout(sizes, order)
            n = len(data[2])
            compare(data, order)
            for i in range(n):
                compare(data, order, cross=i)
                compare(data, order, stop=i+1)
            total += 1 + 2*n
    print("list comparisons incl. crossing and early stop:", total)
    # These mutations change only the Rust being projected, not the observer.
    order = [0, 1]
    data = layout([K+1, K], order)
    wrong_arg = re.sub(r"next_p,\s+tail,", "next_p, seg_tail[0],", src, count=1)
    try:
        recover(wrong_arg)
    except AssertionError:
        print("wrong segment at one handoff: source projection refused")
    else:
        raise AssertionError("unchecked handoff")
    bad = recover(re.sub(r"if last \{(\s+)NONE_PAGE", r"if !last {\1NONE_PAGE", src))
    eager = recover(re.sub(r"if last \{\s+NONE_PAGE\s+\} else \{\s+(self\.next_page\[[^]]+\])\s+\}", r"\1", src))
    assert legal(old) and legal(new) and legal(eager) and not legal(bad)
    assert work(eager, 3, 2, 2) == (2, 3)
    a, normal = observe(new, data, order)
    b, _ = observe(bad, data, order)
    c, more = observe(eager, data, order)
    assert a == c == data[2] and b != a and sum(more.values()) == sum(normal.values()) + 2
    # Countermodel if the producer's terminal-sentinel promise is withdrawn.
    data[1][data[0][0][-1]] = data[0][1][0]
    assert observe(old, data, order, stop=3)[0] != observe(new, data, order, stop=3)[0]
    print("mutants: inverted guard changes spans, eager next changes cost, malformed tail distinguished")

def rows(path):
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def one_block(check, row, held_out):
    film = json.loads((ROOT/"research/explainer-film/fixtures/block.json").read_text())
    lengths, order = film["parts"]["hops"], film["parts"]["order"]
    assert film["index"] == int(check["block"]) == 1 and film["crc"] == check["crc"]
    assert len(lengths) == N and sum(lengths) == int(check["m"])
    data = layout(lengths, order)
    spec = data[2]
    assert len(spec) == int(check["pages"])
    # Infer the crossing from load/store imbalance alone. Do not use evac_codes.
    diff = int(row["loads"]) - int(row["stores"])
    options = []
    for i, (seg, page, count) in enumerate(spec):
        rest = spec[i+1:]
        f = len(rest)
        g = N - 1 - order.index(seg)
        if 2*(f+g) == diff:
            options.append((i, seg, count, f, g, rest))
    assert len(options) == 1
    i, seg, count, f, g, rest = options[0]
    m, rem = divmod(int(row["bytes"]) - 4*f - 10*g, 4)
    remaining = m - sum(c for _, _, c in rest)
    assert not rem and 0 <= remaining <= count
    chunks = sum((c*2+63)//64 for c in [remaining]+[c for _, _, c in rest])
    assert chunks == int(row["stores"])
    assert m == int(held_out["evac_codes"])
    for j in [None, *range(len(spec))]:
        compare(data, order, cross=j)
    x, y = compare(data, order, cross=i)
    print("block 1: segments, codes, pages, tested full walks:", N, sum(lengths), len(spec), len(spec)+1)
    print("crossing (zero-based page ordinal, segment ID, later pages, later segments):", i, seg, f, g)
    print("codes left on page, evacuated codes, 64-byte store records:", remaining, m, chunks)
    for label, reads in [("baseline", x), ("candidate", y)]:
        print(label, "spell tail/next, evac tail/next:",
              *(reads[phase, site] for phase in ("spell", "evac") for site in ("tail", "next")))
    assert sum(x.values()) - sum(y.values()) == len(spec)


def corpus():
    checks = rows(DIST/"checks.tsv")
    footprints = rows(DIST/"results/footprint-233.tsv")
    fp = {(r["block"], r["stage"]): r for r in footprints}
    costs = {r["block"]: r for r in rows(ROOT/"research/cost-map/results/block-costs.tsv")
             if r["is_open"] == "1"}
    assert len(fp) == len(footprints) and len(checks) == len(costs) == 233
    assert {x["block"] for x in checks} == set(costs)
    one_block(next(x for x in checks if x["block"] == "1"), fp["1", "evac"], costs["1"])
    pages, batches, inconsistent = [], [], []
    totals = Counter()
    for check in checks:
        b = check["block"]
        pr, allrow, ev = (fp[b, stage] for stage in ("page", "ALL", "evac"))
        assert check["byte_exact"] == "true" and check["crc"] == check["decoder_crc"]
        assert check["outcome"] == "1" and int(check["evacuated_at_record"]) > 0
        assert check["records"] == allrow["records"]
        assert check["m"] == costs[b]["m"] == pr["m"]
        # Invert producer counts without reading either reported page count.
        q, e = divmod(int(pr["loads"]) - N, 3)
        p, d = divmod(int(pr["stores"]) - 2*q - 2*N, 3)
        assert not (d or e) and p >= N
        assert int(pr["bytes"]) == 6*q + 4*int(pr["m"]) + 6*p + 24*N
        assert p == int(check["pages"]) == int(costs[b]["num_pages"])
        pages.append(p)
        batches.append(q)
        totals.update({k: int(allrow[k]) for k in ("loads", "records", "bytes")})
        # Necessary conditions only, not an inferred branch label for pricing.
        h, odd = divmod(int(ev["loads"])-int(ev["stores"]), 2)
        g, remainder = divmod(int(ev["bytes"])-4*int(costs[b]["evac_codes"])-4*h, 6)
        if odd or remainder or not (0 <= g < N and g <= h-g):
            inconsistent.append(b)
    # Require the scope pattern for this closed form. If a source edit changes
    # it, this report must be rederived even when all outputs still agree.
    assert old == (Site("page", "never"),)*3
    assert new == (Site("segment", "last"), Site("argument", "last"), Site("segment", "last"))
    p, s = sum(pages), len(pages)*N
    print("matched blocks, batches, pages, segments:", len(pages), sum(batches), p, s)
    print("per block min/max pages:", min(pages), max(pages))
    before, after = (work(sites, p, s, s) for sites in (old, new))
    assert sum(before)-sum(after) == p
    print("tail reads removed, next reads removed:", before[0]-after[0], before[1]-after[1])
    print("two-site reads before/after, bytes removed:", sum(before), sum(after), 2*p)
    print("baseline ALL totals:", dict(totals))
    print("share of logged loads/bytes: %.6f%% %.6f%%" %
          (100*p/totals["loads"], 200*p/totals["bytes"]))
    print("inconsistent evacuation joins:", ", ".join(inconsistent))
    prices = json.loads((ROOT/"research/cost-map/results/i9-prices.json").read_text())
    cat = json.loads((ROOT/"research/cost-map/results/primitive-catalogue.json").read_text())
    names = list(prices["atlas_primitives"]) + [e["arm"] for e in cat["entries"]]
    print("names containing next_page or seg_tail:", [a for a in names if "next_page" in a or "seg_tail" in a])
    print("Lean names and recorder sites located. No theorem, Rust binary or timing executed.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Assertions required")
    base, candidate = patched()
    N, K = integer(base, "N"), integer(base, "PAGE_CODES")
    END = (1 << 16) - 1
    anchors(base)
    if len(sys.argv) == 2:
        other = Path(sys.argv[1]).read_text()
        assert recover(other) == recover(base) and (integer(other, "N"), integer(other, "PAGE_CODES")) == (N, K)
        print("additional source: same four sites, N and PAGE_CODES")
    old, new = recover(base), recover(candidate)
    print("direct / continuation / later segments")
    print("before", old)
    print("after ", new)
    cases(candidate)
    corpus()
