#!/usr/bin/env python3
"""Exact safe-reuse boundary and minimal verified counterexamples for W16 Cells.

Verifies:
  CE1a (SMALL=2) & CE1b (production SMALL=16):
      Reusing an unmarked long rule (len > SMALL) even from the IMMEDIATELY
      PRECEDING step (t -> t+1, same winner, equal-word loser) breaks unmodified
      `write_owned`'s single-scan consecutive-same-side owner test (`w == later`)
      and corrupts decoded output bytes (while `write_cells` still decodes
      correctly).
  CE2 (routing/readiness):
      Two live bands with identical canonical word, identical width, and
      adjacent in bottom order (Monodromy 14 contiguity) can be non-adjacent in
      top order; merging them or skipping the second band's per-occurrence
      top-slot routing/readiness update corrupts the cycle and decoded bytes.
  CE3 (MARK isolation):
      Sharing a MARKed short join with an unmarked equal-word twin either drops
      MARK (refusing/losing the primary row) or duplicates MARK.
  Theorem 1 (Unmodified `write_owned` Safe Reuse Boundary):
      Exhaustive check across binary columns up to length 9 and ternary up to
      length 6 (all primary rows) confirming 0 mismatches when ALL unmarked
      short words (len <= SMALL) are canonicalized/shared (including W7
      immediate <=7 B and 8..=16 B arena reuse) while long/marked rules stay
      fresh and all per-occurrence slot routing updates execute.
"""

from __future__ import annotations
import itertools
import sys
from dataclasses import dataclass
from typing import Dict, List, Optional, Tuple

MARK = 1 << 31


def bwt_of_text(text: bytes) -> Tuple[bytes, int]:
    """Return (L column, primary row p) for cyclic BWT of `text`."""
    n = len(text)
    rots = [(text[i:] + text[:i], i) for i in range(n)]
    rots.sort(key=lambda x: x[0])
    L = bytes(r[0][-1] for r in rots)
    p = next(idx for idx, (_, start) in enumerate(rots) if start == 0)
    return L, p


def lf_invert(L: bytes, p: int) -> bytes:
    """Reference LF walk matching Cells (starts 1 step after p, i.e. SHIFT=1)."""
    n = len(L)
    # Build stable F->L mapping (T-vector): T[i] = row in F corresponding to L[i]
    counts = [0] * 256
    for b in L:
        counts[b] += 1
    starts = [0] * 256
    s = 0
    for c in range(256):
        starts[c] = s
        s += counts[c]
    T = [0] * n
    cur = starts[:]
    for i, b in enumerate(L):
        T[cur[b]] = i
        cur[b] += 1
    # Cells emits starting at SHIFT=1 after primary row in the cycle word
    # Verify exact match with bzip2 convention: row = T[p], emit L[row], ...
    out = bytearray(n)
    r = p
    for k in range(n):
        r = T[r]
        out[k] = L[r]
    return bytes(out)


@dataclass
class Letter:
    width: int
    word_bytes: bytes
    marked: bool
    # Descriptor: ("imm", bytes) or ("arena", id, bytes) or ("rule", rule_idx, len_with_mark)
    kind: str
    ref_id: int  # arena_id or rule_idx


