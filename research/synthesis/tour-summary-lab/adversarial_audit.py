#!/usr/bin/env python3
"""Independent adversarial audit of research/synthesis/tour-summary-lab/.

Strictly read-only with respect to existing lab files. Cross-checks every claim against:
  - research/synthesis/cut-cocycle-decoder/cutglue.py (independent RLE1 / TwoTrackNF oracle)
  - independent BWT + TourGraph semantics
  - research/cost-map/results/block-costs.tsv (all 233 Open Wikidata blocks)
  - research/cost-map/results/i9-prices.json (calibrated i9-10900K anchors)

Outputs structured JSON report to results/iter4_audit/audit_report.json.
"""

from __future__ import annotations

import ast
import csv
import importlib.util
import itertools
import json
import math
import random
import statistics
import sys
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple

LAB_DIR = Path(__file__).resolve().parent
REPO_ROOT = LAB_DIR.parents[2]
CUTGLUE_PATH = REPO_ROOT / "research" / "synthesis" / "cut-cocycle-decoder" / "cutglue.py"
BLOCK_COSTS_PATH = REPO_ROOT / "research" / "cost-map" / "results" / "block-costs.tsv"
I9_PRICES_PATH = REPO_ROOT / "research" / "cost-map" / "results" / "i9-prices.json"

sys.path.insert(0, str(LAB_DIR))


def _load_cutglue():
    spec = importlib.util.spec_from_file_location("cutglue_ref", str(CUTGLUE_PATH))
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


cutglue = _load_cutglue()

import grammar  # noqa: E402
import morita  # noqa: E402
import oracle  # noqa: E402
import pricing  # noqa: E402
import autolifter  # noqa: E402

ALL_1025_STATES: List[Optional[Tuple[int, int]]] = [None] + [
    (c, r) for c in range(256) for r in (1, 2, 3, 4)
]


# ===========================================================================
# Independent helper evaluators (do not share code with lab)
# ===========================================================================

def indep_has_quartet(data: bytes) -> bool:
    for i in range(len(data) - 3):
        if data[i] == data[i + 1] == data[i + 2] == data[i + 3]:
            return True
    return False


def pack_qf4_28bit(data: bytes) -> Tuple[int, int]:
    """Pack a non-empty quartet-free byte string into (byte_len: u32, packed: u28).

    Bit layout (28 bits):
      bits  0..7 : head_byte (8b)
      bits  8..15: next_after_head_byte (8b, 0 if is_mono)
      bits 16..23: tail_byte (8b)
      bits 24..25: head_run_cap3 (2b, 1..3; 0 reserved for empty)
      bits 26..27: tail_run_cap3 (2b, 1..3; 0 reserved for empty)
    """
    L = len(data)
    if L == 0:
        return (0, 0)
    assert not indep_has_quartet(data)
    a = data[0]
    h = 1
    while h < L and data[h] == a:
        h += 1
    is_mono = (L == h)
    next_b = 0 if is_mono else data[h]
    tail_b = data[-1]
    t = 1
    i = L - 2
    while i >= 0 and data[i] == tail_b:
        t += 1
        i -= 1
    assert 1 <= h <= 3 and 1 <= t <= 3
    word = a | (next_b << 8) | (tail_b << 16) | (h << 24) | (t << 26)
    assert 0 <= word < (1 << 28)
    return (L, word)


def unpack_qf4_28bit_to_tuple(L: int, word: int) -> Tuple[Any, ...]:
    if L == 0:
        return ("empty",)
    a = word & 0xFF
    next_b = (word >> 8) & 0xFF
    tail_b = (word >> 16) & 0xFF
    h = (word >> 24) & 0x3
    t = (word >> 26) & 0x3
    is_mono = (L == h)
    return ("qf4", L, a, next_b, tail_b, h, t, is_mono)


def _as_twotrack(x: Tuple[Any, ...]) -> Tuple[Any, ...]:
    if x[0] == "qf4":
        return grammar.qf4_promote_to_twotrack(x)
    return x


# ===========================================================================
# AUDIT 1: QF4 Exactness & 28-bit Packing Audit (against cutglue.py)
# ===========================================================================

