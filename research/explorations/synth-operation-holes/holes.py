#!/usr/bin/env python3
"""Price operations that do not exist: see PLAN.md. Uses ../bulk-operation-synthesis's enumerator and
suites and ../../cost-map's stage prices; adds no price of its own.

A hole is a signature (artefacts read -> artefacts written). Its budget is the best program without it,
less the best with it free, less 3% of the route. It is refuted when two small blocks agree on everything
it reads, header included (primary and strip limit), and differ on what it writes.
"""
import itertools, json, pathlib, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "bulk-operation-synthesis"), str(HERE.parents[1] / "cost-map")]
import blocks, dsl, prices, search  # noqa: E402
from plan import CostPlanner, IdeaSpec  # noqa: E402

C = dsl.FusionState.Closed
# x1 counts, 233 Open blocks (results/census-wikidata-233-open.txt and the cost map)
N = dict(n=209_697_662, syms=24_970_771, runs=16_320_934, m=26_567_581, strips=755_021, bands=827_858)
# what each artefact is counted in
UNIT = dict(RawRuns="syms", Syms="syms", Runs="runs", ThinQ="m", Strips="strips", Arena="strips",
            Induced="bands", Bands="bands", Links="m", Tour="m", Output="n")
BAR = 0.03


# ---- meaning, on small blocks. `RawRuns` is the enumerator's name for its input: here, the bits.
def syms(b, e):
    """MTF ranks with zero runs left whole"""
    order, out = list(range(256)), []
    for c, w in b.runs:
        j = order.index(c)
        order.insert(0, order.pop(j))
        out.append((j, w))
    return {"Syms": tuple(out)}


def runs(b, e):
    order, out = list(range(256)), []
    for j, w in e["Syms"]:
        c = order.pop(j)
        order.insert(0, c)
        out.append((c, w))
    return {"Runs": blocks.runs_of(tuple(c for c, w in out for _ in range(w)))}


def pass1(b, e):
    p = dsl.split_pieces(e["Runs"], b.primary, b.limit)
    strips, _ = dsl.strips_and_dom_gaps_from_pieces(p, b.n)
    thin, *_ = dsl.hist_from_pieces(p)
    # the strips carry the byte counts and the mark; the queues stand alone
    return {"ThinQ": dsl.thin_queues_from_pieces(p), "Strips": (strips, thin, dsl.mark_from_pieces(p, b.primary), b.n)}


def arena(b, e):
    strips, thin, mark, n = e["Strips"]
    return {"Arena": (dsl.build_arena_from_strips_rank(n, mark[0], thin, strips), thin, mark, n)}


def induced(b, e):
    a, thin, mark, n = e["Arena"]
    return {"Induced": (dsl.elim_from_arena(a, mark[0])[0], thin, mark, n)}


def seal(b, e):
    """rank k of the retained F axis: where it returns on the L axis, and the word with its byte"""
    ind, thin, mark, n = e["Induced"]
    byte = [c for c, w in thin for _ in range(w)]
    dst = [0] * len(ind)
    for d, (k, _w) in enumerate(ind):
        dst[k] = d
    return {"Bands": (tuple((dst[k], ind[k][1] + (byte[k],)) for k in range(len(ind))), mark, n)}


def wire(b, e):
    bands, mark, n = e["Bands"]
    q = [r for _c, rows in e["ThinQ"] for r in rows]
    link = [None] * len(bands)
    for k, (d, w) in enumerate(bands):
        link[d] = (q[k], w)
    return {"Links": (tuple(link), mark, n)}


def chase(b, e):
    link, mark, n = e["Links"]
    r, out, got = mark[1], [], 0
    for _ in link:
        r, w = link[r]
        out.append(w)
        got += len(w)
        if got >= n:
            break
    return {"Tour": (tuple(out), n)}


def spell(b, e):
    words, n = e["Tour"]
    return {"Output": tuple(c for w in words for c in w)[:n]}


def op(name, reads, writes, fn):
    return dsl.OpSpec(name, frozenset(reads), frozenset(writes), None, C, fn, "span")