def run_cells_model(
    L: bytes,
    p: int,
    small: int = 16,
    share_short: str = "none",  # "none", "w7_imm", "w7_prev", "all_short"
    reuse_long_prev: bool = False,
    allow_mark_share: bool = False,
    merge_bot_equal: bool = False,
) -> Tuple[Optional[bytes], Optional[bytes], Dict]:
    """Run exact right-end Cells induction + BOTH `write_owned` and `write_cells`.

    Returns (out_owned, out_cells, stats).
    """
    n = len(L)
    # Build initial runs with primary row p split out as a width-1 marked letter
    runs: List[Tuple[int, int, bool]] = []  # (byte, width, marked)
    i = 0
    while i < n:
        c = L[i]
        j = i + 1
        while j < n and L[j] == c:
            j += 1
        if i <= p < j:
            if p > i:
                runs.append((c, p - i, False))
            runs.append((c, 1, True))
            if p + 1 < j:
                runs.append((c, j - p - 1, False))
        else:
            runs.append((c, j - i, False))
        i = j

    # Create letter objects
    letters: List[Letter] = []
    for c, w, m in runs:
        b = bytes([c])
        if not m and share_short in ("w7_imm", "w7_prev"):
            letters.append(Letter(w, b, False, "imm", -1))
        else:
            letters.append(Letter(w, b, m, "arena", c))

    # Top order: indices 0..m-1; Bottom order: stably sorted by byte
    top_order = list(range(len(letters)))
    bot_order = sorted(range(len(letters)), key=lambda idx: (letters[idx].word_bytes[0], idx))

    # Arena storage: id -> bytes (0..255 reserved for single bytes)
    arena: Dict[int, bytes] = {c: bytes([c]) for c in range(256)}
    next_arena_id = 256
    short_canon: Dict[bytes, int] = {bytes([c]): c for c in range(256)}

    # Rules: list of (a_desc, b_desc) where desc = (kind, ref_id, length, marked, bytes_if_imm)
    rules: List[Tuple[Tuple, Tuple]] = []

    def make_desc(let: Letter) -> Tuple:
        return (let.kind, let.ref_id, len(let.word_bytes), let.marked, let.word_bytes if let.kind == "imm" else b"")

    prev_pair_short: Optional[Tuple[Tuple, Tuple]] = None
    prev_short_desc: Optional[Tuple] = None
    prev_pair_long: Optional[Tuple[Tuple, Tuple]] = None
    prev_long_id: Optional[int] = None

    stats = {
        "cuts": 0,
        "rules": 0,
        "long_prev_reused": 0,
        "short_prev_reused": 0,
        "bot_merged": 0,
        "mark_shared": 0,
        "long_reuse_events": [],
    }

    root_desc: Optional[Tuple] = None

    while top_order and bot_order:
        if top_order[-1] == bot_order[-1]:
            lid = top_order.pop()
            bot_order.pop()
            if letters[lid].marked:
                root_desc = make_desc(letters[lid])
                break
            continue

        a_id = top_order[-1]
        b_id = bot_order[-1]
        A = letters[a_id]
        B = letters[b_id]

        # Optional buggy routing merge (CE2): if top two bottom bands share word & width
        if merge_bot_equal and len(bot_order) >= 2:
            b2_id = bot_order[-2]
            B2 = letters[b2_id]
            if (
                not B.marked
                and not B2.marked
                and B.word_bytes == B2.word_bytes
                and B.width == B2.width
                and b2_id != a_id
            ):
                # Tempting buggy shortcut: merge B2 into B in bottom order, dropping B2's top slot!
                B.width += B2.width
                bot_order.pop(-2)
                top_order.remove(b2_id)
                stats["bot_merged"] += 1
                continue

        stats["cuts"] += 1
        dA = make_desc(A)
        dB = make_desc(B)
        wbytes = A.word_bytes + B.word_bytes
        wlen = len(wbytes)
        marked = A.marked or B.marked

        if allow_mark_share and marked and wbytes in short_canon and wlen <= small:
            # Tempting buggy shortcut (CE3): share marked short word with unmarked twin
            stats["mark_shared"] += 1
            ckind, cref, cmarked = "arena", short_canon[wbytes], False
        elif not marked and wlen <= small:
            if share_short in ("w7_imm", "w7_prev") and wlen <= 7:
                ckind, cref, cmarked = "imm", -1, False
            elif share_short == "w7_prev" and prev_pair_short == (dA, dB) and prev_short_desc is not None:
                ckind, cref, _, cmarked, _ = prev_short_desc
                stats["short_prev_reused"] += 1
            elif share_short == "all_short":
                if wbytes not in short_canon:
                    short_canon[wbytes] = next_arena_id
                    arena[next_arena_id] = wbytes
                    next_arena_id += 1
                ckind, cref, cmarked = "arena", short_canon[wbytes], False
            else:
                aid = next_arena_id
                next_arena_id += 1
                arena[aid] = wbytes
                ckind, cref, cmarked = "arena", aid, False
                if wbytes not in short_canon:
                    short_canon[wbytes] = aid
            if share_short == "w7_prev" and wlen > 7:
                prev_pair_short = (dA, dB)
                prev_short_desc = (ckind, cref, wlen, False, b"")
        else:
            # Rule (> small or marked)
            if reuse_long_prev and not marked and prev_pair_long == (dA, dB) and prev_long_id is not None:
                ckind, cref, cmarked = "rule", prev_long_id, False
                stats["long_prev_reused"] += 1
                stats["long_reuse_events"].append((stats["cuts"], prev_long_id, wbytes))
            else:
                rid = len(rules)
                rules.append((dA, dB))
                ckind, cref, cmarked = "rule", rid, marked
                if not marked:
                    prev_pair_long = (dA, dB)
                    prev_long_id = rid
                else:
                    prev_pair_long = None
                    prev_long_id = None

        c_width = min(A.width, B.width)
        new_id = len(letters)
        letters.append(Letter(c_width, wbytes, cmarked, ckind, cref))

        if A.width == B.width:
            top_order.pop()
            bot_order.pop()
            # Cell occupies B's place on top and A's place on bottom
            pos_b_top = top_order.index(b_id)
            pos_a_bot = bot_order.index(a_id)
            top_order[pos_b_top] = new_id
            bot_order[pos_a_bot] = new_id
        elif A.width > B.width:
            A.width -= B.width
            bot_order.pop()
            pos_b_top = top_order.index(b_id)
            pos_a_bot = bot_order.index(a_id)
            top_order[pos_b_top] = new_id
            # In Cells, new cell is inserted immediately LEFT of A's remaining cells in bottom order,
            # which means right AFTER A's image (at pos_a_bot + 1) because Cells builds right-to-left:
            #Wait: verify order! A's rightmost cell takes A's slot; each later cell goes to the LEFT of A's slot!
            # So in left-to-right bottom_order, A is at pos_a_bot, first cut replaces A at pos_a_bot
            # and remaining A moves LEFT (so new_id sits at pos_a_bot + 1, A stays at pos_a_bot)!
            # Let's place A to the left of new_id: insert new_id right AFTER pos_a_bot!
            bot_order.insert(pos_a_bot + 1, new_id)
        else:
            B.width -= A.width
            top_order.pop()
            pos_b_top = top_order.index(b_id)
            pos_a_bot = bot_order.index(a_id)
            bot_order[pos_a_bot] = new_id
            top_order.insert(pos_b_top + 1, new_id)

    stats["rules"] = len(rules)
    if root_desc is None:
        return None, None, stats

    # Decode via unmodified `write_cells`
    out_cells = write_cells_model(root_desc, rules, arena, n)
    # Decode via unmodified `write_owned`
    out_owned = write_owned_model(root_desc, rules, arena, n)
    return out_owned, out_cells, stats