def audit_1_qf4_and_packing() -> Dict[str, Any]:
    bugs: List[Dict[str, Any]] = []
    caveats: List[str] = []

    # 1A. Build adversarial QF word suite
    edge_bytes = [0, 1, 2, 254, 255]
    adv_qf_words: List[bytes] = []

    # All monochrome lengths 1..3 over edge_bytes
    for b in edge_bytes:
        for L in (1, 2, 3):
            adv_qf_words.append(bytes([b]) * L)

    # All QF words of length 1..5 over {0, 1, 255}
    for L in range(1, 6):
        for tup in itertools.product((0, 1, 255), repeat=L):
            w = bytes(tup)
            if not indep_has_quartet(w):
                adv_qf_words.append(w)

    # Targeted lengths 1..10 covering L=h+1, L=h+t, L=h+t+1, next_b==tail_b, next_b!=tail_b, edge bytes
    targeted = [
        bytes([0, 1]), bytes([0, 0, 1]), bytes([0, 0, 0, 1]),
        bytes([0, 1, 1]), bytes([0, 1, 1, 1]),
        bytes([0, 0, 1, 1]), bytes([0, 0, 1, 1, 1]),
        bytes([0, 0, 0, 1, 1]), bytes([0, 0, 0, 1, 1, 1]),
        bytes([0, 1, 2, 1]), bytes([0, 1, 2, 1, 1]), bytes([0, 1, 2, 1, 1, 1]),
        bytes([0, 0, 1, 2, 1]), bytes([0, 0, 0, 1, 2, 1, 1, 1]),
        bytes([255, 0]), bytes([255, 255, 0]), bytes([255, 255, 255, 0]),
        bytes([255, 0, 0]), bytes([255, 0, 0, 0]),
        bytes([255, 255, 0, 254, 0, 0, 0]),
        bytes([254, 254, 254, 0, 255, 1, 2, 254, 254, 254]),
        bytes([1, 0, 1, 0, 1, 0, 1, 0, 1, 0]),
        bytes([0, 0, 0, 255, 255, 255, 0, 0, 0, 255]),
        bytes([2, 2, 0, 1, 2, 254, 255, 0, 0, 0]),
        bytes([0, 255, 0, 0, 255, 255, 0, 0, 0, 1]),
    ]
    for w in targeted:
        assert not indep_has_quartet(w)
        adv_qf_words.append(w)

    # Deduplicate preserving order
    adv_qf_words = list(dict.fromkeys(adv_qf_words))

    all_1025_eval_checks = 0
    promote_nf_direct_checks = 0
    pack28_checks = 0
    eager_unrle_checks = 0

    for w in adv_qf_words:
        w_list = list(w)
        q = grammar.qf4_of_bytes(w)
        if q is None:
            bugs.append({"area": "qf4_of_bytes", "word": w.hex(), "error": "returned None on QF word"})
            continue

        # 28-bit packing round-trip check (also checks L2b sufficiency!)
        L_p, u28 = pack_qf4_28bit(w)
        q_unpacked = unpack_qf4_28bit_to_tuple(L_p, u28)
        if q_unpacked != q:
            bugs.append({"area": "pack_28bit", "word": w.hex(), "q": repr(q), "unpacked": repr(q_unpacked)})
        pack28_checks += 1

        # Exact structural equality between qf4_promote_to_twotrack and cutglue.nf_direct
        nf_prom = grammar.qf4_promote_to_twotrack(q)
        nf_ref = cutglue.nf_direct(w_list)
        if nf_prom != nf_ref:
            bugs.append({
                "area": "qf4_promote_to_twotrack",
                "word": w.hex(),
                "promoted": repr(nf_prom),
                "cutglue_nf_direct": repr(nf_ref),
            })
        promote_nf_direct_checks += 1

        # Exhaustive check across ALL 1,025 RLE1 states
        for st in ALL_1025_STATES:
            ref_res = cutglue.run(st, w_list)
            qf4_res = grammar.qf4_eval(q, st)
            prom_res = cutglue.nf_eval(nf_prom, st)
            if qf4_res != ref_res or prom_res != ref_res:
                bugs.append({
                    "area": "qf4_eval_1025",
                    "word": w.hex(),
                    "state": repr(st),
                    "qf4": repr(qf4_res),
                    "prom": repr(prom_res),
                    "cutglue_run": repr(ref_res),
                })
                break
            all_1025_eval_checks += 1

        # Cross-check eager_decode, unrle_scalar, oracle.unrle_complete
        ed_out, ed_err = cutglue.eager_decode(w_list)
        sc_out, sc_err = cutglue.unrle_scalar(w_list)
        or_out = oracle.unrle_complete(w)
        assert ed_err is None and sc_err is None and ed_out == sc_out == list(w) and or_out == w
        eager_unrle_checks += 1

    # 1B. Check empty string & is_mono == (byte_len == head_run_cap3) edge case + next_after_head_byte encoding
    q_empty = grammar.qf4_of_bytes(b"")
    assert q_empty == ("empty",)
    empty_1025_ok = all(grammar.qf4_eval(q_empty, st) == (st, 0) for st in ALL_1025_STATES)
    empty_promote_ok = (grammar.qf4_promote_to_twotrack(q_empty) == ("empty",))
    empty_compose_ok = (
        grammar.qf4_compose_closed(q_empty, grammar.qf4_of_bytes(b"a")) == grammar.qf4_of_bytes(b"a")
        and grammar.qf4_compose_closed(grammar.qf4_of_bytes(b"a"), q_empty) == grammar.qf4_of_bytes(b"a")
        and grammar.rle_hybrid_compose(q_empty, grammar.rle_hybrid_of_bytes(b"aaaa")) == grammar.rle_hybrid_of_bytes(b"aaaa")
        and grammar.rle_hybrid_compose(grammar.rle_hybrid_of_bytes(b"aaaa"), q_empty) == grammar.rle_hybrid_of_bytes(b"aaaa")
    )
    # Check what happens on empty segment with naive is_mono == (byte_len == head_run_cap3)
    g_e = oracle.TourGraph("tmp_empty", (0,), (b"",), allow_empty_words=True)
    seg_e = oracle.TourSegment(g_e, 0, 1)
    empty_byte_len = grammar.ATOMS["byte_len"].eval_fn(seg_e)
    empty_h3 = grammar.ATOMS["head_run_cap3"].eval_fn(seg_e)
    empty_next = grammar.ATOMS["next_after_head_byte"].eval_fn(seg_e)
    empty_head = grammar.ATOMS["head_byte"].eval_fn(seg_e)
    empty_is_mono_short = grammar.ATOMS["is_mono_short"].eval_fn(seg_e)
    naive_eq_on_empty = (empty_byte_len == empty_h3)  # True (0 == 0) even though empty is NOT monochrome!

    # Check next_after_head_byte cardinality (257 values: -1..255!)
    g_mono = oracle.TourGraph("tmp_mono", (0,), (b"\x00",))
    seg_mono = oracle.TourSegment(g_mono, 0, 1)
    mono_next_atom = grammar.ATOMS["next_after_head_byte"].eval_fn(seg_mono)  # -1!
    g_zero_next = oracle.TourGraph("tmp_zn", (0,), (b"\x01\x00",))
    seg_zn = oracle.TourSegment(g_zero_next, 0, 1)
    zn_next_atom = grammar.ATOMS["next_after_head_byte"].eval_fn(seg_zn)  # 0!

    caveats.append(
        f"Empty-segment guard required for L2b/QF4 28-bit packing: on b'', byte_len==head_run_cap3 is "
        f"{naive_eq_on_empty} (0==0), while is_mono_short is {empty_is_mono_short}; implementations MUST guard "
        f"L==0 (or h==0 sentinel) before computing is_mono=(L==h). Also cutglue.nf_direct assumes nonempty words."
    )
    caveats.append(
        f"grammar.ATOMS['next_after_head_byte'] returns -1 on monochrome/empty segments (257 distinct values, "
        f">8 bits, e.g. b'\\x00'->{mono_next_atom} vs b'\\x01\\x00'->{zn_next_atom}) while charging summary_bits=8. "
        f"Packing next_b as 8 bits (0 when is_mono) is lossless ONLY because (byte_len, head_run_cap3) already "
        f"determine is_mono=(L==h) for L>=1; standalone use of next_after_head_byte without is_mono/L would require 9 bits."
    )

    # Check L2b sufficiency across ALL 1,025 states: no two distinct QF words with same L2b 6-tuple can differ on any of 1,025 states
    l2b_buckets: Dict[Tuple[int, ...], bytes] = {}
    l2b_collision_failures = 0
    for w in adv_qf_words:
        L_p, u28 = pack_qf4_28bit(w)
        # Packed L2b key: (byte_len, head_byte, next_b_packed_0_if_mono, tail_byte, h, t)
        key = (L_p, u28)
        if key in l2b_buckets:
            w_prev = l2b_buckets[key]
            # Verify identical behavior on ALL 1,025 states!
            for st in ALL_1025_STATES:
                if cutglue.run(st, list(w)) != cutglue.run(st, list(w_prev)):
                    l2b_collision_failures += 1
                    bugs.append({
                        "area": "L2b_1025_collision",
                        "w1": w_prev.hex(),
                        "w2": w.hex(),
                        "state": repr(st),
                    })
                    break
        else:
            l2b_buckets[key] = w

    # 1C. Randomized fuzzing: 15,000 random pairs + 10,000 random triples + 1,000 nested 5..10 chains
    rng = random.Random(20261229)

    def rand_word(allow_empty: bool = False) -> bytes:
        mode = rng.random()
        if allow_empty and mode < 0.03:
            return b""
        if mode < 0.25:
            # Small alphabet (0, 1, 2, 254, 255) -> heavy seam quartets & edge bytes!
            alpha = [0, 1, 2, 254, 255]
            L = rng.randint(1, 10)
            return bytes(rng.choice(alpha) for _ in range(L))
        if mode < 0.45:
            # Monochrome 1..6 over full 0..255
            b = rng.randint(0, 255)
            return bytes([b]) * rng.randint(1, 6)
        if mode < 0.65:
            # Full 0..255 with deliberate quartet injection or near-quartet boundary
            b = rng.randint(0, 255)
            L = rng.randint(1, 12)
            arr = [rng.randint(0, 255) for _ in range(L)]
            if L >= 2:
                arr[0] = b
                arr[1] = b
            if L >= 4 and rng.random() < 0.5:
                arr[-1] = b
                arr[-2] = b
            return bytes(arr)
        # Uniform random over full 0..255
        L = rng.randint(1, 20)
        return bytes(rng.randint(0, 255) for _ in range(L))

    pair_checks = 0
    seam_quartet_pairs = 0
    qf_closed_pairs = 0
    for _ in range(15000):
        w1 = rand_word(allow_empty=True)
        # Deliberately create seam quartets ~30% of the time
        if w1 and rng.random() < 0.30:
            tb = w1[-1]
            w2 = bytes([tb]) * rng.randint(1, 3) + rand_word(allow_empty=True)
        else:
            w2 = rand_word(allow_empty=True)
        w12 = w1 + w2

        h1 = grammar.rle_hybrid_of_bytes(w1)
        h2 = grammar.rle_hybrid_of_bytes(w2)
        h12 = grammar.rle_hybrid_compose(h1, h2)

        # Check qf4_compose_closed when both QF
        if h1[0] == "qf4" and h2[0] == "qf4":
            qc = grammar.qf4_compose_closed(h1, h2)
            has_q = indep_has_quartet(w12)
            if has_q:
                seam_quartet_pairs += 1
                if qc is not None:
                    bugs.append({"area": "qf4_compose_closed_missed_quartet", "w1": w1.hex(), "w2": w2.hex()})
            else:
                qf_closed_pairs += 1
                if qc != grammar.qf4_of_bytes(w12):
                    bugs.append({"area": "qf4_compose_closed_mismatch", "w1": w1.hex(), "w2": w2.hex()})

        # Check against cutglue.nf_direct & cutglue.nf_compose & cutglue.run
        if w12:
            nf12_ref = cutglue.nf_direct(list(w12))
            if _as_twotrack(h12) != nf12_ref:
                bugs.append({
                    "area": "hybrid_compose_vs_cutglue_nf",
                    "w1": w1.hex(),
                    "w2": w2.hex(),
                    "got": repr(h12),
                    "ref": repr(nf12_ref),
                })
            # Check all 5 canonical reps + 2 random states
            b0 = w12[0]
            probe_sts = list(cutglue.reps(b0)) + [(rng.randint(0, 255), rng.randint(1, 4)) for _ in range(2)]
            for st in probe_sts:
                if grammar.rle_hybrid_eval(h12, st) != cutglue.run(st, list(w12)):
                    bugs.append({
                        "area": "hybrid_eval_vs_cutglue_run",
                        "w1": w1.hex(),
                        "w2": w2.hex(),
                        "state": repr(st),
                    })
                    break
            # Check eager_decode vs unrle_scalar vs oracle.unrle_complete
            ed_o, ed_e = cutglue.eager_decode(list(w12))
            sc_o, sc_e = cutglue.unrle_scalar(list(w12))
            or_o = oracle.unrle_complete(w12)
            assert (ed_o, ed_e) == (sc_o, sc_e)
            if ed_e is not None:
                assert or_o is None
            else:
                assert list(or_o) == ed_o
        else:
            assert h12 == ("empty",)
        pair_checks += 1

    triple_assoc_checks = 0
    for _ in range(10000):
        w1 = rand_word(allow_empty=True)
        w2 = rand_word(allow_empty=True)
        w3 = rand_word(allow_empty=True)
        if w1 and rng.random() < 0.25:
            w2 = bytes([w1[-1]]) * rng.randint(1, 3) + w2
        if w2 and rng.random() < 0.25:
            w3 = bytes([w2[-1]]) * rng.randint(1, 3) + w3
        h1 = grammar.rle_hybrid_of_bytes(w1)
        h2 = grammar.rle_hybrid_of_bytes(w2)
        h3 = grammar.rle_hybrid_of_bytes(w3)
        lhs = grammar.rle_hybrid_compose(grammar.rle_hybrid_compose(h1, h2), h3)
        rhs = grammar.rle_hybrid_compose(h1, grammar.rle_hybrid_compose(h2, h3))
        if lhs != rhs:
            bugs.append({
                "area": "hybrid_associativity",
                "w1": w1.hex(),
                "w2": w2.hex(),
                "w3": w3.hex(),
                "lhs": repr(lhs),
                "rhs": repr(rhs),
            })
        # Also verify exact match with cutglue.nf_direct(w1+w2+w3)
        w123 = w1 + w2 + w3
        if w123:
            if _as_twotrack(lhs) != cutglue.nf_direct(list(w123)):
                bugs.append({"area": "triple_vs_cutglue", "w123": w123.hex()})
        triple_assoc_checks += 1

    chain_checks = 0
    for _ in range(1000):
        k = rng.randint(5, 10)
        ws = [rand_word(allow_empty=True) for _ in range(k)]
        # Inject seam runs
        for i in range(k - 1):
            if ws[i] and rng.random() < 0.25:
                ws[i + 1] = bytes([ws[i][-1]]) * rng.randint(1, 3) + ws[i + 1]
        hs = [grammar.rle_hybrid_of_bytes(w) for w in ws]
        # Left fold
        acc_l = ("empty",)
        for h in hs:
            acc_l = grammar.rle_hybrid_compose(acc_l, h)
        # Right fold
        acc_r = ("empty",)
        for h in reversed(hs):
            acc_r = grammar.rle_hybrid_compose(h, acc_r)
        # Balanced tree fold
        cur = list(hs)
        while len(cur) > 1:
            nxt = []
            for i in range(0, len(cur), 2):
                if i + 1 < len(cur):
                    nxt.append(grammar.rle_hybrid_compose(cur[i], cur[i + 1]))
                else:
                    nxt.append(cur[i])
            cur = nxt
        acc_t = cur[0]
        full = b"".join(ws)
        if not (acc_l == acc_r == acc_t):
            bugs.append({"area": "chain_fold_mismatch", "ws": [w.hex() for w in ws]})
        if full:
            if _as_twotrack(acc_t) != cutglue.nf_direct(list(full)):
                bugs.append({"area": "chain_vs_cutglue", "full": full.hex()})
        chain_checks += 1

    return {
        "adversarial_qf_words_tested": len(adv_qf_words),
        "all_1025_state_eval_checks": all_1025_eval_checks,
        "promote_vs_cutglue_nf_direct_checks": promote_nf_direct_checks,
        "pack28_roundtrip_checks": pack28_checks,
        "l2b_1025_collision_failures": l2b_collision_failures,
        "eager_vs_unrle_scalar_checks": eager_unrle_checks,
        "empty_string_checks_ok": bool(empty_1025_ok and empty_promote_ok and empty_compose_ok),
        "fuzz_pair_checks": pair_checks,
        "fuzz_seam_quartet_pairs": seam_quartet_pairs,
        "fuzz_qf_closed_pairs": qf_closed_pairs,
        "fuzz_triple_associativity_checks": triple_assoc_checks,
        "fuzz_chain_5_to_10_checks": chain_checks,
        "bugs_found": bugs,
        "caveats": caveats,
    }