OPS = {o.name: o for o in [
    op("scan+huffman", ["RawRuns"], ["Syms"], syms), op("mtf", ["Syms"], ["Runs"], runs),
    op("pass1", ["Runs"], ["ThinQ", "Strips"], pass1), op("arena", ["Strips"], ["Arena"], arena),
    op("eliminate", ["Arena"], ["Induced"], induced), op("seal", ["Induced"], ["Bands"], seal),
    op("wire", ["Bands", "ThinQ"], ["Links"], wire), op("chase", ["Links"], ["Tour"], chase),
    op("spell+check", ["Tour"], ["Output"], spell)]}
CHAIN = tuple(OPS)
STAGES = {"scan+huffman": ["magic_scan", "huffman_scan"], "mtf": ["mtf_rle2"], "pass1": ["pass1"],
          "arena": ["elim_construct"], "eliminate": ["elimination"], "seal": ["elim_seal"], "wire": ["wiring"],
          "chase": ["chase_or_walk"], "spell+check": ["spell_settle", "spelling", "rle1", "crc"]}
ARTS = ["RawRuns", "Syms", "Runs", "ThinQ", "Strips", "Arena", "Induced", "Bands", "Links", "Tour", "Output"]
dsl.REF_RETAINED_RANKS_3812 = CHAIN  # the enumerator's reference program, for this process only


def price(ms):
    return {k: prices.PrimitivePrice(k, v, "stage", "", 1.0, 0.0) for k, v in ms.items()}


class Route:
    def __init__(self, mode):
        self.mode, self.planner = mode, CostPlanner(release="0.5.35")
        st = self.planner.predict(IdeaSpec(name="null"), mode)["stages"]
        self.stage = {k: v["base_ms"] / 4 for k, v in st.items()}
        self.ms = {k: sum(st[s]["base_ms"] for s in v if s in st) / 4 for k, v in STAGES.items()}
        self.total = sum(s["base_ms"] for s in st.values()) / 4
        self.bar = BAR * self.total
        self.base = self.best(OPS, self.ms)

    def best(self, ops, ms):
        r = search.run_bottom_up_search(SUITE, ops, price(ms), target=frozenset({"Output"}), cost_cap_x4=1e9,
                                        max_depth=10, max_pops=20000)
        return r["target_matches"][0]["cost_x1_ms"]

    def saved(self, reads, writes):
        """ms x1 the program loses with the hole free"""
        def fn(b, e):
            full = REF[b.name]
            return {w: full[w] for w in writes}
        hole = op("HOLE", reads, writes, fn)
        return self.base - self.best({**OPS, "HOLE": hole}, {**self.ms, "HOLE": 0.0})


ROOT = HERE.parents[2]
ATLAS = json.loads((ROOT / "research/cost-map/results/i9-prices.json").read_text())["atlas_primitives"]
RELEASE = json.loads((ROOT / "research/cost-map/results/release-prices.json").read_text())


def ns(name):
    return ATLAS[name]["ns_10t"]


def floors(r):
    """ms x1 every body that writes the output pays: first touch (fresh route), CRC, byte stores"""
    ft = RELEASE["first_touch"]
    touch = 0.0
    if r.mode == "10t_direct":
        pages = N["n"] / ft["page_bytes"]
        touch = pages * (ft["kernel_cycles_per_page"] + ft["user_cycles_per_page"]) / r.planner.ghz_10t / 1e6
    return {"first_touch": touch, "crc": 0.0481 * N["n"] / 1e6, "stores": ns("word_copy_chunk32_byte") * N["n"] / 1e6}


SPELL = {"10t_direct": "spelling", "10t_par_fused": "spell_settle"}


def copies(r, chased, spelled, n_copies, copied_bytes, absorbed, oracle=False):
    """Net ms x1 saved on links -> output by decoding with copies, at the cost map's stage weights"""
    tbl = r.planner._base_stage_table(r.mode)
    sp = SPELL[r.mode]
    w = tbl[sp].get("weights", {"m": 1.0})
    row_w = w.get("m", 0.0) + w.get("long_spells", 0.0)
    m = N["m"]
    saved = r.stage["chase_or_walk"] * (1 - chased / m) + r.stage[sp] * row_w * (1 - spelled / m)
    hop = r.stage["chase_or_walk"] * 1e6 / m  # one more chase hop, at the chase's own price
    if oracle:
        hops = n_copies  # the source of each phrase, independent of the others
        added = (hops * hop + n_copies * ns("word_copy_le64_avx2") + copied_bytes * ns("word_copy_chunk32_byte")) / 1e6
    else:
        added = (chased * ns("wire_row") + n_copies * (3 * hop + ns("word_copy_le64_avx2"))
                 + absorbed * (8 * ns("seq_read_l1l2_byte") + ns("wire_row"))
                 + copied_bytes * ns("word_copy_chunk32_byte")) / 1e6
    return round(saved, 2), round(added, 2), round(saved - added, 2)


