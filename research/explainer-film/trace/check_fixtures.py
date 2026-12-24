"""Check the film's fixtures against references that did not produce them.

    python3 check_fixtures.py                       # everything that needs no corpus
    python3 check_fixtures.py --corpus wikidata.bz2 # also re-derive the genuine block

What is checked, and against what:

  bytes        libbzip2 (Python's bz2) decompresses the fixture's stream to the text on screen
  bits         every code on screen, concatenated, is the stream's payload; the codes rebuild the
               last column; the CRCs are zlib's CRC-32 with the bit order reversed
  permutation  the rotations are sorted here from scratch, so the last column, the primary row and
               the row-to-text correspondence do not depend on the decoder's own walk
  definition   each return word is compared with a row-by-row walk to the next retained row
  every step   after each splice the smaller exchange must still be the exact first return of the
               original one to the columns that are left, word for word
  the kernel   the genuine block's counts equal the repository's published cost map, which the
               shipped constructor's own instrumentation wrote
"""

from __future__ import annotations

import argparse
import bz2
import csv
import json
import sys
import zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
FIX = HERE.parent / "fixtures"
REPO = HERE.parents[2]
checks = 0


def ok(cond: bool, what: str) -> None:
    global checks
    checks += 1
    if not cond:
        sys.exit(f"FAILED: {what}")


def crc_bzip2(data: bytes) -> int:
    """bzip2's CRC through zlib's: the same polynomial with every bit order mirrored."""
    flip = bytes(int(f"{b:08b}"[::-1], 2) for b in data)
    return int(f"{zlib.crc32(flip):032b}"[::-1], 2)


def miniature(name: str) -> None:
    d = json.loads((FIX / name).read_text())
    text, stream = d["text"].encode(), bytes.fromhex(d["stream"])
    n, block, last = d["n"], bytes(d["block"]), bytes(d["last"])
    ok(bz2.decompress(stream) == text, "libbzip2 decompresses the stream to the text")
    ok(int(d["crc"], 16) == crc_bzip2(text), "block CRC")
    ok(int(d["stream_crc"], 16) == int(d["crc"], 16), "one block, so the stream CRC is the block's")

    # RLE1: rebuild the text from the block by the fixture's own run list
    back, at = bytearray(), 0
    for r in d["rle1"]:
        back += block[at : r["block_at"]] + bytes([r["byte"]]) * r["length"]
        ok(block[r["block_at"] : r["block_at"] + 5] == bytes([r["byte"]] * 4 + [r["count"]]), "run record")
        at = r["block_at"] + 5
    ok(bytes(back + block[at:]) == text, "RLE1 expands to the text")

    # The rotations, sorted from scratch
    twice = block + block
    order = sorted(range(n), key=lambda i: twice[i : i + n])
    ok(bytes(block[i - 1] for i in order) == last, "last column")
    ok(bytes(block[i] for i in order) == bytes(d["first"]) == bytes(sorted(last)), "first column")
    ok(twice[order[d["primary"]] :][:n] == block, "the primary row is the block itself")
    if len(d["loops"]) == 1:
        ok([order[r] for r in d["loops"][0]] == list(range(n)), "row k of the walk stands at letter k")

    # psi by definition: the k-th c of the first column is the k-th c of the last
    where = {c: [r for r in range(n) if last[r] == c] for c in set(last)}
    seen: dict[int, int] = {}
    for f, c in enumerate(d["first"]):
        ok(d["psi"][f] == where[c][seen.get(c, 0)], "psi matches occurrences in order")
        ok(d["lf"][d["psi"][f]] == f, "lf undoes psi")
        seen[c] = seen.get(c, 0) + 1
    row, out = d["primary"], bytearray()
    for k in range(n):
        ok(d["walk"][k] == row, "walk")
        row = d["psi"][row]
        out.append(last[row])
    ok(bytes(out) == block, "the ordinary walk spells the block")

    # Huffman, MTF and the zero runs
    payload = "".join(f"{b:08b}" for b in stream)
    codes = "".join(s["code"] for s in d["symbols"])
    ok(len(codes) == d["payload_bits"] and codes in payload, "the codes are the stream's own bits")
    col, front, run, place = bytearray(), list(d["alphabet"]), 0, 1
    for s in d["symbols"]:
        ok(s["front"] == front, "list before the symbol")
        ok(len(s["code"]) == d["codebooks"][s["table"]][s["symbol"]], "code length")
        if s["symbol"] < 2:
            col += bytes([front[0]]) * (place * (s["symbol"] + 1))
            place *= 2
        elif s["symbol"] <= len(d["alphabet"]):
            place = 1
            front.insert(0, front.pop(s["symbol"] - 1))
            col.append(front[0])
    ok(bytes(col) == last, "the symbols rebuild the last column")

    induction(d["open"], d, block)
    print(f"{name}: {len(d['open']['steps'])} steps, each an exact first return")


