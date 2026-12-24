#!/usr/bin/env python3
"""Price a hypothetical body against a hole and against 10 GB/s (build-free; read-only use of plan.py).

Usage (python3, any cwd):
  python3 price_body.py                      # self-check + the worked example of map/prices.md
  from price_body import body_ms, hole, verdict
  body = {"rand_hop_mlp_open_l3": 15_141_602, "word_copy_chunk32_byte": 209_697_662}   # atlas primitive -> count x1
  verdict(("Runs",), ("Output",), body, custom_ms={"settle": 14.50})

Rules: counts are x1 (Wikidata x1, 233 Open blocks); primitive prices are i9-prices.json atlas_primitives
ns_10t on 10T routes (CostPlanner.price_ops_ms_x1); `custom_ms` is for terms priced elsewhere (label them).
Budgets: map/prices/holes.json (= holes.py at e7c6cb45, sha256 e99e340b...). The 10 GB/s line uses
plan.py predict (0.5.35) with the replaced stages zeroed and the body as extra ms, overlap alpha applied.
"""
import json, pathlib, sys, io, contextlib
HERE = pathlib.Path(__file__).resolve().parent
ROOT = pathlib.Path('/home/user/mibz2')
sys.path.insert(0, str(ROOT / 'research/cost-map'))
with contextlib.redirect_stderr(io.StringIO()):
    from plan import CostPlanner, IdeaSpec  # noqa: E402
P = CostPlanner(release='0.5.35')
HOLES = json.loads((HERE / 'holes.json').read_text())
# holes.py STAGES (holes.py:110-112): op -> cost-map stages
OPSTAGES = {"scan+huffman": ["magic_scan", "huffman_scan"], "mtf": ["mtf_rle2"], "pass1": ["pass1"],
            "arena": ["elim_construct"], "eliminate": ["elimination"], "seal": ["elim_seal"], "wire": ["wiring"],
            "chase": ["chase_or_walk"], "spell+check": ["spell_settle", "spelling", "rle1", "crc"]}
CHAIN = list(OPSTAGES)
# which ops a hole replaces (reads -> writes), by the linear chain of holes.py:103-108
PRODUCES = {"Syms": "scan+huffman", "Runs": "mtf", "ThinQ": "pass1", "Strips": "pass1", "Arena": "arena",
            "Induced": "eliminate", "Bands": "seal", "Links": "wire", "Tour": "chase", "Output": "spell+check"}
ROUTE = {"par_fused": "10t_par_fused", "direct": "10t_direct"}
TARGET_WALL_X4 = 83.8800784  # 10 GB/s on Wikidata x4 (i9-floors.json baseline_x4.10gbs_target_wall_ms)


def hole(reads, writes):
    for r in HOLES['holes']:
        if tuple(r['reads']) == tuple(reads) and tuple(r['writes']) == tuple(writes):
            return r
    raise KeyError((reads, writes))


def replaced_ops(reads, writes):
    start = max(CHAIN.index(PRODUCES[a]) for a in reads if a != "RawRuns") + 1 if any(a != "RawRuns" for a in reads) else 0
    end = max(CHAIN.index(PRODUCES[w]) for w in writes)
    return CHAIN[start:end + 1]


FLOORS = {r: HOLES['part2_links_output'][r]['floors'] for r in ('par_fused', 'direct')}  # holes.py:154-161


def body_ms(ops_x1, route='par_fused', custom_ms=None, writes_output=False):
    """custom_ms: {name: ms} for both routes, or {'par_fused': {...}, 'direct': {...}}.
    writes_output on 'direct' adds the fresh-output first-touch floor (holes.py floors(), 41.34 ms x1)."""
    tot, parts = P.price_ops_ms_x1(ops_x1, ROUTE[route]) if ops_x1 else (0.0, {})
    cm = custom_ms or {}
    if 'par_fused' in cm or 'direct' in cm:
        cm = cm.get(route, {})
    if writes_output and route == 'direct':
        cm = {**cm, 'first_touch_floor': FLOORS['direct']['first_touch']}
    for k, v in cm.items():
        parts['custom:' + k] = v
        tot += v
    return tot, parts


def wall(route, zero_stages, extra_x1):
    mode = ROUTE[route]
    tbl = P._base_stage_table(mode)
    idea = IdeaSpec(name='body', price_abs_ns={s: 0.0 for s in zero_stages if s in tbl}, extra_ms_x1=extra_x1)
    with contextlib.redirect_stderr(io.StringIO()):
        p = P.predict(idea, mode)
    return p['baseline']['wall_ms'], p['predicted']['wall_ms'], p['predicted'].get('gb_s')