def desc_bytes(d: Tuple, arena: Dict[int, bytes]) -> bytes:
    kind, ref_id, _, _, imm_b = d
    return imm_b if kind == "imm" else arena[ref_id]


def write_cells_model(root_desc: Tuple, rules: List[Tuple[Tuple, Tuple]], arena: Dict[int, bytes], n: int) -> Optional[bytes]:
    kind, ref_id, period, marked, _ = root_desc
    if not marked or period == 0 or period > n:
        return None
    nr = len(rules)
    pos = [None] * nr
    dst = bytearray(period)

    # Walk marked spine for start offset
    cur = root_desc
    j = 0
    while cur[0] == "rule":
        a, b = rules[cur[1]]
        if a[3]:
            cur = a
        else:
            j += a[2]
            cur = b
    start = (j + 1) % period

    # Seed marked spine
    cur = root_desc
    q = 0
    while cur[0] == "rule":
        a, b = rules[cur[1]]
        la = a[2]
        if a[3]:
            plain, at, nxt = b, q + la, a
        else:
            plain, at, nxt = a, q, b
        d = (at + period - start) % period
        if plain[0] != "rule":
            bs = desc_bytes(plain, arena)
            for k, val in enumerate(bs):
                dst[(d + k) % period] = val
        else:
            rid = plain[1]
            if pos[rid] is None or d < pos[rid]:
                pos[rid] = d
        if not a[3]:
            q += la
        cur = nxt
    dst[(q + period - start) % period] = desc_bytes(cur, arena)[0]

    # Reverse pass: propagate earliest position
    for rj in range(nr - 1, -1, -1):
        rq = pos[rj]
        if rq is None:
            continue
        a, b = rules[rj]
        if a[0] == "rule":
            ra = a[1]
            if pos[ra] is None or rq < pos[ra]:
                pos[ra] = rq
        if b[0] == "rule":
            rb = b[1]
            dq = rq + a[2]
            if pos[rb] is None or dq < pos[rb]:
                pos[rb] = dq

    # Forward pass: expand
    for rj in range(nr):
        rq = pos[rj]
        if rq is None:
            continue
        a, b = rules[rj]
        if a[0] != "rule":
            bs = desc_bytes(a, arena)
            dst[rq : rq + len(bs)] = bs
        else:
            f = pos[a[1]]
            if f != rq:
                dst[rq : rq + a[2]] = dst[f : f + a[2]]
        rq2 = rq + a[2]
        if b[0] != "rule":
            bs = desc_bytes(b, arena)
            dst[rq2 : rq2 + len(bs)] = bs
        else:
            f = pos[b[1]]
            if f != rq2:
                dst[rq2 : rq2 + b[2]] = dst[f : f + b[2]]

    # Second spine walk: copy later long factors on spine
    cur = root_desc
    q = 0
    while cur[0] == "rule":
        a, b = rules[cur[1]]
        la = a[2]
        if a[3]:
            plain, at, nxt = b, q + la, a
        else:
            plain, at, nxt = a, q, b
        d = (at + period - start) % period
        if plain[0] == "rule":
            f = pos[plain[1]]
            if f != d:
                dst[d : d + plain[2]] = dst[f : f + plain[2]]
        if not a[3]:
            q += la
        cur = nxt

    out = bytearray()
    while len(out) < n:
        take = min(period, n - len(out))
        out.extend(dst[:take])
    return bytes(out)


