#!/usr/bin/env python3
"""derive.py: compute the derived arrays of every captured block once (see load.py), check them
against the block CRC (after RLE1 decoding) and, for x1 blocks, against block-costs.tsv. Writes
ROOT/derived/<tag>-b<idx>/ and ROOT/MANIFEST.json (SHA-256 of every file)."""
import binascii
import hashlib
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from load import ROOT, blocks  # noqa: E402

REPO = Path(__file__).resolve().parents[4]
LIMIT = 16
REV8 = bytes(int(f"{i:08b}"[::-1], 2) for i in range(256))


def bzcrc(b: bytes) -> int:
    c = binascii.crc32(b.translate(REV8)) & 0xFFFFFFFF
    return int(f"{c:032b}"[::-1], 2)


def unrle1(t: bytes) -> bytes:
    out, i, n = bytearray(), 0, len(t)
    while i < n:
        c = t[i]
        j = i
        while j < n and j - i < 4 and t[j] == c:
            j += 1
        out += t[i:j]
        if j - i == 4 and j < n:
            out += bytes([c]) * t[j]
            j += 1
        i = j
    return bytes(out)


def strips(L, p):
    n = len(L)
    cnt = np.bincount(L, minlength=256)
    at = np.concatenate([[0], np.cumsum(cnt)[:-1]]).astype(np.int64)
    chg = np.flatnonzero(np.diff(L.astype(np.int16))) + 1
    starts = np.concatenate([[0], chg])
    ends = np.concatenate([chg, [n]])
    v = []
    for i, j in zip(starts.tolist(), ends.tolist()):
        c = int(L[i]); w = j - i; to = int(at[c]); at[c] += w
        if w > LIMIT:
            if i <= p < j:
                k = p - i
                if k > 0:
                    v.append((i, to, k, c))
                if k + 1 < w:
                    v.append((p + 1, to + k + 1, w - k - 1, c))
            else:
                v.append((i, to, w, c))
    return np.array(v, dtype=np.int64).reshape(-1, 4)


def main():
    costs = {}
    tsv = REPO / "research/cost-map/results/block-costs.tsv"
    lines = tsv.read_text().splitlines()
    hdr = lines[0].split("\t")
    for r in lines[1:]:
        f = dict(zip(hdr, r.split("\t")))
        costs[int(f["block"])] = f
    manifest = {}
    for tag, idx in blocks():
        meta = next(json.loads(x) for x in (ROOT / f"meta-{tag}.jsonl").read_text().splitlines()
                    if json.loads(x)["idx"] == idx)
        L = np.fromfile(ROOT / f"{tag}-b{idx}.L", dtype=np.uint8)
        n, p = len(L), meta["orig_ptr"]
        assert n == meta["n"]
        order = np.argsort(L, kind="stable").astype(np.uint32)  # order[j] = row i with LF(i) = j
        psi = order                                              # forward successor: tt[j] >> 8
        o = psi.tolist(); r = o[p]; walk = np.empty(n, np.uint32); wl = [0] * n
        for k in range(n):
            wl[k] = r; r = o[r]
        walk[:] = wl
        assert walk[-1] == p
        pos = np.empty(n, np.uint32); pos[walk] = np.arange(n, dtype=np.uint32)
        text = L[walk]
        out = unrle1(text.tobytes())
        crc_ok = bzcrc(out) == meta["crc"]
        st = strips(L, p)
        thin = np.ones(n, bool)
        for a, _, w, _ in st.tolist():
            thin[a:a + w] = False
        Sw = np.flatnonzero(thin[walk]).astype(np.uint32)      # output offsets of thin emissions
        S = walk[Sw]
        off = Sw
        wlen = np.diff(np.concatenate([Sw, [Sw[0] + n]])).astype(np.uint32)
        meta.update(out_bytes=len(out), m=int(len(S)), strips=int(len(st)),
                    long_words=int((wlen > 16).sum()), literal_visits=int((wlen == 1).sum()),
                    crc_ok=bool(crc_ok))
        chk = {}
        if tag == "x1":
            c = costs[idx]
            for k_ours, k_theirs in (("m", "m"), ("strips", "strips"), ("long_words", "long_spells"),
                                     ("out_bytes", "out_bytes")):
                chk[k_ours] = [meta[k_ours], int(c[k_theirs])]
            chk["n"] = [n, int(c["n"])]
        meta["checks"] = chk
        d = ROOT / "derived" / f"{tag}-b{idx}"
        d.mkdir(parents=True, exist_ok=True)
        for k, a in (("psi", psi), ("walk", walk), ("pos", pos), ("text", text), ("thin", thin),
                     ("S", S), ("wlen", wlen), ("off", off), ("strips", st)):
            np.save(d / f"{k}.npy", a)
        (d / "meta.json").write_text(json.dumps(meta, indent=1) + "\n")
        print(tag, idx, json.dumps({k: meta[k] for k in ("n", "m", "strips", "long_words", "literal_visits", "crc_ok")}), chk)
    for f in sorted(ROOT.rglob("*")):
        if f.is_file() and f.name != "MANIFEST.json":
            manifest[str(f.relative_to(ROOT))] = hashlib.sha256(f.read_bytes()).hexdigest()
    (ROOT / "MANIFEST.json").write_text(json.dumps(manifest, indent=1) + "\n")


if __name__ == "__main__":
    main()