def possible(reads, writes, envs):
    seen = {}
    for e in envs:
        k, v = (e["header"], *(e[r] for r in reads)), tuple(e[w] for w in writes)
        if seen.setdefault(k, v) != v:
            return False
    return True


SUITE = blocks.fixed_suite()[:12]  # the enumerator only needs the graph here; `possible` uses the large suite
REF = {b.name: dsl.execute_program(CHAIN, b, OPS)[0] for b in SUITE}


def main():
    small = [{**dsl.execute_program(CHAIN, b, OPS)[0], "header": (b.primary, b.limit)} for b in blocks.exhaustive_suite()]
    # the meaning is the decoder's: on a real BWT the output is the text, last byte of the rotation first
    for t in ((1, 0, 2, 0, 2, 0), (0, 1, 2, 0, 3, 0, 4), (0, 0, 0, 1, 1, 0, 0, 1)):
        col, p = blocks.bwt_last_and_orig(t)
        for lim in (1, 2):
            out = dsl.execute_program(CHAIN, blocks.BlockInput(blocks.runs_of(col), p, lim, "t"), OPS)[0]["Output"]
            assert out == t or out == t[::-1], (t, out)
    out = {"blocks": len(small), "routes": {}}
    pf, di = Route("10t_par_fused"), Route("10t_direct")
    for name, r in (("par_fused", pf), ("direct", di)):
        out["routes"][name] = {"total_ms_x1": round(r.total, 3), "bar_ms_x1": round(r.bar, 3), "stages": {k: round(v, 3) for k, v in r.ms.items()}}
    rows = []
    for k in (1, 2):
        for reads in itertools.combinations(ARTS[:-1], k):
            for writes in [(w,) for w in ARTS] + [("ThinQ", "Strips"), ("ThinQ", "Bands"), ("ThinQ", "Arena")]:
                if set(reads) & set(writes) or min(map(ARTS.index, writes)) < min(map(ARTS.index, reads)):
                    continue
                s = [r.saved(reads, writes) for r in (pf, di)]
                b = [s[0] - pf.bar, s[1] - di.bar]
                if max(s) <= 0.01:
                    continue
                unit = max((UNIT[a] for a in reads), key=N.get)
                rows.append(dict(reads=reads, writes=writes, possible=possible(reads, writes, small), budget_pf=round(b[0], 2),
                                 budget_direct=round(b[1], 2), unit=unit, ns_per_unit=round(b[0] * 1e6 / N[unit], 2)))
    # a hole that reads more for the same budget says nothing new
    for r in rows:
        r["minimal"] = not any(q is not r and q["possible"] and set(q["reads"]) < set(r["reads"]) and set(q["writes"]) >= set(r["writes"])
                               and q["budget_pf"] >= r["budget_pf"] for q in rows)
    out["holes"] = sorted(rows, key=lambda r: (not r["possible"], -r["budget_pf"]))

    # controls. Prices of the bodies are the records' own (#3940's VM laps, #3993's local ratios).
    h = next(r for r in rows if r["reads"] == ("Syms",) and r["writes"] == ("ThinQ", "Strips"))
    body = pf.ms["mtf"] * 97 / 69 + pf.ms["pass1"] * 0.5 / 70.8
    out["control_3940"] = dict(possible=h["possible"], budget=h["budget_pf"], body=round(body, 2), affordable=h["possible"] and body < h["budget_pf"])
    c = {}
    for arm, cut, cost in (("strict_rise", 0.3939, (8.77, 10.08)), ("two_range", 0.1731, (6.99, 6.78))):
        # fewer retained rows: Pass 1 free, wire and chase fall with the rows
        b = di.ms["pass1"] + cut * (di.ms["wire"] + di.ms["chase"]) - di.bar
        c[arm] = dict(budget_ns_per_run=round(b * 1e6 / N["runs"], 2), body_ns_per_run=cost, rejected=min(cost) > b * 1e6 / N["runs"])
    out["control_3993"] = c
    p = next(r for r in rows if r["reads"] == ("Strips",) and r["writes"] == ("Bands",))
    out["nested_composition"] = dict(budget=p["budget_pf"], body_vm_ratio_scaled=round(1.9517 * sum(pf.ms[k] for k in ("arena", "eliminate", "seal")), 2))
    # Part 2 (PLAN.md): links -> output, floors charged; counts from results/links-adjacent-copies.txt
    # and links/copy_parse_bound.py (LZ77 42.5 bytes a phrase on 12 pieces)
    lo = next(x for x in rows if x["reads"] == ("Links",) and x["writes"] == ("Output",))
    part2 = {}
    m = N["m"]
    cand = {"A_adjacent_written": dict(chased=18_229_503, spelled=16_564_478, n_copies=1_665_025, copied_bytes=72_149_513),
            "A_twelve_lanes": dict(chased=18_447_273, spelled=16_797_788, n_copies=1_649_485, copied_bytes=70_711_691),
            # the copies a decoder can follow (census/src/bin/twins.rs): ranks x, x + 1 with one word and
            # consecutive links at every step; A and B follow full rows, which Open does not hold
            "T_twin_text": dict(chased=18_915_237, spelled=18_416_491, n_copies=498_746, copied_bytes=53_533_163),
            "T_twin_lanes": dict(chased=20_188_594, spelled=19_771_306, n_copies=417_288, copied_bytes=44_441_545),
            "B_adjacent_either_side": dict(chased=13_674_354, spelled=10_881_903, n_copies=2_792_451, copied_bytes=114_002_115),
            "C_lz77_oracle": dict(chased=0, spelled=0, n_copies=round(N["n"] / 42.5), copied_bytes=N["n"], oracle=True)}
    for name, r in (("par_fused", pf), ("direct", di)):
        f = floors(r)
        budget = (lo["budget_pf"] if name == "par_fused" else lo["budget_direct"]) - sum(f.values())
        row = {"floors": {k: round(v, 2) for k, v in f.items()}, "budget_after_floors": round(budget, 2), "bar": round(r.bar, 2)}
        for cn, a in cand.items():
            absorbed = m - a["chased"]
            saved, added, net = copies(r, absorbed=absorbed, **a)
            row[cn] = dict(saved=saved, added=added, net=net, clears_bar=net > r.bar)
        # beyond the frozen scheme, for the twins: every twin test (failed ones too) at an L1 gather, a
        # twin bit and a rank-to-visit scatter per row in wiring, and each copy as a variable long copy
        # from L3 rather than a hot 64-byte one
        tests = {"T_twin_text": 25_108_919, "T_twin_lanes": 17_782_360}
        for cn, t in tests.items():
            a = cand[cn]
            extra = (t * ns("rand_hop_mlp_open_l1") - (m - a["chased"]) * 8 * ns("seq_read_l1l2_byte")
                     + 2 * m * ns("wire_row")
                     + a["n_copies"] * (ns("word_copy_long_exit") + ns("rand_hop_mlp_open_l3") - ns("word_copy_le64_avx2"))) / 1e6
            row[cn]["full_charge_net"] = round(row[cn]["net"] - extra, 2)
        part2[name] = row
    out["part2_links_output"] = part2
    out["part2_passes"] = [c for c in cand if c.startswith("T") and part2["direct"][c]["clears_bar"]]
    (HERE / "results").mkdir(exist_ok=True)
    (HERE / "results/holes.json").write_text(json.dumps(out, indent=1) + "\n")
    print(json.dumps({k: v for k, v in out.items() if k != "holes"}, indent=1))
    ok = [r for r in rows if r["possible"]]
    print(len(rows), "holes,", len(ok), "possible,", sum(r["budget_pf"] > 0 for r in ok), "possible with budget")
    for r in out["holes"]:
        if r["budget_pf"] > 0 and (r["minimal"] or not r["possible"]):
            print(f'{"+".join(r["reads"]):18} -> {"+".join(r["writes"]):14} {"yes" if r["possible"] else "NO ":3} pf {r["budget_pf"]:7.2f} direct {r["budget_direct"]:7.2f} ms  {r["ns_per_unit"]:7.2f} ns/{r["unit"]}')
    if not (out["control_3940"]["affordable"] and all(a["rejected"] for a in c.values())):
        sys.exit("a control failed: no budget above can be used")


if __name__ == "__main__":
    main()
