"""Reconstruct the three evacuation counts, without running any timed kernel.
Python 3.10+, NumPy. Pass the pinned wikidata.bz2 or the directory of wNN.bin
windows from the bench-data branch. See README.md for reproduction.
"""
from pathlib import Path
import argparse
import bz2
import csv
import hashlib
import json
import re
import sys
import numpy as np

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "research/explainer-film/trace"))
import bz2ref as z

SPEC = json.loads((ROOT / "bench/wikidata.json").read_text())
N, K, INLINE = 96, 256, 16


def window_streams(folder):
    # A marker scan for this exact pinned fixture only. The SHA of the final
    # corpus must match the stream produced by examples/windows.rs.
    start, end = (f"{magic:048b}" for magic in (z.BLOCK_MAGIC, z.END_MAGIC))
    for w in SPEC["windows"]:
        raw = (folder / (w["name"] + ".bin")).read_bytes()
        assert hashlib.sha256(raw).hexdigest() == w["sha256"]
        bits = f"{int.from_bytes(raw, 'big'):0{8*len(raw)}b}"
        matches = list(re.finditer(start + "|" + end, bits))
        parts, crc = [], 0
        for a, b in zip(matches, matches[1:]):
            if a.group() == start:
                parts.append(bits[a.start():b.start()])
                crc = (((crc << 1) & 0xffffffff) | (crc >> 31)) ^ int(bits[a.end():a.end()+32], 2)
        assert len(parts) == w["blocks"]
        body = "".join(parts) + end + f"{crc:032b}"
        body += "0" * (-len(body) % 8)
        stream = b"BZh9" + int(body, 2).to_bytes(len(body)//8, "big")
        assert len(stream) == w["stream_bytes"]
        yield stream


def corpus(source):
    data = b"".join(window_streams(source)) if source.is_dir() else source.read_bytes()
    assert len(data) == SPEC["corpus_bytes"]
    assert hashlib.sha256(data).hexdigest() == SPEC["corpus_sha256"]
    return data


def blocks(data):
    pos = 0
    for w in SPEC["windows"]:
        assert data[pos:pos+4] == b"BZh9"
        r = z.Bits(data, (pos+4)*8)
        for _ in range(w["blocks"]):
            yield z.read_block(r, keep=False)
        assert r.bits(48) == z.END_MAGIC
        r.bits(32)
        pos += w["stream_bytes"]
        assert (r.at+7)//8 == pos
    assert pos == len(data)


def reconstruct(b):
    # Equivalent to open_model.py's retained set and direct_first_return.
    # Stable sort gives psi. A code is one hop between successive retained rows.
    last = b.last
    n = len(last)
    a = np.frombuffer(last, np.uint8)
    psi = memoryview(np.argsort(a, kind="stable").astype(np.int32))
    bounds = np.r_[0, np.flatnonzero(a[1:] != a[:-1])+1, n]
    sizes = np.diff(bounds)
    keep = np.repeat(sizes <= 16, sizes)
    keep[b.primary] = True
    ranks = np.flatnonzero(keep)
    m = len(ranks)
    root = int(np.searchsorted(ranks, b.primary))
    anchors = ranks[(root + np.arange(N)*m//N) % m]
    flags = bytearray(keep)
    for index in anchors:
        flags[index] = 2
    row = b.primary
    text = bytearray(n)
    starts, offsets = [], []
    for i in range(n):
        tag = flags[row]
        if tag:
            if tag == 2:
                starts.append(len(offsets))
            offsets.append(i)
        row = psi[row]
        text[i] = last[row]
    assert row == b.primary and len(starts) == N and len(offsets) == m
    offsets.append(n)
    starts.append(m)
    pages = [(lo, min(lo+K, stop), seg) for seg, (begin, stop) in
             enumerate(zip(starts, starts[1:])) for lo in range(begin, stop, K)]
    return bytes(text), offsets, pages


# RLE1 represents four identical octets plus a count by 4+count copies.
# The net change relative to the five encoded octets may be negative.
RUN = re.compile(rb"(.)\1{3}(.)", re.S)


def cross(raw, offsets, pages, policy, until=None):
    """Replay until the first evacuation, not the later spelling or CRC kernel."""
    safe = len(raw) - 2*K*len(pages)
    done = shift = 0
    for i, (lo, hi, seg) in enumerate(pages):
        if i == until:
            return i, lo, shift, "probe"
        if offsets[lo] + shift + (hi-lo)*INLINE > safe:
            return i, lo, shift, "entry"
        if policy != "page":
            for j in range(lo, hi):
                end = offsets[j+1]
                if end-offsets[j] > INLINE and end+shift+(hi-j-1)*INLINE > safe:
                    return i, j+1, shift, "long"
        if policy == "settled" and offsets[hi]-done >= 8192:
            # Only committed raw bytes change length. Keep up to four seam
            # bytes, but never carry a suffix of an already expanded run.
            end = offsets[hi]
            change = high = 0
            keep_from = end-4
            for match in RUN.finditer(raw, done, end):
                change += match[2][0]-1
                high = max(high, change)
                keep_from = max(keep_from, match.end())
            if end + shift + high <= safe:
                done = keep_from
                shift += change
    raise ValueError("no crossing in fixture")


def logged(pages, i, start):
    # Grouping and explicit loads in research/distillate/src/tour.rs.
    _, hi, seg = pages[i]
    fragments = [hi-start] + [z-a for a, z, _ in pages[i+1:]]
    later = N-1-seg
    f = len(fragments)-1
    copies = sum((n*2+63)//64 for n in fragments)
    return copies+2*(f+later), copies, 4*sum(fragments)+4*f+10*later


def read(path):
    with (ROOT / "research" / path).open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def accounting(data):
    costs = read("cost-map/results/block-costs.tsv")
    checks = {int(r["block"]): r for r in read("distillate/checks.tsv")}
    fp = {int(r["block"]): tuple(int(r[k]) for k in ("loads", "stores", "bytes"))
          for r in read("distillate/results/footprint-233.tsv") if r["stage"] == "evac"}
    assert set(fp) == set(checks) == {int(r["block"]) for r in costs if r["is_open"] == "1"}
    # libbzip2 independently checks the streams, including the combined CRCs.
    decoded = bz2.decompress(data)
    assert len(decoded) == SPEC["decoded_bytes"]
    pos = 0
    for i, (cost, b) in enumerate(zip(costs, blocks(data), strict=True)):
        size = int(cost["out_bytes"])
        ref = decoded[pos:pos+size]
        pos += size
        assert int(cost["block"]) == i and len(b.last) == int(cost["n"])
        if i not in checks:
            continue
        check = checks[i]
        assert f"{b.crc:08x}" == check["crc"] == check["decoder_crc"]
        assert check["outcome"] == "1" and check["byte_exact"] == "true"
        raw, offsets, pages = reconstruct(b)
        assert RUN.sub(lambda z: z[1]*(4+z[2][0]), raw) == ref
        m = len(offsets)-1
        assert m == int(cost["m"]) == int(check["m"])
        assert len(pages) == int(cost["num_pages"]) == int(check["pages"])
        p, a, _, _ = cross(raw, offsets, pages, "page")
        q, u, _, how = cross(raw, offsets, pages, "plain")
        r, v, shift, settled_how = cross(raw, offsets, pages, "settled")
        assert m-u == int(cost["evac_codes"])
        loads, stores, volume = logged(pages, r, v)
        assert (loads, stores, volume) == fp[i], (i, fp[i], loads, stores, volume)
        # Independent inverse check from the previous investigation.
        h, odd = divmod(loads-stores, 2)
        g, rem = divmod(volume-4*(m-u)-4*h, 6)
        flagged = bool(odd or rem or not 0 <= g < N or g > h-g)
        assert flagged == (u != v)  # observed on this fixture only
        if a != u:
            assert how == "long" and p == q+1 and a == pages[q][1] and u < a
        else:
            assert how == "entry" and p == q
        # Compare the first page where the plain and settled decisions diverge.
        first = min(q, r)
        lo, hi, _ = pages[first]
        safe = len(raw) - len(pages)*2*K
        # A negative entry margin or post-LONG margin means evacuate.
        # For the five flagged rows the offset at this page equals that at r.
        if r > first:
            _, _, same_shift, _ = cross(raw, offsets, pages, "settled", until=first)
            assert same_shift == shift
        entry_margin = safe-offsets[lo]-(hi-lo)*INLINE
        trigger = u if how == "long" else (v if settled_how == "long" else None)
        if trigger is not None:
            assert lo < trigger <= hi and offsets[trigger]-offsets[trigger-1] > INLINE
        yield dict(block=i, pages=len(pages), page_only=m-a, plain=m-u, settled=m-v,
                   plain_minus_page=a-u, plain_minus_settled=v-u,
                   prev_flag=int(flagged), page_at=p, plain_at=q, settled_at=r,
                   plain_trigger=how, settled_trigger=settled_how, shift=shift,
                   first_page=first, count=hi-lo, entry_margin=entry_margin,
                   long_index1=trigger-lo if trigger is not None else "",
                   long_len=offsets[trigger]-offsets[trigger-1] if trigger is not None else "",
                   long_margin=safe-offsets[trigger]-(hi-trigger)*INLINE if trigger is not None else "",
                   loads=loads, stores=stores, bytes=volume)
    assert pos == len(decoded)


def report(rows):
    assert len(rows) == 233
    def total(k):
        return sum(r[k] for r in rows)
    a = [r for r in rows if r["plain_minus_page"]]
    b = [r for r in rows if r["prev_flag"]]
    intersection = {r["block"] for r in a} & {r["block"] for r in b}
    print("Corpus SHA-256:", SPEC["corpus_sha256"])
    print("Blocks:", sum(w["blocks"] for w in SPEC["windows"]), "Open:", len(rows))
    print("Open checks: decoded bytes, CRC fields, m, pages, plain counts and settled EVAC triples all match")
    print("Totals: page-only, plain, settled:", total("page_only"), total("plain"), total("settled"))
    print("Plain minus page-only:", total("plain_minus_page"), "on", len(a), "blocks")
    print("Plain minus settled:", total("plain_minus_settled"), "on", len(b), "blocks")
    print("Intersection:", sorted(intersection))
    print("Plain minus page-only on flagged blocks:", sum(r["plain_minus_page"] for r in b))
    print("All three counts agree:", len(rows)-len(a)-len(b)+len(intersection))
    for group, delta in ((a, "plain_minus_page"), (b, "plain_minus_settled")):
        print(delta, "by block:", " ".join(f"{r['block']}={r[delta]:+}" for r in group))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with assertions enabled")
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path, help="wikidata.bz2 or pinned windows directory")
    parser.add_argument("--tsv", action="store_true", help="print full ledger instead of summary")
    args = parser.parse_args()
    results = list(accounting(corpus(args.source)))
    if args.tsv:
        writer = csv.DictWriter(sys.stdout, fieldnames=list(results[0]), delimiter="\t", lineterminator="\n")
        writer.writeheader()
        writer.writerows(results)
    else:
        report(results)