def write_owned_model(root_desc: Tuple, rules: List[Tuple[Tuple, Tuple]], arena: Dict[int, bytes], n: int) -> Optional[bytes]:
    """Exact mirror of `src/cells_owned.rs::write_owned` (including `w == later`!)."""
    kind, ref_id, period, marked, _ = root_desc
    nr = len(rules)
    if not marked or period != n or nr == 0 or kind != "rule" or ref_id != nr - 1:
        return write_cells_model(root_desc, rules, arena, n)

    pos: List[Optional[int]] = [None] * nr
    dst = bytearray(n)

    # Find start
    cur = root_desc
    j = 0
    while cur[0] == "rule":
        a, b = rules[cur[1]]
        if a[3]:
            cur = a
        else:
            j += a[2]
            cur = b
    start = (j + 1) % period
    pos[nr - 1] = (period - start) % period

    # Single reverse scan mirroring `owned_scan` verbatim
    cmds: List[Tuple[Tuple, int]] = []
    na = None
    nb = None
    for rj in range(nr - 1, -1, -1):
        a, b = rules[rj]
        q = pos[rj]
        if q is not None and q < period:
            right = q + a[2]
            if right >= period:
                right -= period
            for w, later, d in ((a, na, q), (b, nb, right)):
                if w[0] != "rule":
                    bs = desc_bytes(w, arena)
                    # Note: `write_owned` writes unaligned at d (within period+32 slack)
                    # On wrap of marked single byte, d < period and len=1 so no wrap issue.
                    dst[d : d + len(bs)] = bs
                elif w == later:
                    cmds.append((w, d))
                else:
                    pos[w[1]] = d
        na, nb = a, b

    # Execute commands in increasing parent order (reverse of append order)
    for w, d in reversed(cmds):
        f = pos[w[1]]
        l = w[2]
        if f is not None and f <= period and l <= period - f and d <= period and l <= period - d:
            dst[d : d + l] = dst[f : f + l]
    return bytes(dst)


