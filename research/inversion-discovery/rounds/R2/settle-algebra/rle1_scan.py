"""Decoder-side RLE1 scan with kept words as black boxes, checked against the full greedy parse.

The settle sees the spelled text as a sequence of visit regions.  KEPT words (inert: no 4 equal consecutive
bytes; precomputed per distinct word: first <= 4 bytes, last byte, suffix run length <= 3) are never scanned
inside.  Claim (exactness): processing per-byte regions byte by byte, and for each kept word only its first
min(4, len) bytes plus a jump to its suffix state, finds exactly the frames (start, count) of the greedy
parse of the whole text; a kept word is DEMOTED (per-byte path) iff it holds a frame's count byte, which can
only be one of its first 4 bytes.  A kept word without a count byte is emitted verbatim.
Check: on captured blocks (Open's tour words) and on adversarial random word sequences over {a, b}.
usage: python3 rle1_scan.py ID [ID ...]
"""
from __future__ import annotations

import os
import random
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import crcalg as A  # noqa: E402


def inert(w: bytes) -> bool:
    return not any(w[i] == w[i + 1] == w[i + 2] == w[i + 3] for i in range(len(w) - 3))


def suffix_run(w: bytes) -> int:
    r = 1
    while r < 3 and r < len(w) and w[-1 - r] == w[-1]:
        r += 1
    return r


def scan(words, kept):
    """words: list of bytes in emission order; kept: list of bool (candidate kept words, inert, len >= 8).
    Returns frames [(start, count)] in text coordinates, demoted indices, bytes actually scanned."""
    frames, demoted = [], []
    prev, run, pending = -1, 0, False      # greedy state: previous byte, its run length (1..3), count due
    pos = 0
    scanned = 0
    for idx, w in enumerate(words):
        L = len(w)
        upto = L if not kept[idx] else min(4, L)
        j = 0
        touched = False
        while j < upto:
            c = w[j]
            scanned += 1
            if pending:                     # this byte is a count byte
                frames.append((pos + j - 4, c))
                pending = False
                prev, run = -1, 0
                if kept[idx]:
                    touched = True
                j += 1
                continue
            run = run + 1 if c == prev else 1
            prev = c
            if run == 4:
                pending = True
            j += 1
        if kept[idx] and touched:
            # demote: re-scan the rest of the word byte by byte (state continues exactly)
            demoted.append(idx)
            while j < L:
                c = w[j]
                scanned += 1
                if pending:
                    frames.append((pos + j - 4, c))
                    pending = False
                    prev, run = -1, 0
                    j += 1
                    continue
                run = run + 1 if c == prev else 1
                prev = c
                if run == 4:
                    pending = True
                j += 1
        elif kept[idx] and L > upto:
            # jump: inert interior cannot hold a quartet; state = local suffix run (no frame in progress,
            # because a frame overlapping bytes >= 4 of an inert word would need a quartet inside it)
            assert not pending
            prev, run = w[-1], suffix_run(w)
        pos += L
    if pending:
        raise ValueError("RunUnfinished")
    return frames, demoted, scanned


def check(words, kept_cand):
    T = np.frombuffer(b"".join(words), np.uint8)
    try:
        fs, fk = A.rle1_frames(T)
    except ValueError:
        try:
            scan(words, kept_cand)
        except ValueError:
            return "unfinished-both"
        raise AssertionError("RunUnfinished missed")
    frames, demoted, scanned = scan(words, kept_cand)
    assert [f[0] for f in frames] == fs.tolist() and [f[1] for f in frames] == fk.tolist()
    # demotion rule = kept word holding a count byte
    starts = np.cumsum([0] + [len(w) for w in words])
    cbytes = set((fs + 4).tolist())
    exp = [i for i, k in enumerate(kept_cand) if k and any(starts[i] <= c < starts[i + 1] for c in cbytes)]
    assert exp == demoted, (exp, demoted)
    # count byte of a demoted word is among its first 4 bytes
    for i in demoted:
        assert min(c - starts[i] for c in cbytes if starts[i] <= c < starts[i + 1]) < 4
    return scanned


def stress(trials=20000, seed=7):
    rnd = random.Random(seed)
    tot = 0
    for _ in range(trials):
        dic = []
        for _ in range(rnd.randrange(2, 8)):
            L = rnd.choice([1, 2, 3, 5, 8, 9, 12, 17, 20, 25])
            w = bytes(rnd.choice(b"aab") for _ in range(L))
            dic.append(w)
        words = [rnd.choice(dic) for _ in range(rnd.randrange(1, 25))]
        kept = [len(w) >= 8 and inert(w) for w in words]
        r = check(words, kept)
        tot += 1
    return tot


if __name__ == "__main__":
    print("adversarial random word sequences:", stress(), "OK")
    sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    from count import load_lts, tour  # noqa: E402
    for i in [int(x) for x in sys.argv[1:]]:
        m, L, T, sa = load_lts(i)
        t, lens = tour(L, sa, m["primary"], m["n"])
        Tb = T.tobytes()
        words = [Tb[a:a + l] for a, l in zip(t.tolist(), lens.tolist())]
        kept = [len(w) > 16 and inert(w) for w in words]
        scanned = check(words, kept)
        print(f"block {i}: frames exact, demotions exact; bytes scanned {scanned:,} of {len(Tb):,} ({scanned/len(Tb):.4f})")