def ten_gbs_body_cap(route, zero_stages):
    """largest body ms x1 that still reaches 10 GB/s (bisection on plan.py's wall)"""
    lo, hi = 0.0, 400.0
    if wall(route, zero_stages, 0.0)[1] > TARGET_WALL_X4:
        return None
    for _ in range(40):
        mid = (lo + hi) / 2
        (lo, hi) = (mid, hi) if wall(route, zero_stages, mid)[1] <= TARGET_WALL_X4 else (lo, mid)
    return lo


def verdict(reads, writes, ops_x1, custom_ms=None, quiet=False):
    h = hole(reads, writes)
    ops = replaced_ops(reads, writes)
    stages = [s for o in ops for s in OPSTAGES[o]]
    out = {"hole": f"{'+'.join(reads)} -> {'+'.join(writes)}", "replaces": ops, "possible": h['possible']}
    for route in ('par_fused', 'direct'):
        b, parts = body_ms(ops_x1, route, custom_ms, writes_output='Output' in writes)
        budget = h['budget_pf'] if route == 'par_fused' else h['budget_direct']
        w0, w1, gbs = wall(route, stages, b)
        cap = ten_gbs_body_cap(route, stages)
        out[route] = dict(body_ms_x1=round(b, 2), budget_ms_x1=budget, margin_ms_x1=round(budget - b, 2),
                          clears_bar=b < budget, wall_x4_base=round(w0, 2), wall_x4_body=round(w1, 2), gb_s=round(gbs, 2) if gbs else None,
                          ten_gbs_body_cap_ms_x1=round(cap, 2) if cap is not None else None,
                          parts={k: round(v, 2) for k, v in parts.items()})
    if not quiet:
        print(json.dumps(out, indent=1))
    return out


if __name__ == '__main__':
    # self-check: the hole budget = sum of replaced stage ms x1 - 3% bar (holes.py:136-142, 217-218)
    st = {r: {k: v for k, v in HOLES['routes'][r]['stages'].items()} for r in ('par_fused', 'direct')}
    for (rd, wr) in ((("Runs",), ("Output",)), (("Links",), ("Output",)), (("Tour",), ("Output",)), (("ThinQ", "Bands"), ("Output",))):
        h = hole(rd, wr)
        for r in ('par_fused', 'direct'):
            s = sum(st[r][o] for o in replaced_ops(rd, wr)) - HOLES['routes'][r]['bar_ms_x1']
            key = 'budget_pf' if r == 'par_fused' else 'budget_direct'
            assert abs(s - h[key]) < 0.02, (rd, wr, r, s, h[key])
    print("self-check: budgets = sum(replaced stages) - bar, OK")
    # worked example (map/prices.md section 6): per maximal L-run one MLP L3 gather + one mispredict,
    # per output byte a 32 B-chunk copy, settle = the par_fused model's own RLE1+CRC share
    n, r = 209_697_662, 15_141_602
    ex = {"rand_hop_mlp_open_l3": r, "branch_miss": r, "word_copy_chunk32_byte": n}
    settle = {"par_fused": {"settle_rle1_crc_fused (0.24 x spell_settle)": 0.24 * 60.427},
              "direct": {"settle_rle1+crc (direct stages)": 3.628 + 12.752}}
    verdict(("Runs",), ("Output",), ex, custom_ms=settle)
    # 10 GB/s body caps for the principal holes (body ms x1 incl. its own floors)
    for rd, wr in ((("Runs",), ("Output",)), (("ThinQ", "Strips"), ("Output",)), (("ThinQ", "Bands"), ("Output",)),
                   (("Links",), ("Output",)), (("Tour",), ("Output",)), (("Runs",), ("Links",)), (("Runs",), ("Tour",)),
                   (("Strips",), ("Bands",))):
        stages = [s for o in replaced_ops(rd, wr) for s in OPSTAGES[o]]
        h = hole(rd, wr)
        caps = {r: ten_gbs_body_cap(r, stages) for r in ('par_fused', 'direct')}
        print(f"10GB/s cap {'+'.join(rd):12} -> {'+'.join(wr):7} replaced pf {HOLES['routes']['par_fused']['bar_ms_x1'] + h['budget_pf']:7.2f} "
              f"bar-budget pf {h['budget_pf']:7.2f} cap pf {caps['par_fused'] if caps['par_fused'] is not None else float('nan'):7.2f} | "
              f"replaced di {HOLES['routes']['direct']['bar_ms_x1'] + h['budget_direct']:7.2f} bar-budget di {h['budget_direct']:7.2f} "
              f"cap di {caps['direct'] if caps['direct'] is not None else float('nan'):7.2f}")