def find_ce1(small: int) -> None:
    print(f"\n=== CE1 (SMALL={small}): Long-rule step-before reuse breaks unmodified write_owned ===")
    if small == 2:
        # Exhaustive search over short binary/ternary strings
        for n in range(6, 15):
            for seq in itertools.product((b"a"[0], b"b"[0], b"c"[0]), repeat=n):
                text = bytes(seq)
                L, p = bwt_of_text(text)
                want = lf_invert(L, p)
                o_base, c_base, _ = run_cells_model(L, p, small=small)
                assert o_base == want and c_base == want
                o_bug, c_bug, st = run_cells_model(L, p, small=small, reuse_long_prev=True)
                if st["long_prev_reused"] > 0 and o_bug != want:
                    assert c_bug == want, "write_cells must still succeed!"
                    print(f"FOUND minimal CE1 (SMALL={small}): n={n}, text={text.decode()!r}")
                    print(f"  L={L.decode()!r}, p={p}")
                    print(f"  long_prev_reused={st['long_prev_reused']}, events={st['long_reuse_events']}")
                    print(f"  want       = {want.decode()!r}")
                    print(f"  write_cells= {c_bug.decode()!r} (EXACT)")
                    print(f"  write_owned= {o_bug.decode()!r} (CORRUPTED!)")
                    return
    else:
        # Production SMALL=16: directly lift minimal CE1 'accaaccb' (where 'acc' has len 3 > 2)
        # by inflating the 2-byte 'cc' factor to 16 bytes ('c'*16 or 'cd'*8), giving a 17-byte
        # unmarked long rule reused on the IMMEDIATELY FOLLOWING step (same winner, equal loser).
        candidates = [
            b"a" + b"c" * 16 + b"a" + b"a" + b"c" * 16 + b"b",
            b"a" + b"cd" * 8 + b"a" + b"a" + b"cd" * 8 + b"b",
            b"a" + b"c" * 17 + b"a" + b"a" + b"c" * 17 + b"b",
            b"a" + b"cd" * 9 + b"a" + b"a" + b"cd" * 9 + b"b",
        ]
        for text in candidates:
            L, p = bwt_of_text(text)
            want = lf_invert(L, p)
            o_base, c_base, _ = run_cells_model(L, p, small=small)
            assert o_base == want and c_base == want
            # Test with W7 immediate + long_prev_reuse (and without W7!)
            for share_short in ("none", "w7_imm", "all_short"):
                o_bug, c_bug, st = run_cells_model(
                    L, p, small=small, share_short=share_short, reuse_long_prev=True
                )
                if st["long_prev_reused"] > 0 and o_bug != want:
                    assert c_bug == want, "write_cells must still succeed!"
                    print(f"FOUND production CE1 (SMALL={small}, share_short={share_short}): n={len(text)}")
                    print(f"  text       = {text.decode()!r}")
                    print(f"  p={p}, rules={st['rules']}, long_prev_reused={st['long_prev_reused']}")
                    print(f"  first reused long rule: {st['long_reuse_events'][0]}")
                    diffs = [idx for idx in range(len(want)) if want[idx] != o_bug[idx]]
                    print(f"  write_cells: EXACT (0 byte diffs)")
                    print(f"  write_owned: CORRUPTED ({len(diffs)}/{len(want)} bytes wrong, first diff at byte {diffs[0]}: want={want[diffs[0]]:#x} got={o_bug[diffs[0]]:#x})")
                    return
        raise RuntimeError(f"No CE1 found for SMALL={small}")