# ===========================================================================
# AUDIT 2: Morita Weak Right Inverse Audit
# ===========================================================================

def audit_2_morita() -> Dict[str, Any]:
    bugs: List[Dict[str, Any]] = []
    caveats: List[str] = []

    # 2A. QF3 exhaustive edge cases
    qf3_alpha = [0, 1, 2, 254, 255]
    qf3_states: List[Tuple[Any, ...]] = [("empty",), ("Q",)]
    # Monochrome 1..3
    for a in qf3_alpha:
        for h in (1, 2, 3):
            qf3_states.append(("QF", a, h, a, h, True))
    # Non-monochrome a==b and a!=b
    for a in [0, 1, 255]:
        for b in [0, 1, 255]:
            for h in (1, 2, 3):
                for t in (1, 2, 3):
                    qf3_states.append(("QF", a, h, b, t, False))

    qf3_wri_checks = 0
    for q in qf3_states:
        wri = morita.qf3_weak_right_inverse(q)
        qr = morita.qf3_eval_rightwards(wri)
        ql = morita.qf3_eval_leftwards(wri)
        if qr != q or ql != q:
            bugs.append({"area": "qf3_wri", "q": repr(q), "wri": wri.hex(), "qr": repr(qr), "ql": repr(ql)})
        qf3_wri_checks += 1

    # QF3 pair homomorphism & associativity on edge states
    qf3_pair_checks = 0
    qf3_sample = qf3_states[:60]
    for q1 in qf3_sample:
        w1 = morita.qf3_weak_right_inverse(q1)
        for q2 in qf3_sample:
            w2 = morita.qf3_weak_right_inverse(q2)
            got = morita.qf3_morita_combine(q1, q2)
            exp = morita.qf3_eval_rightwards(w1 + w2)
            if got != exp:
                bugs.append({"area": "qf3_combine", "q1": repr(q1), "q2": repr(q2), "got": repr(got), "exp": repr(exp)})
            qf3_pair_checks += 1

    # Note: max_wri_literal_bytes for QF3 when a==b and h=3, t=3 is 3 + 1 + 3 = 7 bytes!
    # Check morita_verification.json which reported max_wri_literal_bytes = 6 because words_1_6 only went up to length 6!
    wri_a3_sep_a3 = morita.qf3_weak_right_inverse(("QF", 0, 3, 0, 3, False))
    assert len(wri_a3_sep_a3) == 7
    caveats.append(
        f"morita_verification.json reports max_wri_literal_bytes=6 (from words of len 1..6), whereas the true "
        f"worst-case QF3 WRI length is 7 bytes (e.g. a=b, h=3, t=3 -> a^3 ++ sep ++ a^3 = {wri_a3_sep_a3.hex()}, len 7, "
        f"matching the docstring comment '<= 7 B')."
    )

    # 2B. Exhaustive QF4 symbolic WRI & morita_combine across edge cases (a, next_b, tail_b in {0, 1, 2, 255})
    qf4_edge_alpha = [0, 1, 2, 255]
    valid_qf4_states: List[Tuple[Any, ...]] = [("empty",)]
    # Monochrome 1..3
    for a in qf4_edge_alpha:
        for h in (1, 2, 3):
            valid_qf4_states.append(("qf4", h, a, 0, a, h, h, True))
    # Non-monochrome across all valid gap cases:
    #   Case 1: L = h + 1 (next_b == tail_b, t = 1)
    #   Case 2: L = h + t (next_b == tail_b, t in {2, 3})
    #   Case 3: L = h + 1 + t + gap:
    #     - gap == 0 ONLY valid when next_b != tail_b
    #     - gap in {1, 2, 3, 1000} valid for BOTH next_b == tail_b and next_b != tail_b!
    for a in [0, 1, 255]:
        for nb in [0, 1, 255]:
            if nb == a:
                continue
            for tb in [0, 1, 255]:
                for h in (1, 2, 3):
                    for t in (1, 2, 3):
                        if nb == tb:
                            # L = h + t (covers L=h+1 when t=1, L=h+2, L=h+3)
                            valid_qf4_states.append(("qf4", h + t, a, nb, tb, h, t, False))
                            # gap in {1, 2, 3}
                            for gap in (1, 2, 3):
                                valid_qf4_states.append(("qf4", h + 1 + t + gap, a, nb, tb, h, t, False))
                        else:
                            # gap in {0, 1, 2, 3}
                            for gap in (0, 1, 2, 3):
                                valid_qf4_states.append(("qf4", h + 1 + t + gap, a, nb, tb, h, t, False))

    qf4_wri_checks = 0
    qf4_max_tokens = 0
    for q in valid_qf4_states:
        toks = morita.qf4_sym_weak_right_inverse(q)
        qf4_max_tokens = max(qf4_max_tokens, len(toks))
        rebuilt = morita.qf4_sym_eval(toks)
        if rebuilt != q:
            bugs.append({"area": "qf4_sym_wri", "q": repr(q), "toks": repr(toks), "rebuilt": repr(rebuilt)})
        qf4_wri_checks += 1

    # Exhaustive targeted pairs for qf4_morita_combine vs rle_hybrid_compose (focusing on seam quartets, mono q1 + next_b==0 q2, gap=0..3)
    # Select representative subset covering every structural pattern
    rep_qf4: List[Tuple[Any, ...]] = [("empty",)]
    # All mono lengths 1..3 for {0, 1, 255}
    for a in (0, 1, 255):
        for h in (1, 2, 3):
            rep_qf4.append(("qf4", h, a, 0, a, h, h, True))
    # Non-mono edge patterns covering gap 0, 1, 2, 3, L=h+1, L=h+t, next_b in {0, 1, 255}, tail_b in {0, 1, 255}
    for a in (0, 1):
        for nb in (0, 1, 2):
            if nb == a:
                continue
            for tb in (0, 1):
                for h in (1, 2, 3):
                    for t in (1, 2, 3):
                        if nb == tb:
                            rep_qf4.append(("qf4", h + t, a, nb, tb, h, t, False))
                            for gap in (1, 2, 3):
                                rep_qf4.append(("qf4", h + 1 + t + gap, a, nb, tb, h, t, False))
                        else:
                            for gap in (0, 1, 2, 3):
                                rep_qf4.append(("qf4", h + 1 + t + gap, a, nb, tb, h, t, False))

    # Deduplicate and sample full product of mono + heavy-edge subset
    rep_qf4 = list(dict.fromkeys(rep_qf4))
    rng = random.Random(4242)
    # Test ALL pairs of (mono + 120 diverse non-mono) -> ~17,000 pairs including every seam quartet & gap case!
    core_qf4 = [q for q in rep_qf4 if q[0] == "empty" or q[7] is True]  # empty + all 9 mono
    non_mono_all = [q for q in rep_qf4 if q[0] == "qf4" and not q[7]]
    # Deterministically pick stratified non-mono across all (a, nb, tb, gap_class)
    core_qf4.extend(non_mono_all[::max(1, len(non_mono_all) // 130)])
    # Also explicitly add giant-length QF4 with gap=10^12 and a=0/nb=0/tb=0
    core_qf4.extend([
        ("qf4", 10**12, 0, 1, 0, 3, 3, False),
        ("qf4", 10**12, 0, 2, 1, 1, 2, False),
        ("qf4", 10**12, 1, 0, 0, 2, 3, False),
        ("qf4", 10**12, 255, 0, 255, 3, 2, False),
    ])

    qf4_combine_checks = 0
    qf4_combine_seam_promotes = 0
    for q1 in core_qf4:
        for q2 in core_qf4:
            got = morita.qf4_morita_combine(q1, q2)
            exp = grammar.rle_hybrid_compose(q1, q2)
            if got != exp:
                bugs.append({
                    "area": "qf4_morita_combine_mismatch",
                    "q1": repr(q1),
                    "q2": repr(q2),
                    "morita": repr(got),
                    "direct": repr(exp),
                })
            if q1[0] == "qf4" and q2[0] == "qf4" and got[0] != "qf4":
                qf4_combine_seam_promotes += 1
            qf4_combine_checks += 1

    # Also test 5,000 random pairs from full valid_qf4_states!
    for _ in range(5000):
        q1 = rng.choice(valid_qf4_states)
        q2 = rng.choice(valid_qf4_states)
        got = morita.qf4_morita_combine(q1, q2)
        exp = grammar.rle_hybrid_compose(q1, q2)
        if got != exp:
            bugs.append({
                "area": "qf4_morita_combine_rand_mismatch",
                "q1": repr(q1),
                "q2": repr(q2),
                "morita": repr(got),
                "direct": repr(exp),
            })
        qf4_combine_checks += 1

    # Associativity checks on 2,000 triples (including giant L, empty, and promoted states)
    qf4_assoc_checks = 0
    for _ in range(2000):
        q1 = rng.choice(core_qf4)
        q2 = rng.choice(core_qf4)
        q3 = rng.choice(core_qf4)
        lhs = morita.qf4_morita_combine(morita.qf4_morita_combine(q1, q2), q3)
        rhs = morita.qf4_morita_combine(q1, morita.qf4_morita_combine(q2, q3))
        if lhs != rhs:
            bugs.append({
                "area": "qf4_morita_associativity",
                "q1": repr(q1),
                "q2": repr(q2),
                "q3": repr(q3),
                "lhs": repr(lhs),
                "rhs": repr(rhs),
            })
        qf4_assoc_checks += 1

    qf3_assoc_checks = 0
    for _ in range(1000):
        q1 = rng.choice(qf3_states)
        q2 = rng.choice(qf3_states)
        q3 = rng.choice(qf3_states)
        if morita.qf3_morita_combine(morita.qf3_morita_combine(q1, q2), q3) != morita.qf3_morita_combine(q1, morita.qf3_morita_combine(q2, q3)):
            bugs.append({"area": "qf3_morita_associativity", "q1": repr(q1), "q2": repr(q2), "q3": repr(q3)})
        qf3_assoc_checks += 1

    caveats.append(
        f"morita_verification.json reports max_wri_symbolic_tokens=6 (from words of len 1..6), whereas the true "
        f"worst-case QF4 WRI length is {qf4_max_tokens} tokens (h=3 + lit(next_b) + spacer + t=3 = 8 tokens, matching "
        f"the docstring comment '<= 8 tokens')."
    )

    # 2C. Direct adversarial probe of `qf4_sym_right_step` on `"spacer"` tokens!
    def realize_spacer(count: int, first_b: int, last_b: int) -> bytes:
        if count == 0:
            return b""
        if count == 1:
            return bytes([first_b])
        if count == 2:
            return bytes([first_b, last_b])
        # Build quartet-free alternating spacer starting with first_b, next = mid_b = _fresh_byte(first_b, last_b), ending in last_b
        mid_b = morita._fresh_byte(first_b, last_b)
        out = [first_b, mid_b]
        # Fill count - 3 middle bytes avoiding runs >= 2 and avoiding last_b on the byte right before last_b
        for i in range(count - 3):
            avoid = {out[-1]}
            if i == count - 4:
                avoid.add(last_b)
            out.append(morita._fresh_byte(*avoid))
        out.append(last_b)
        res = bytes(out)
        assert len(res) == count and not indep_has_quartet(res) and res[0] == first_b and res[-1] == last_b
        assert res[1] == mid_b and res[-2] != last_b
        return res

    spacer_step_checks = 0
    spacer_mono_bugs: List[Dict[str, Any]] = []
    spacer_twotrack_bugs: List[Dict[str, Any]] = []

    # Probe 1: Monochrome QF4 state + spacer where first_b == a
    for a in (0, 1, 255):
        for h in (1, 2, 3):
            st_q = ("qf4", h, a, 0, a, h, h, True)
            base_w = bytes([a]) * h
            for count in (1, 2, 3, 4):
                for fb in (a, (a + 1) & 0xFF):
                    for lb in (0, 1, 2):
                        if count >= 2 and fb == lb:
                            continue
                        if count == 1 and fb != lb:
                            continue
                        sp_bytes = realize_spacer(count, fb, lb)
                        got = morita.qf4_sym_right_step(st_q, ("spacer", count, fb, lb))
                        exp = grammar.rle_hybrid_of_bytes(base_w + sp_bytes)
                        spacer_step_checks += 1
                        if got != exp:
                            spacer_mono_bugs.append({
                                "state": repr(st_q),
                                "tok": repr(("spacer", count, fb, lb)),
                                "realized_bytes": (base_w + sp_bytes).hex(),
                                "got": repr(got),
                                "expected": repr(exp),
                            })

    # Probe 2: State ALREADY in TwoTrackNF + spacer!
    tt_base_words = [
        bytes([0, 0, 0, 0]),            # ("run", 0, 4)
        bytes([0, 0, 0, 0, 0]),         # ("run", 0, 5)
        bytes([0, 0, 0, 0, 1, 0, 0, 0]),  # ("brk", ...) ending in (0, 3)
        bytes([1, 1, 1, 1, 2, 0, 0]),     # ("brk", ...) ending in (0, 2)
        bytes([0, 1, 1, 1, 1, 0, 0, 0]),  # ("brk", ...) tracks A=(0,3), B=(0,3)
        bytes([0, 0, 0, 0, 1]),           # ("brk", ...) A=(1,1), B=IDLE
        bytes([2, 0, 0, 0]),              # promote ("qf4") -> ("brk", 2, 1, A=(0,3), B=(0,2))
    ]
    for bw in tt_base_words:
        st_tt = grammar.rle_twotrack_of_bytes(bw)
        for count in (0, 1, 2, 3, 4, 5):
            for fb in (0, 1, 2):
                for lb in (0, 1, 2):
                    if count >= 2 and fb == lb:
                        continue
                    if count == 1 and fb != lb:
                        continue
                    sp_bytes = realize_spacer(count, fb, lb)
                    got = morita.qf4_sym_right_step(st_tt, ("spacer", count, fb, lb))
                    exp = cutglue.nf_direct(list(bw + sp_bytes))
                    spacer_step_checks += 1
                    # Compare BEHAVIOR across all 1,025 states (and structure)!
                    if got != exp:
                        # Check if behavioral difference exists on any of the 5 reps!
                        b0 = (bw + sp_bytes)[0]
                        behav_diff = None
                        for rep in cutglue.reps(b0):
                            g_eval = grammar.rle_twotrack_eval(got, rep)
                            e_eval = cutglue.nf_eval(exp, rep)
                            if g_eval != e_eval:
                                behav_diff = {"state": repr(rep), "got": repr(g_eval), "exp": repr(e_eval)}
                                break
                        spacer_twotrack_bugs.append({
                            "base_word": bw.hex(),
                            "state_tt": repr(st_tt),
                            "tok": repr(("spacer", count, fb, lb)),
                            "realized_bytes": (bw + sp_bytes).hex(),
                            "got": repr(got),
                            "expected": repr(exp),
                            "behavioral_diff": behav_diff,
                        })

    if spacer_mono_bugs:
        bugs.append({
            "area": "qf4_sym_right_step_spacer_on_monochrome_qf4",
            "count": len(spacer_mono_bugs),
            "severity": "BUG_IN_STANDALONE_STEP_FN (unreachable inside qf4_morita_combine because spacer is always preceded by lit(next_b) with sp1!=next_b)",
            "sample": spacer_mono_bugs[:3],
        })
    if spacer_twotrack_bugs:
        behav_count = sum(1 for b in spacer_twotrack_bugs if b["behavioral_diff"] is not None)
        bugs.append({
            "area": "qf4_sym_right_step_spacer_on_twotrack",
            "count": len(spacer_twotrack_bugs),
            "behavioral_bug_count": behav_count,
            "sample": spacer_twotrack_bugs[:3],
        })

    # Probe 3: Unreachable / out-of-range QF4 tuples silently accepted by qf4_sym_weak_right_inverse!
    unreachable_silent_accepts: List[Dict[str, Any]] = []
    bad_qf4_candidates = [
        ("qf4", 3, 65, 66, 66, 1, 1, False),  # L=3, h=1, t=1, next=tail=66 -> impossible (a b b has t=2!)
        ("qf4", 4, 65, 65, 66, 1, 1, False),  # next_b == a with is_mono=False -> impossible!
        ("qf4", 5, 65, 66, 67, 4, 1, False),  # h=4 > 3 -> impossible!
        ("qf4", 2, 65, 66, 67, 1, 1, False),  # L=h+1=2 but next_b != tail_b!
    ]
    for bad_q in bad_qf4_candidates:
        try:
            toks = morita.qf4_sym_weak_right_inverse(bad_q)
            rebuilt = morita.qf4_sym_eval(toks)
            unreachable_silent_accepts.append({
                "bad_q": repr(bad_q),
                "toks": repr(toks),
                "rebuilt": repr(rebuilt),
                "roundtrip_matched": rebuilt == bad_q,
            })
        except AssertionError:
            pass
    if unreachable_silent_accepts:
        caveats.append(
            f"qf4_sym_weak_right_inverse only partially asserts range preconditions: {len(unreachable_silent_accepts)}/"
            f"{len(bad_qf4_candidates)} invalid out-of-range QF4 tuples were silently accepted and produced "
            f"non-roundtripping tokens (e.g. {unreachable_silent_accepts[0]['bad_q']} -> rebuilt {unreachable_silent_accepts[0]['rebuilt']})."
        )

    return {
        "qf3_wri_checks": qf3_wri_checks,
        "qf3_pair_homomorphism_checks": qf3_pair_checks,
        "qf3_associativity_checks": qf3_assoc_checks,
        "qf4_wri_exhaustive_edge_checks": qf4_wri_checks,
        "qf4_max_wri_tokens": qf4_max_tokens,
        "qf4_morita_combine_vs_direct_checks": qf4_combine_checks,
        "qf4_morita_seam_promotions": qf4_combine_seam_promotes,
        "qf4_associativity_checks": qf4_assoc_checks,
        "qf4_sym_right_step_spacer_direct_checks": spacer_step_checks,
        "spacer_mono_bug_count": len(spacer_mono_bugs),
        "spacer_twotrack_bug_count": len(spacer_twotrack_bugs),
        "unreachable_qf4_silently_accepted": unreachable_silent_accepts,
        "bugs_found": bugs,
        "caveats": caveats,
    }


# ===========================================================================
# AUDIT 3: CEGAR Witness & AutoLifter Impossibility / Minimality Audit
# ===========================================================================

def _independent_bwt_verify(text: bytes, retained: Sequence[int], g: oracle.TourGraph) -> bool:
    """Independently verify TourGraph built from BWT matches text."""
    n = len(text)
    rots = sorted(range(n), key=lambda k: (text[k:] + text[:k], k))
    orig = rots.index(0)
    L = bytes(text[(k - 1) % n] for k in rots)
    psi = sorted(range(n), key=lambda i: (L[i], i))
    lf = [0] * n
    for i, s in enumerate(psi):
        lf[s] = i
    ret = sorted(set(retained))
    ret_set = set(ret)
    idx_of = {r: i for i, r in enumerate(ret)}
    # Check psi_m and words independently
    for i, x in enumerate(ret):
        cur = x
        buf = []
        while True:
            buf.append(L[cur])
            cur = lf[cur]
            if cur in ret_set:
                break
        buf.reverse()
        if bytes(buf) != g.words[i]:
            return False
        if g.psi[idx_of[cur]] != i:
            return False
    # Check readout recovers text
    cur = orig
    r0 = 0
    while cur not in ret_set:
        cur = psi[cur]
        r0 += 1
    p0 = idx_of[cur]
    return g.tour_readout(p0, r0, n) == text


def audit_3_witnesses_and_autolifter() -> Dict[str, Any]:
    bugs: List[Dict[str, Any]] = []
    caveats: List[str] = []

    # Rebuild universe and verify all BWT graphs independently
    graphs, segments = oracle.build_benchmark_universe()
    graphs_by_id = {g.graph_id: g for g in graphs}

    bwt_specs = [
        ("bwt_banana_m3", b"banana", [0, 1, 2]),
        ("bwt_abab_per", b"abab", [0, 1]),
        ("bwt_a6_per", b"aaaaaa", [0, 1]),
        ("bwt_aabaab_per", b"aabaab", [0, 1, 2]),
        ("bwt_rle_counts", bytes([65, 65, 65, 65, 0, 66, 65, 65, 65, 65, 255]), [0, 1, 2, 3]),
        ("bwt_unfin1", bytes([0, 1, 1, 1, 1]), [0, 1]),
        ("bwt_unfin2", bytes([0, 2, 2, 2, 2]), [0, 1]),
    ]
    bwt_verified = 0
    for gid, txt, ret in bwt_specs:
        ok = _independent_bwt_verify(txt, ret, graphs_by_id[gid])
        if not ok:
            bugs.append({"area": "bwt_graph_verification", "graph": gid})
        bwt_verified += 1

    # 3A. Re-verify EVERY witness in results/iter1_cegar/witnesses.json
    wit_path = LAB_DIR / "results" / "iter1_cegar" / "witnesses.json"
    witnesses = json.loads(wit_path.read_text())

    cegar_checks = 0
    cross_graph_cegar: List[str] = []
    empty_word_cegar: List[str] = []
    cegar_details: List[Dict[str, Any]] = []

    for w in witnesses:
        wid = w["witness_id"]
        consumer = w["consumer"]
        ga = graphs_by_id[w["seg_a"]["graph"]]
        gb = graphs_by_id[w["seg_b"]["graph"]]
        sa = oracle.TourSegment(ga, w["seg_a"]["entry"], w["seg_a"]["steps"])
        sb = oracle.TourSegment(gb, w["seg_b"]["entry"], w["seg_b"]["steps"])

        # Check metadata accuracy
        assert sa.exit_row == w["seg_a"]["exit"], f"{wid} seg_a exit mismatch"
        assert sb.exit_row == w["seg_b"]["exit"], f"{wid} seg_b exit mismatch"
        assert sa.emitted_bytes.hex() == w["seg_a"]["bytes_hex"], f"{wid} seg_a bytes mismatch"
        assert sb.emitted_bytes.hex() == w["seg_b"]["bytes_hex"], f"{wid} seg_b bytes mismatch"
        assert repr(sa.entry_word) == w["seg_a"]["entry_word_repr"], f"{wid} seg_a entry_word mismatch"
        assert repr(sb.entry_word) == w["seg_b"]["entry_word_repr"], f"{wid} seg_b entry_word mismatch"

        # Parse discovered_by_schema and verify it equates sa and sb!
        schema_str = w["discovered_by_schema"].strip("()")
        atom_names = tuple(x.strip() for x in schema_str.split(",") if x.strip())
        schema = grammar.SummarySchema(atom_names)
        equates = (schema.evaluate(sa) == schema.evaluate(sb))
        if not equates:
            bugs.append({"area": "cegar_witness_does_not_equate_schema", "wid": wid, "schema": atom_names})

        # Independently verify separation using cutglue.py / independent tour evaluator!
        cont = w["continuation"]
        sep_ok = False
        if consumer in ("C4_RLE1Action", "C4_RLE1Action_QuartetFreeDomain"):
            # Parse incoming_rle1_state=...
            st_str = cont.split("=", 1)[1]
            st = ast.literal_eval(st_str)
            oa = cutglue.run(st, list(sa.emitted_bytes))
            ob = cutglue.run(st, list(sb.emitted_bytes))
            sep_ok = (oa != ob)
            exp_oa = f"(exit={oa[0]}, len={oa[1]})"
            exp_ob = f"(exit={ob[0]}, len={ob[1]})"
            if exp_oa != w["out_a"] or exp_ob != w["out_b"]:
                bugs.append({"area": "cegar_rle1_out_mismatch", "wid": wid, "got": (exp_oa, exp_ob), "claimed": (w["out_a"], w["out_b"])})
        elif consumer == "C3_QuartetFree":
            # Parse context(pre=..., suf=...)
            inner = cont[len("context("):-1]
            pre_part, suf_part = inner.split(", suf=")
            pre_b = ast.literal_eval(pre_part.split("pre=")[1])
            suf_b = ast.literal_eval(suf_part)
            qa = indep_has_quartet(pre_b + sa.emitted_bytes + suf_b)
            qb = indep_has_quartet(pre_b + sb.emitted_bytes + suf_b)
            sep_ok = (qa != qb)
            if f"has_quartet={qa}" != w["out_a"] or f"has_quartet={qb}" != w["out_b"]:
                bugs.append({"area": "cegar_qf_out_mismatch", "wid": wid})
        elif consumer == "C1_TourSpell":
            if cont.startswith("left_continuation_join"):
                sep_ok = (sa.entry != sb.entry)
            elif cont.startswith("start_inside_word"):
                # Parse r0
                r0 = int(cont.split("r0=")[1].split(",")[0])
                ta = sa.entry_word[len(sa.entry_word) - r0:] if r0 <= len(sa.entry_word) else None
                tb = sb.entry_word[len(sb.entry_word) - r0:] if r0 <= len(sb.entry_word) else None
                sep_ok = (ta != tb)
            else:
                sep_ok = (sa.emitted_bytes != sb.emitted_bytes or sa.exit_row != sb.exit_row)
        elif consumer == "C2_ByteSlice":
            sep_ok = ((sa.entry, sa.exit_row, sa.steps, sa.byte_len) != (sb.entry, sb.exit_row, sb.steps, sb.byte_len))
        elif consumer == "C5_ClippedTourRLE1":
            r0 = int(cont.split("r0=")[1].split(")")[0])
            wa, wb = sa.entry_word, sb.entry_word
            oa = cutglue.eager_decode(list(wa[len(wa) - r0:] + sa.emitted_bytes)) if r0 <= len(wa) else "OOB"
            ob = cutglue.eager_decode(list(wb[len(wb) - r0:] + sb.emitted_bytes)) if r0 <= len(wb) else "OOB"
            sep_ok = (oa != ob)

        if not sep_ok:
            bugs.append({"area": "cegar_witness_spurious", "wid": wid})

        is_cross = (ga.graph_id != gb.graph_id)
        uses_empty = (ga.allow_empty_words or gb.allow_empty_words)
        if is_cross:
            cross_graph_cegar.append(wid)
        if uses_empty:
            empty_word_cegar.append(wid)
        cegar_details.append({
            "witness_id": wid,
            "consumer": consumer,
            "equates_schema": equates,
            "separation_verified": sep_ok,
            "cross_graph": is_cross,
            "uses_empty_word_graph": uses_empty,
            "graphs": [ga.graph_id, gb.graph_id],
        })
        cegar_checks += 1

    # Verify the mathematical intra-graph theorem on non-empty BWT graphs:
    # For EVERY fixed non-empty TourGraph G, does (exit_row, byte_len) uniquely determine (entry_row, step_count, entry_word)?
    intrag_violations_nonempty = 0
    for g in graphs:
        if g.allow_empty_words:
            continue
        seen_by_exit_len: Dict[Tuple[int, int], Tuple[int, int, bytes]] = {}
        for entry in range(g.m):
            for k in range(1, g.m + 4):
                seg = oracle.TourSegment(g, entry, k)
                key = (seg.exit_row, seg.byte_len)
                val = (seg.entry, seg.steps, seg.entry_word)
                if key in seen_by_exit_len and seen_by_exit_len[key] != val:
                    intrag_violations_nonempty += 1
                seen_by_exit_len[key] = val

    assert intrag_violations_nonempty == 0
    caveats.append(
        f"INTRA-GRAPH vs CROSS-GRAPH WITNESS DISTINCTION (CRITICAL): {len(cross_graph_cegar)}/{len(witnesses)} "
        f"CEGAR witnesses ({', '.join(cross_graph_cegar)}) compare segments from TWO DIFFERENT TourGraphs! "
        f"Specifically, inside ANY fixed non-empty-word TourGraph G (which holds for 100% of real BWT first-return "
        f"graphs, verified with 0 violations across all {sum(1 for g in graphs if not g.allow_empty_words)} non-empty "
        f"graphs), (1) entry_row uniquely determines entry_word_bytes via G's word table (so W002/W003/W015 ONLY "
        f"separate schemas across graphs or without dictionary lookup), and (2) because psi is a bijection with word "
        f"lengths >= 1, (exit_row, byte_len) mathematically determines (entry_row, step_count) inside a fixed BWT graph "
        f"(so W001/W004/W005/L4b minimality require EITHER cross-graph/graph-independent O(1) composition OR empty words "
        f"like gen_empty_words/adv_empty_fixedpt)."
    )

    # 3B. Re-verify EVERY impossibility, minimality, and overfit witness in results/iter2_synthesis/autolifter_results.json
    seed_bp, ver_bp, seed_np, ver_np = autolifter.build_seed_and_verifier_pools()
    all_pairs = seed_bp + ver_bp + seed_np + ver_np
    seg_by_short: Dict[str, oracle.TourSegment] = {}
    for s1, s2, s12 in all_pairs:
        seg_by_short[s1.short_id()] = s1
        seg_by_short[s2.short_id()] = s2
        seg_by_short[s12.short_id()] = s12

    al_path = LAB_DIR / "results" / "iter2_synthesis" / "autolifter_results.json"
    al_results = json.loads(al_path.read_text())

    def indep_eval_goal(goal_name: str, seg: oracle.TourSegment) -> Any:
        if goal_name == "rle1_idle_action":
            return cutglue.run(None, list(seg.emitted_bytes))
        if goal_name == "endpoint_with_steps":
            return (seg.exit_row, seg.steps, seg.byte_len)
        if goal_name == "has_quartet":
            return indep_has_quartet(seg.emitted_bytes)
        if goal_name == "idle_rle_exit":
            return cutglue.run(None, list(seg.emitted_bytes))[0]
        if goal_name == "idle_rle_len":
            return cutglue.run(None, list(seg.emitted_bytes))[1]
        return grammar.ATOMS[goal_name].eval_fn(seg)

    imposs_checks = 0
    min_checks = 0
    overfit_checks = 0
    al_cross_graph_notes: List[str] = []

    def verify_conflict_dict(
        cp_dict: Dict[str, Any],
        equated_atoms: Sequence[str],
        label: str,
        must_fail_all_atoms: Optional[Sequence[str]] = None,
    ) -> None:
        s1 = seg_by_short[cp_dict["pair_a"][0]]
        s2 = seg_by_short[cp_dict["pair_a"][1]]
        t1 = seg_by_short[cp_dict["pair_b"][0]]
        t2 = seg_by_short[cp_dict["pair_b"][1]]

        # Legal composable pairs check
        if not s1.can_compose(s2) or not t1.can_compose(t2):
            bugs.append({"area": f"autolifter_illegal_join:{label}", "cp": cp_dict})
            return

        # Bytes match check
        assert [repr(s1.emitted_bytes), repr(s2.emitted_bytes)] == cp_dict["pair_a_bytes"]
        assert [repr(t1.emitted_bytes), repr(t2.emitted_bytes)] == cp_dict["pair_b_bytes"]

        # Equated atoms check
        for a in equated_atoms:
            fn = grammar.ATOMS[a].eval_fn
            if (fn(s1), fn(s2)) != (fn(t1), fn(t2)):
                bugs.append({"area": f"autolifter_atom_not_equated:{label}", "atom": a, "cp": cp_dict})

        # If impossibility witness, verify EVERY grammar atom also fails to separate!
        if must_fail_all_atoms is not None:
            for a in must_fail_all_atoms:
                fn = grammar.ATOMS[a].eval_fn
                if (fn(s1), fn(s2)) != (fn(t1), fn(t2)):
                    bugs.append({"area": f"autolifter_imposs_actually_separated:{label}", "atom": a, "cp": cp_dict})

        # Independent goal output check
        oa = indep_eval_goal(cp_dict["goal"], s1.compose(s2))
        ob = indep_eval_goal(cp_dict["goal"], t1.compose(t2))
        if repr(oa) != cp_dict["out_a"] or repr(ob) != cp_dict["out_b"] or oa == ob:
            bugs.append({
                "area": f"autolifter_goal_mismatch:{label}",
                "got": (repr(oa), repr(ob)),
                "claimed": (cp_dict["out_a"], cp_dict["out_b"]),
            })

        if s1.graph.graph_id != t1.graph.graph_id:
            al_cross_graph_notes.append(f"{label}: {s1.graph.graph_id} vs {t1.graph.graph_id}")

    for task in al_results:
        tname = task["task_name"]
        if task["impossibility_witness"] is not None:
            # Must be unseparated by target_atoms AND ALL grammar_atoms!
            verify_conflict_dict(
                task["impossibility_witness"],
                task["target_atoms"],
                f"{tname}/impossibility",
                must_fail_all_atoms=task["grammar_atoms"],
            )
            imposs_checks += 1

        for aux, mw in task["minimality_witnesses"].items():
            reduced = [a for a in task["lifted_atoms"] if a != aux]
            verify_conflict_dict(mw, reduced, f"{tname}/minimality/{aux}")
            min_checks += 1

        for ov in task["spurious_overfits_caught"]:
            verify_conflict_dict(
                ov["verifier_counterexample"],
                ov["overfit_lifted"],
                f"{tname}/overfit_iter{ov['cegis_iter']}",
            )
            overfit_checks += 1

    # Flag L3b modeling artifact explicitly!
    l3b = [t for t in al_results if t["task_name"] == "L3b_GeneralRLE1_SYNTHESIZED_hybrid_vs_2t_vs_5c"][0]
    caveats.append(
        f"L3b_GeneralRLE1 modeling artifact: AutoLifter selects lifted_atoms={l3b['lifted_atoms']} (80 bits) and "
        f"prunes rle_twotrack (176 bits) via observational covering ONLY because grammar.py assigns "
        f"rle_hybrid_qf4_2t summary_bits=32 (omitting both its required 32-bit byte_len dependency and its 22 B "
        f"cold-pool fallback) while returning the full lossless tagged union. Furthermore, idle_rle_exit (16b) and "
        f"idle_rle_len (32b) are redundant once rle_hybrid_qf4_2t is stored."
    )
    caveats.append(
        f"L4a_ByteSlice_FAILED_no_step_count impossibility witness uses adv_empty_fixedpt (words=(b'',), "
        f"allow_empty_words=True), which is intra-graph but outside BWT first-return graphs (all BWT return words "
        f"have length >= 1). L4b minimality witness for step_count (syn_qf_nextbyte vs bwt_banana_m3) is cross-graph."
    )
    caveats.append(
        f"L2b_QF4_RLE1_SYNTHESIZED_seam_exact lifts rle1_idle_action on QF inputs (not all 1,025 states directly in "
        f"AutoLifter), relying on seam-quartet pairs (t1+h2>=4) to force all 6 atoms; our independent Audit 1 confirms "
        f"these 6 atoms ARE indeed exact on all 1,025 states for non-empty QF inputs, but AutoLifter's target only "
        f"checked IDLE entry directly."
    )

    return {
        "bwt_graphs_independently_verified": bwt_verified,
        "cegar_witnesses_verified": cegar_checks,
        "cegar_cross_graph_witnesses": cross_graph_cegar,
        "cegar_empty_word_witnesses": empty_word_cegar,
        "cegar_details": cegar_details,
        "intrag_nonempty_exit_len_uniqueness_violations": intrag_violations_nonempty,
        "autolifter_impossibility_witnesses_verified": imposs_checks,
        "autolifter_minimality_witnesses_verified": min_checks,
        "autolifter_overfit_witnesses_verified": overfit_checks,
        "autolifter_cross_graph_witness_count": len(al_cross_graph_notes),
        "bugs_found": bugs,
        "caveats": caveats,
    }


# ===========================================================================
# AUDIT 4: Pricing & Storage Honesty Audit
# ===========================================================================

def audit_4_pricing_and_storage() -> Dict[str, Any]:
    discrepancies: List[Dict[str, Any]] = []
    caveats: List[str] = []

    pricing_rep = json.loads((LAB_DIR / "results" / "iter3_pricing" / "pricing_report.json").read_text())

    # 4A. Independently recompute all 233 Open block totals from block-costs.tsv
    with BLOCK_COSTS_PATH.open() as f:
        all_rows = list(csv.DictReader(f, delimiter="\t"))
    open_rows = [r for r in all_rows if r["is_open"] == "1"]
    assert len(open_rows) == 233

    recomp = {
        "blocks_open": len(open_rows),
        "n_bytes": sum(int(r["n"]) for r in open_rows),
        "m_rows": sum(int(r["m"]) for r in open_rows),
        "bands": sum(int(r["bands"]) for r in open_rows),
        "puts": sum(int(r["puts"]) for r in open_rows),
        "put_bytes": sum(int(r["put_bytes"]) for r in open_rows),
        "long_spells": sum(int(r["long_spells"]) for r in open_rows),
        "rle1_runs": sum(int(r["rle1_runs"]) for r in open_rows),
        "strips": sum(int(r["strips"]) for r in open_rows),
        "init_nodes": sum(int(r["init_nodes"]) for r in open_rows),
        "final_nodes": sum(int(r["final_nodes"]) for r in open_rows),
        "zero_rle_blocks": sum(1 for r in open_rows if int(r["rle1_runs"]) == 0),
        "max_m_block": max(int(r["m"]) for r in open_rows),
        "max_bands_block": max(int(r["bands"]) for r in open_rows),
        "max_rle1_runs_block": max(int(r["rle1_runs"]) for r in open_rows),
    }

    reported_stats = pricing_rep["wikidata_233_open_stats"]
    tsv_exact_matches = 0
    for k in (
        "blocks_open", "n_bytes", "m_rows", "bands", "puts", "put_bytes",
        "long_spells", "rle1_runs", "zero_rle_blocks", "max_m_block",
        "max_bands_block", "max_rle1_runs_block",
    ):
        if reported_stats[k] != recomp[k]:
            discrepancies.append({"field": k, "reported": reported_stats[k], "recomputed": recomp[k]})
        else:
            tsv_exact_matches += 1

    # Check per-block rle1_runs heterogeneity (Poisson independence vs block clustering!)
    runs_per_blk = sorted(int(r["rle1_runs"]) for r in open_rows)
    rle_dist = {
        "min": runs_per_blk[0],
        "p25": runs_per_blk[len(runs_per_blk) // 4],
        "median": statistics.median(runs_per_blk),
        "mean": round(statistics.mean(runs_per_blk), 2),
        "p90": runs_per_blk[int(len(runs_per_blk) * 0.90)],
        "p99": runs_per_blk[int(len(runs_per_blk) * 0.99)],
        "max": runs_per_blk[-1],
        "stdev": round(statistics.stdev(runs_per_blk), 2),
    }
    # Jensen's inequality check: block-wise Poisson vs corpus-pooled Poisson
    blockwise_poisson: Dict[str, Dict[str, float]] = {}
    for stride in (256, 1024, 4096, 16384, 56250):
        pooled = math.exp(-(recomp["rle1_runs"] / recomp["n_bytes"]) * stride)
        per_blk_mean = sum(
            int(r["n"]) * math.exp(-(int(r["rle1_runs"]) / int(r["n"])) * stride)
            for r in open_rows
        ) / recomp["n_bytes"]
        worst_blk = math.exp(-(max(int(r["rle1_runs"]) / int(r["n"]) for r in open_rows)) * stride)
        blockwise_poisson[str(stride)] = {
            "pooled_poisson_reported": round(pooled, 5),
            "per_block_weighted_poisson": round(per_blk_mean, 5),
            "worst_block_poisson": round(worst_blk, 5),
        }

    # 4B. Verify every i9 anchor in pricing.py against research/cost-map/results/i9-prices.json
    i9 = json.loads(I9_PRICES_PATH.read_text())
    ap = i9["atlas_primitives"]
    rep_anc = pricing_rep["i9_anchors_and_estimates"]

    anchor_map = [
        ("seq_read_l1l2_ns_10t", ap["seq_read_l1l2_byte"]["ns_10t"]),
        ("word_copy_le16_ns_10t", ap["word_copy_le16"]["ns_10t"]),
        ("word_copy_long_ns_10t", ap["word_copy_long_exit"]["ns_10t"]),
        ("word_copy_chunk32_ns_10t", ap["word_copy_chunk32_byte"]["ns_10t"]),
        ("rand_hop_mlp_open_l2_ns_10t", ap["rand_hop_mlp_open_l2"]["ns_10t"]),
        ("rand_hop_mlp_open_l3_ns_10t", ap["rand_hop_mlp_open_l3"]["ns_10t"]),
        ("put_inline_le16_ns_10t", ap["put_inline_le16"]["ns_10t"]),
        ("put_cold_gt16_ns_10t", ap["put_cold_gt16"]["ns_10t"]),
        ("put_byte_ns_10t", ap["put_byte"]["ns_10t"]),
        ("settle_l1_byte_ns_10t", ap["settle_l1_byte"]["ns_10t"]),
        ("rle1_unfused_byte_ns_10t", ap["rle1_unfused_byte"]["ns_10t"]),
        ("crc_unfused_byte_ns_10t", ap["crc_unfused_byte"]["ns_10t"]),
    ]
    i9_exact_matches = 0
    for k, expected_val in anchor_map:
        if abs(rep_anc[k] - expected_val) > 1e-9:
            discrepancies.append({"field": f"i9_anchor:{k}", "reported": rep_anc[k], "i9_prices_json": expected_val})
        else:
            i9_exact_matches += 1

    # Check stage-counter anchors (`14.523`, `50.640`) vs `default/10t_direct` and `jcc32/10t_direct`
    def_rle1_x4 = i9["stage_counters_i9"]["default"]["10t_direct"]["stages"]["rle1"]["ms_x4"]["median"]
    def_crc_x4 = i9["stage_counters_i9"]["default"]["10t_direct"]["stages"]["crc"]["ms_x4"]["median"]
    jcc_roles = i9["stage_counters_i9"]["jcc32"]["10t_direct"]["roles"]
    jcc_rle1_rolesum = jcc_roles["main"]["stages_ms_med"]["rle1"] + jcc_roles["worker"]["stages_ms_med"]["rle1"]
    jcc_crc_rolesum = jcc_roles["main"]["stages_ms_med"]["crc"] + jcc_roles["worker"]["stages_ms_med"]["crc"]
    dist_m_1t = i9["distillate_m3_i9"]["default-w1"]["ols_3term_min"]["coeffs"]["m"]["est"]
    dist_ls_1t = i9["distillate_m3_i9"]["default-w1"]["ols_3term_min"]["coeffs"]["long_spells"]["est"]

    # Check stale number in decision_gate["r1_retrospective_explanation"] ("<= 4.1 ms x1 bottom-up on puts")
    c3_put_cand = [c for c in pricing_rep["candidates"] if c["id"] == "C3_QF3_3B__per-band/put"][0]
    c3_put_total_ms = round(c3_put_cand["build_core_ms_x1"] + c3_put_cand["compose_core_ms_x1"], 3)
    r1_prose = pricing_rep["decision_gate"]["r1_retrospective_explanation"]
    if "4.1 ms" in r1_prose:
        discrepancies.append({
            "field": "decision_gate.r1_retrospective_explanation",
            "reported_in_prose": "<= 4.1 ms x1 bottom-up on puts",
            "actual_in_table": f"build={c3_put_cand['build_core_ms_x1']} ms, compose={c3_put_cand['compose_core_ms_x1']} ms, sum={c3_put_total_ms} ms (fits_rle1_budget={c3_put_cand['fits_rle1_budget']})",
            "note": "Stale prose number (4.1 ms) disagrees with table sum (4.944 ms) and contradicts table verdict STOP_OVER_RLE1_BUDGET for per-band/put!",
        })

    # 4C. Recompute apples-to-apples normalized RLE1 monoid storage & build comparisons!
    n_blks = recomp["blocks_open"]
    bands = recomp["bands"]
    puts = recomp["puts"]
    qf_band = 1.0 - recomp["rle1_runs"] / bands
    non_qf_band = 1.0 - qf_band
    qf_1k = blockwise_poisson["1024"]["pooled_poisson_reported"]
    non_qf_1k = 1.0 - qf_1k

    normalized_storage = {
        "band_puts_828K": {
            "reported_hybrid_inc_vs_2t_u64": {
                "hybrid_B_inc_no_len": round(4.0 + non_qf_band * 22.0, 2),
                "twotrack_u64_B": 22.0,
                "ratio": round((4.0 + non_qf_band * 22.0) / 22.0, 3),
                "savings_x": round(22.0 / (4.0 + non_qf_band * 22.0), 2),
            },
            "fair_u32_incremental_aligned": {
                "note": "byte_len:u32 already stored by tour summary; TwoTrackNF u32/i32 = 14 B logical -> 16 B aligned (4B align); cold pool entry = 16 B",
                "hybrid_B_inc_aligned": round(4.0 + non_qf_band * 16.0, 2),
                "twotrack_u32_aligned_B": 16.0,
                "savings_x": round(16.0 / (4.0 + non_qf_band * 16.0), 2),
            },
            "fair_u32_standalone_aligned": {
                "note": "Standalone RLE1 monoid (charging QF4's required 4 B byte_len!): 8 B inline + 16 B cold pool vs 16 B TwoTrackNF (u32/i32)",
                "hybrid_B_standalone_aligned": round(8.0 + non_qf_band * 16.0, 2),
                "twotrack_u32_aligned_B": 16.0,
                "fivecase_u32_aligned_B": 32.0,
                "savings_vs_twotrack_x": round(16.0 / (8.0 + non_qf_band * 16.0), 2),
                "savings_vs_fivecase_x": round(32.0 / (8.0 + non_qf_band * 16.0), 2),
            },
            "fair_u64_standalone_aligned": {
                "note": "Standalone with u64/i64 counters: 12 B (16 B aligned) QF4 vs 24 B aligned TwoTrackNF",
                "hybrid_B_standalone_packed": round(12.0 + non_qf_band * 24.0, 2),
                "twotrack_u64_aligned_B": 24.0,
                "savings_x": round(24.0 / (12.0 + non_qf_band * 24.0), 2),
            },
        },
        "band_puts_build_apples_to_apples_ms_x1": {
            "reported_twotrack_build_ms_scan_putbytes": 29.617,
            "fair_twotrack_build_ms_bottomup_puts": round(puts * 6.0 / 1e6, 3),
            "reported_fivecase_build_ms_scan_putbytes": 74.043,
            "fair_fivecase_build_ms_bottomup_puts": round(puts * 15.0 / 1e6, 3),
            "reported_hybrid_build_ms_bottomup_puts": 3.391,
            "uncharged_leaf_strips_count": recomp["strips"],
            "uncharged_init_nodes_count": recomp["init_nodes"],
        },
    }

    caveats.extend([
        (
            "STANDALONE vs INCREMENTAL QF4 SIZE (4 B vs 8 B) & COUNTER WIDTH (u32 vs u64): "
            "QF4's 28-bit payload REQUIRES byte_len (u32 = 4 B) for eval, is_mono=(L==h), and promotion (N=L). "
            "Standalone QF4 is 8 B (not 4 B). Meanwhile TwoTrackNF's 22 B assumes u64/i64 counters (pads to 24 B); "
            "on bzip2 blocks (<=900 KiB, max expanded <45 MB < 2^32), u32/i32 TwoTrackNF is 14 B logical / 16 B aligned "
            "(and u32 FiveCase is 31 B / 32 B aligned). Thus the 5.1x–5.5x storage reduction ONLY holds for incremental "
            "QF4 (free byte_len) vs u64 TwoTrackNF. Fair u32 aligned ratios on bands are 3.78x (incremental) and 1.94x (standalone)."
        ),
        (
            "APPLES-TO-ORANGES BUILD COST ON band_puts_828K: pricing.py lets Hybrid_QF4_2T build bottom-up via "
            f"puts joins (3.391 ms) while forcing TwoTrackNF (29.617 ms) and FiveCase (74.043 ms) to rescan 32.9 MB "
            f"of put_bytes! Building TwoTrackNF bottom-up via the same puts joins costs {round(puts*6.0/1e6, 3)} ms "
            f"(3x lower than reported), and FiveCase costs {round(puts*15.0/1e6, 3)} ms. Also, pricing.py omits base leaf "
            f"initialization (755,021 strips / 1,802,974 init_nodes) and charges puts twice (once as build, once as compose)."
        ),
        (
            "UNCHARGED HYBRID RUNTIME OVERHEADS: pricing.py omits (a) cold-pool Vec/bump-allocator allocation & write "
            "cost on promotion, (b) tag-check branch/indirection and cold-pool cache miss latency on non-QF lookup, "
            "(c) 28-bit bitfield unpack/repack shift-mask overhead (est_qf4_combine_ns=2.0 ns / ~10 cyc is unmeasured "
            "and optimistic for 2x5-field unpack + seam/mono logic + repack), and (d) struct alignment padding (22 B -> 24 B)."
        ),
        (
            "POISSON INDEPENDENCE vs REAL BLOCK HETEROGENEITY: rle1_runs across the 233 Open Wikidata blocks has "
            f"min={rle_dist['min']}, median={rle_dist['median']}, mean={rle_dist['mean']}, p90={rle_dist['p90']}, "
            f"max={rle_dist['max']} (24x mean, stdev={rle_dist['stdev']}). By Jensen's inequality, per-block Poisson QF "
            f"fraction at 16 KiB/56 KiB is higher than pooled Poisson (56 KiB: {blockwise_poisson['56250']['per_block_weighted_poisson']} "
            f"vs {blockwise_poisson['56250']['pooled_poisson_reported']}), while the worst block drops to "
            f"{blockwise_poisson['1024']['worst_block_poisson']} even at 1 KiB! Also, within-block clustering of RLE1 runs "
            f"is unmeasured in block-costs.tsv (only block totals exist)."
        ),
        (
            "BAND BYTE-LENGTH & RLE1-RUN SEMANTIC CONFLATION: pricing.py reports mean_bytes_per_band = n_bytes/bands "
            f"= {round(recomp['n_bytes']/bands, 2)} B (tour-visit weighted), whereas unique dictionary bytes per band "
            f"is put_bytes/bands = {round(recomp['put_bytes']/bands, 2)} B. Likewise rle1_runs={recomp['rle1_runs']} "
            "counts tour-decoded runs (not unique dictionary-band interior quartets or seam-created quartets at puts)."
        ),
        (
            f"MINOR I9 ANCHOR MIXING: (1) 14.523 ms / 50.640 ms come from jcc32/10t_direct role-median sums "
            f"({round(jcc_rle1_rolesum, 3)} / {round(jcc_crc_rolesum, 3)} ms), vs default/10t_direct stage medians "
            f"({round(def_rle1_x4, 3)} / {round(def_crc_x4, 3)} ms — <0.7% difference, harmless); "
            f"(2) baseline_chase_spell_ms_x1 mixes 1T distillate_m3_i9['default-w1'] m-coeff ({round(dist_m_1t, 3)} ns/row "
            f"@ 5.294 GHz, whose own long_spells coeff is {round(dist_ls_1t, 3)} ns) with 10T atlas_primitives "
            f"word_copy_long_exit (14.11 ns @ 4.881 GHz)."
        ),
        (
            "LANE GRANULARITY REGRESSION: At 16 lanes/blk (56.25 KiB/lane), Hybrid_QF4_2T is 1.147x LARGER than "
            "TwoTrackNF (0.39 vs 0.34 KiB/blk, or 25.13 vs 22.0 B/lane) with 1.0x speedup, because >96% of lanes "
            "contain at least one quartet and pay BOTH the 4 B inline tag and the 22 B cold-pool entry."
        ),
    ])

    return {
        "tsv_233_open_exact_matches": f"{tsv_exact_matches}/12",
        "i9_atlas_primitive_exact_matches": f"{i9_exact_matches}/12",
        "recomputed_233_open_totals": recomp,
        "rle1_runs_per_block_distribution": rle_dist,
        "poisson_heterogeneity_check": blockwise_poisson,
        "normalized_apples_to_apples_comparison": normalized_storage,
        "discrepancies_found": discrepancies,
        "caveats": caveats,
    }


def main() -> None:
    report = {
        "audit_1_qf4_and_packing": audit_1_qf4_and_packing(),
        "audit_2_morita": audit_2_morita(),
        "audit_3_witnesses_and_autolifter": audit_3_witnesses_and_autolifter(),
        "audit_4_pricing_and_storage": audit_4_pricing_and_storage(),
    }
    out_dir = LAB_DIR / "results" / "iter4_audit"
    out_dir.mkdir(parents=True, exist_ok=True)
    out_path = out_dir / "audit_report.json"
    out_path.write_text(json.dumps(report, indent=2) + "\n")

    print("=== ADVERSARIAL AUDIT COMPLETE ===")
    print("Report written to:", out_path)
    print("\n[Audit 1: QF4 & Packing]")
    a1 = report["audit_1_qf4_and_packing"]
    print(f"  QF words tested on ALL 1,025 states: {a1['adversarial_qf_words_tested']} ({a1['all_1025_state_eval_checks']} state evals)")
    print(f"  promote vs cutglue.nf_direct: {a1['promote_vs_cutglue_nf_direct_checks']} | 28b pack: {a1['pack28_roundtrip_checks']} | L2b collisions: {a1['l2b_1025_collision_failures']}")
    print(f"  Fuzz pairs: {a1['fuzz_pair_checks']} (seam quartets={a1['fuzz_seam_quartet_pairs']}) | triples assoc: {a1['fuzz_triple_associativity_checks']} | chains: {a1['fuzz_chain_5_to_10_checks']}")
    print(f"  Bugs found: {len(a1['bugs_found'])}")

    print("\n[Audit 2: Morita WRI]")
    a2 = report["audit_2_morita"]
    print(f"  QF3 WRI: {a2['qf3_wri_checks']} | QF3 pairs: {a2['qf3_pair_homomorphism_checks']}")
    print(f"  QF4 WRI edge: {a2['qf4_wri_exhaustive_edge_checks']} (max_tokens={a2['qf4_max_wri_tokens']}) | QF4 combine vs direct: {a2['qf4_morita_combine_vs_direct_checks']} (promotes={a2['qf4_morita_seam_promotions']})")
    print(f"  Direct spacer step checks: {a2['qf4_sym_right_step_spacer_direct_checks']} | mono spacer bugs: {a2['spacer_mono_bug_count']} | twotrack spacer bugs: {a2['spacer_twotrack_bug_count']}")
    print(f"  Bugs found: {len(a2['bugs_found'])}")

    print("\n[Audit 3: CEGAR & AutoLifter]")
    a3 = report["audit_3_witnesses_and_autolifter"]
    print(f"  BWT graphs verified: {a3['bwt_graphs_independently_verified']} | CEGAR witnesses: {a3['cegar_witnesses_verified']} (cross-graph={len(a3['cegar_cross_graph_witnesses'])}, empty-word={len(a3['cegar_empty_word_witnesses'])})")
    print(f"  AutoLifter verified: imposs={a3['autolifter_impossibility_witnesses_verified']}, min={a3['autolifter_minimality_witnesses_verified']}, overfit={a3['autolifter_overfit_witnesses_verified']}")
    print(f"  Bugs found: {len(a3['bugs_found'])}")

    print("\n[Audit 4: Pricing & Storage]")
    a4 = report["audit_4_pricing_and_storage"]
    print(f"  TSV 233-block matches: {a4['tsv_233_open_exact_matches']} | i9 primitive matches: {a4['i9_atlas_primitive_exact_matches']}")
    print(f"  Discrepancies found: {len(a4['discrepancies_found'])} | Caveats: {len(a4['caveats'])}")


if __name__ == "__main__":
    main()