def induction(o: dict, d: dict, block: bytes) -> None:
    n, m, last = d["n"], o["m"], d["last"]
    # retained rows by definition
    kept, r = set(), 0
    while r < n:
        w = 1
        while r + w < n and last[r + w] == last[r]:
            w += 1
        kept |= set(range(r, r + w)) if w <= o["limit"] else {d["primary"]} & set(range(r, r + w))
        r += w
    ok(sorted(kept) == o["retained"] and len(kept) == m, "thin runs and the primary row are retained")

    # The exchange as a plain function on columns: 0..m is the dock, m + r is row r.
    width = [q["width"] for q in o["ribbons"]]
    word = [bytes(q["word"]) for q in o["ribbons"]]
    lands, leaves = list(o["lands"]), list(o["leaves"])

    def table(size: int) -> list[tuple[int, bytes]]:
        start, x = {}, 0
        for q in lands:
            start[q] = x
            x += width[q]
        ok(x == size, "the landing sides tile what is left")
        out = []
        for q in leaves:
            out += [(start[q] + i, word[q]) for i in range(width[q])]
        ok(len(out) == size, "the leaving sides tile what is left")
        ok(sorted(t for t, _ in out) == list(range(size)), "a bijection")
        return out

    rank = {row: k for k, row in enumerate(o["retained"])}
    base = table(m + n)
    for k, row in enumerate(o["retained"]):
        ok(base[k] == (m + row, b""), "slot k of the dock goes to the k-th retained row")
    finish: list[int] = [f for f in range(n) if d["psi"][f] in rank]
    for f in range(n):
        to = d["psi"][f]
        if to in rank:
            ok(base[m + f] == (finish.index(f), b""), "a row whose successor is retained goes to the dock")
        else:
            ok(base[m + f] == (m + to, bytes([last[to]])), "any other row follows its letter")

    size, tape, copied = m + n, 256, bytearray()
    for s in o["steps"]:
        x, y, w = s["into"], s["out"], s["rows"]
        ok((x, y) == (lands[-1], leaves[-1]), "the step takes the last landing and leaving ribbons")
        ok((s["into_width"], s["out_width"]) == (width[x], width[y]) and w == min(width[x], width[y]), "widths")
        ok(s["first_row"] == size - w - m, "it removes the last rows")
        if x == y:
            ok(s["kind"] == "loop", "a ribbon that lands where it leaves")
            lands.pop()
            leaves.pop()
        else:
            ok(bytes(s["joined"]) == word[x] + word[y], "in-word then out-word")
            if word[x] and word[y]:
                ok(s["tape"] == [tape, len(s["joined"])], "a join of two words is copied to the tape")
                tape += len(s["joined"])
                copied += bytes(s["joined"])
            else:
                ok(s["tape"] is None, "a join with an empty word copies nothing")
            if width[x] <= width[y]:
                lands.pop()
                lands.insert(lands.index(y) + 1, x)
                word[x] = bytes(s["joined"])
                if width[x] == width[y]:
                    lands.remove(y)
                    leaves.pop()
                    ok(s["kind"] == "equal", "equal widths")
                else:
                    width[y] -= w
                    ok(s["kind"] == "cut-out", "the leaving ribbon was wider")
            else:
                leaves.pop()
                leaves.insert(leaves.index(x) + 1, y)
                word[y] = bytes(s["joined"])
                width[x] -= w
                ok(s["kind"] == "cut-in", "the landing ribbon was wider")
        size -= w
        # The invariant, against the original exchange: first return to the columns below `size`
        for c, (to, letters) in enumerate(table(size)):
            at, path = base[c]
            while at >= size:
                at, more = base[at][0], base[at][1]
                path = path + more
            ok((at, path) == (to, letters), "still the exact first return")
    ok(size == m and bytes(copied) == bytes(o["tape"]), "only the dock is left")
    ok((lands, leaves) == (o["final_lands"], o["final_leaves"]), "final order")

    # Bands, links and the tour, against the definition
    for k, (to, i) in enumerate(o["links"]):
        row, letters = o["retained"][k], bytearray()
        while True:
            row = d["psi"][row]
            letters.append(last[row])
            if row in kept:
                break
        ok(row == o["retained"][to] and bytes(letters) == bytes(o["bands"][i]["word"]), "link = first return")
        b = o["bands"][i]
        ok(b["source"] <= k < b["source"] + b["width"], "the band covers the link")
    at, spelled = rank[d["primary"]], b""
    for hop, i in o["tour"]:
        ok(hop == at, "tour")
        spelled += bytes(o["bands"][i]["word"])
        at = o["links"][at][0]
    ok(at == rank[d["primary"]] and spelled * (n // len(spelled)) == block, "the tour spells the block")


def genuine(corpus: Path | None) -> None:
    d = json.loads((FIX / "block.json").read_text())
    o = d["open"]
    ok(d["runs"]["thin_rows"] == o["m"] and d["runs"]["thin_rows"] + d["runs"]["thick_rows"] == d["n"], "rows")
    ok(sum(d["code_bytes"].values()) == d["n"] and sum(d["codes"].values()) == o["hops"], "codes and bytes")
    ok(sum(w for _, w, _ in d["strips"]) == d["runs"]["thick_rows"] and len(d["strips"]) == o["strips"], "strips")
    parts = d["parts"]
    ok(len(parts["hops"]) == 96 and sum(parts["hops"]) == o["hops"], "the tour's parts cover it once")
    ok(sorted(parts["order"]) == list(range(96)) and parts["order"][0] == 0, "the parts' order")
    table = REPO / "research/cost-map/results/block-costs.tsv"
    row = next(r for r in csv.DictReader(table.open(), delimiter="\t") if int(r["block"]) == d["index"])
    same = {
        "n": d["n"], "out_bytes": d["out_bytes"], "m": o["m"], "strips": o["strips"], "init_nodes": o["ribbons"],
        "steps": o["steps"], "self_close": o["loop"], "bot_wins": o["cut_out"], "top_wins": o["cut_in"],
        "equal": o["equal"], "removed_sum": d["n"], "removed_med": o["removed_median"],
        "removed_max": o["removed_max"], "puts": o["copies"], "put_bytes": o["tape_bytes"], "bands": o["bands"],
        "tour_len": o["hops"], "long_spells": d["codes"]["long"], "mtf_runs": d["runs"]["records"],
    }  # fmt: skip
    for k, v in same.items():
        ok(int(row[k]) == v, f"cost map: {k} is {row[k]}, the fixture says {v}")
    print(f"block.json: {len(same)} counts equal the published cost map's row for block {d['index']}")
    if corpus:
        raw = corpus.read_bytes()
        whole = bz2.decompress(raw)  # libbzip2, on the whole corpus
        start = 13  # block 0 of this corpus is the 13-byte head of the file
        text = whole[start : start + d["out_bytes"]]
        ok(crc_bzip2(text) == int(d["crc"], 16), "the block's CRC, over libbzip2's bytes")
        ok(text.startswith(d["text_first"].encode("latin1")), "the block's first bytes")
        # The block's own bytes, before the counts are undone: the same text with RLE1 put back
        coded, k = bytearray(), 0
        while k < len(text):
            r = 1
            while k + r < len(text) and r < 4 + 255 and text[k + r] == text[k]:
                r += 1
            coded += text[k : k + 1] * min(r, 4) + (bytes([r - 4]) if r >= 4 else b"")
            k += r
        ok(len(coded) == d["n"], "the block's length")
        for w in d["words"]:
            word = w["text"].encode("latin1")
            ok(len(word) == w["bytes"] and len(w["at"]) == w["links"], "a word's length and uses")
            ok(sum(w["bands"]) == w["links"], "its kept rows are the bands'")
            for at in w["at"]:
                ok(coded[at : at + len(word)] == word, "a word shown lands on its own text")
        print("block.json: agrees with libbzip2's output for the corpus")


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--corpus", type=Path)
    a = ap.parse_args()
    miniature("mini.json")
    miniature("loop.json")
    genuine(a.corpus)
    print(f"{checks:,} checks passed")