def find_ce2() -> None:
    print("\n=== CE2: Equal-word, equal-width, bottom-adjacent bands cannot merge/skip top-slot routing ===")
    for n in range(5, 12):
        for seq in itertools.product((b"a"[0], b"b"[0], b"c"[0]), repeat=n):
            text = bytes(seq)
            L, p = bwt_of_text(text)
            want = lf_invert(L, p)
            o_base, _, _ = run_cells_model(L, p, small=16)
            assert o_base == want
            o_bug, c_bug, st = run_cells_model(L, p, small=16, merge_bot_equal=True)
            if st["bot_merged"] > 0 and (o_bug != want or c_bug != want):
                print(f"FOUND minimal CE2: n={n}, text={text.decode()!r}, L={L.decode()!r}, p={p}")
                print(f"  bot_merged={st['bot_merged']}")
                print(f"  want       = {want.decode()!r}")
                print(f"  after merge= {None if o_bug is None else o_bug.decode()!r} (CORRUPTED!)")
                return
    raise RuntimeError("No CE2 found")


def find_ce3() -> None:
    print("\n=== CE3: Sharing a MARKed short join with an unmarked equal-word twin breaks decoding ===")
    for n in range(4, 10):
        for seq in itertools.product((b"a"[0], b"b"[0]), repeat=n):
            text = bytes(seq)
            L, p = bwt_of_text(text)
            want = lf_invert(L, p)
            o_bug, c_bug, st = run_cells_model(L, p, small=16, share_short="all_short", allow_mark_share=True)
            if st["mark_shared"] > 0 and (o_bug != want or c_bug != want):
                print(f"FOUND minimal CE3: n={n}, text={text.decode()!r}, L={L.decode()!r}, p={p}")
                print(f"  mark_shared={st['mark_shared']}, out_owned={o_bug}, out_cells={c_bug} (MARK LOST!)")
                return
    raise RuntimeError("No CE3 found")


def verify_theorem1_exhaustive() -> None:
    print("\n=== Theorem 1: Exhaustive soundness check for unmarked short-word reuse under unmodified write_owned ===")
    total = 0
    for alpha, max_n in (((b"a"[0], b"b"[0]), 9), ((b"a"[0], b"b"[0], b"c"[0]), 6)):
        for n in range(1, max_n + 1):
            for seq in itertools.product(alpha, repeat=n):
                L = bytes(seq)
                for p in range(n):
                    want = lf_invert(L, p)
                    for mode in ("none", "w7_imm", "w7_prev", "all_short"):
                        o, c, _ = run_cells_model(L, p, small=16, share_short=mode)
                        assert o == want and c == want, f"Mismatch on L={L} p={p} mode={mode}"
                    # Also test small=2 to exercise many long-rule + short-rule interactions on tiny columns!
                    for mode in ("w7_prev", "all_short"):
                        o, c, _ = run_cells_model(L, p, small=2, share_short=mode)
                        assert o == want and c == want, f"Mismatch on L={L} p={p} small=2 mode={mode}"
                    total += 1
    print(f"PASSED: {total} exhaustive (L, p) cases x 6 variants = {total * 6} checks, 0 mismatches.")


if __name__ == "__main__":
    find_ce1(small=2)
    find_ce1(small=16)
    find_ce2()
    find_ce3()
    verify_theorem1_exhaustive()
