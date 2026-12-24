"""Write the film's fixtures: everything a frame shows about data comes from these files.

    python3 make_fixtures.py                       # the two miniatures
    python3 make_fixtures.py --corpus wikidata.bz2 # and the genuine block

The miniatures are compressed here by libbzip2 (Python's `bz2`), then read back by `bz2ref.py` and
induced by `open_model.py`. The genuine block is block 1 of the repository's Wikidata corpus; the
same model reproduces that block's row of the published cost map (see check_fixtures.py).
"""

from __future__ import annotations

import argparse
import bz2
import hashlib
import json
from collections import Counter, defaultdict
from pathlib import Path

import bz2ref as z
import open_model as om

HERE = Path(__file__).resolve().parent
OUT = HERE.parent / "fixtures"
SCHEMA = "mibz2-film/1"
PARTS = 96  # src/open/out_tail_tour.rs: N


def dump(name: str, data: dict) -> None:
    """One value per line at the top two levels: readable, and small diffs."""

    def flat(v):
        return json.dumps(v, ensure_ascii=True, separators=(",", ":"))

    lines = []
    for k, v in data.items():
        if isinstance(v, dict):
            inner = ",\n".join(f"    {flat(a)}: {flat(b)}" for a, b in v.items())
            lines.append(f"  {flat(k)}: {{\n{inner}\n  }}")
        elif isinstance(v, list) and v and isinstance(v[0], dict):
            inner = ",\n".join(f"    {flat(a)}" for a in v)
            lines.append(f"  {flat(k)}: [\n{inner}\n  ]")
        else:
            lines.append(f"  {flat(k)}: {flat(v)}")
    OUT.mkdir(exist_ok=True)
    (OUT / name).write_text("{\n" + ",\n".join(lines) + "\n}\n")
    print(f"{name}: {(OUT / name).stat().st_size:,} bytes")


def symbols(b: z.Block, first: int = 0, last: int | None = None) -> list[dict]:
    """The Huffman symbols with what each one did to the move-to-front list and the column."""
    front, out, run, place, row = list(b.alphabet), [], 0, 1, 0
    for k, s in enumerate(b.symbols):
        e = {
            "at": s.at - b.symbols_at,
            "code": s.code,
            "table": s.table,
            "symbol": s.sym,
            "front": list(front),
        }
        if s.sym <= z.RUNB:
            add = place * (s.sym + 1)
            e |= {"name": "AB"[s.sym], "byte": front[0], "row": row, "rows": add}
            run, place, row = run + add, place * 2, row + add
        elif s.sym == b.eob:
            e |= {"name": "END", "byte": None, "row": row, "rows": 0}
        else:
            run, place = 0, 1
            c = front.pop(s.sym - 1)
            front.insert(0, c)
            e |= {"name": str(s.sym - 1), "byte": c, "row": row, "rows": 1}
            row += 1
        if k >= first and (last is None or k < last):
            out.append(e)
        if last is not None and k >= last:
            break
    return out


def open_part(o: om.Open) -> dict:
    bands = om.seal(o)
    links = om.wire(o, bands)
    hops = om.tour(o, links)
    ribbons0 = om.build(o.last, o.primary, o.limit)
    return {
        "limit": o.limit,
        "m": o.m,
        "retained": o.retained,
        "strips": [{"row": r, "width": w, "byte": c, "from": o.lf[r]} for r, w, c in o.strips],
        "ribbons": [
            {"id": r.id, "kind": r.kind, "width": r.width, "word": list(r.word), "lands": r.lands, "leaves": r.leaves}
            for r in ribbons0.ribbons
        ],
        "lands": o.lands0,
        "leaves": o.leaves0,
        "steps": [
            {
                "kind": s.kind,
                "into": s.into,
                "out": s.out,
                "into_width": s.into_width,
                "out_width": s.out_width,
                "rows": s.rows,
                "first_row": s.left,
                "into_word": list(s.into_word),
                "out_word": list(s.out_word),
                "joined": list(s.joined),
                "tape": list(s.tape) if s.tape else None,
            }
            for s in o.steps
        ],
        "final_lands": o.lands,
        "final_leaves": o.leaves,
        "final_width": o.width,
        "final_word": [list(w) for w in o.word],
        "tape": list(o.tape),
        "bands": [
            {"at": b.at, "width": b.width, "source": b.source, "letter": b.letter, "word": list(b.word)}
            for b in bands
        ],
        "links": [list(x) for x in links],
        "tour": [list(x) for x in hops],
    }


def miniature(name: str, text: bytes, limit: int) -> None:
    stream = bz2.compress(text, 9)
    blks, combined = z.blocks(stream)
    assert len(blks) == 1
    b = blks[0]
    o = om.induce(om.build(b.last, b.primary, limit))
    n = o.n
    block = z.walk(b.last, b.primary)
    walk, row = [], b.primary
    for _ in range(n):
        walk.append(row)
        row = o.psi[row]
    # The rows fall into loops. A block that repeats itself exactly has several, all spelling the
    # same letters; each is listed from the row that stands before the block's first letter.
    loops, seen = [], set()
    for start in [b.primary, *range(n)]:
        if start in seen:
            continue
        loop, r = [], start
        while r not in seen:
            seen.add(r)
            loop.append(r)
            r = o.psi[r]
        for k in range(len(loop)):
            turned = loop[k:] + loop[:k]
            if bytes(b.last[o.psi[q]] for q in turned) == block[: len(loop)]:
                loops.append(turned)
                break
    assert sum(map(len, loops)) == n and loops[0][0] == b.primary
    rr, at, i = [], 0, 0
    while i < len(text):
        j = i
        while j < len(text) and text[j] == text[i] and j - i < 255:
            j += 1
        if j - i >= 4:
            rr.append({"text_at": i, "block_at": at, "byte": text[i], "length": j - i, "count": j - i - 4})
            at += 5
        else:
            at += j - i
        i = j
    dump(
        name,
        {
            "schema": SCHEMA,
            "kind": "miniature",
            "text": text.decode("ascii"),
            "stream": stream.hex(),
            "n": n,
            "block": list(block),
            "rle1": rr,
            "primary": b.primary,
            "first": sorted(b.last),
            "last": list(b.last),
            "psi": o.psi,
            "lf": o.lf,
            "walk": walk,
            "loops": loops,
            "alphabet": b.alphabet,
            "codebooks": b.lengths,
            "selectors": b.selectors,
            "payload_bits": b.end_at - b.symbols_at,
            "symbols": symbols(b),
            "runs": [{"row": r, "width": w, "byte": c} for r, w, c in om.runs(b.last)],
            "crc": f"{b.crc:08x}",
            "stream_crc": f"{combined:08x}",
            "open": open_part(o),
        },
    )


def klass(word: bytes) -> str:
    return "letter" if len(word) == 1 else "short" if len(word) <= 16 else "long"


def genuine(corpus: Path, index: int = 1) -> None:
    raw = corpus.read_bytes()
    blks, _ = z.blocks(raw, index + 1)
    b = blks[index]
    o = om.induce(om.build(b.last, b.primary))
    bands = om.seal(o)
    links = om.wire(o, bands)
    hops = om.tour(o, links)
    spelled = om.spell(o, bands, hops)
    assert spelled == z.walk(b.last, b.primary)
    out = z.unrle1(spelled)
    assert z.crc32(out) == b.crc
    runs = list(om.runs(b.last))
    kinds = Counter(s.kind for s in o.steps)
    removed = sorted(s.rows for s in o.steps)
    codes, bytes_ = Counter(), Counter()
    for _, i in hops:
        k = klass(bands[i].word)
        codes[k] += 1
        bytes_[k] += len(bands[i].word)
    distinct = {x.word for x in bands}
    start = om.build(b.last, b.primary)  # the exchange before any step

    # What the ordinary walk's addresses look like, at the 4 bytes a row that libbzip2's table takes
    row, visits = b.primary, []
    lines = pages = 0
    for k in range(o.n):
        nxt = o.psi[row]
        if k < 240:
            visits.append(row)
        lines += (row * 4) // 64 != (nxt * 4) // 64
        pages += (row * 4) // 4096 != (nxt * 4) // 4096
        row = nxt
    # The elimination, as rows left after each step, sampled evenly in steps
    left, x = [o.n], o.n
    for s in o.steps:
        x -= s.rows
        left.append(x)
    samples = [left[len(o.steps) * i // 400] for i in range(401)]
    # The tour in 96 parts: part i starts at the i-th of 96 evenly spaced ranks and ends where
    # another part starts (src/open/out_tail_tour.rs, chase_pages)
    place = {r: k for k, (r, _) in enumerate(hops)}
    starts = [(o.retained.index(b.primary) + i * o.m // PARTS) % o.m for i in range(PARTS)]
    order = sorted(range(PARTS), key=lambda i: place[starts[i]])
    ends = [place[starts[i]] for i in order[1:]] + [len(hops)]
    parts = [0] * PARTS
    for i, end in zip(order, ends):
        parts[i] = end - place[starts[i]]
    # Where each hop's word lands in the block
    landed, offset = defaultdict(list), 0
    for _, i in hops:
        landed[bands[i].word].append(offset)
        offset += len(bands[i].word)
    shared = sorted(bands, key=lambda q: -q.width * len(q.word))
    pick = [shared[0]] + [q for q in shared if len(q.word) <= 60][:3]
    dump(
        "block.json",
        {
            "schema": SCHEMA,
            "kind": "genuine",
            "corpus": corpus.name,
            "corpus_bytes": len(raw),
            "corpus_sha256": hashlib.sha256(raw).hexdigest(),
            "index": index,
            "first_bit": b.at,
            "n": o.n,
            "out_bytes": len(out),
            "primary": b.primary,
            "crc": f"{b.crc:08x}",
            "alphabet": b.alphabet,
            "codebooks": b.lengths,
            "selectors": len(b.selectors),
            "selectors_first": b.selectors[:64],
            "payload_bits": b.end_at - b.symbols_at,
            "symbol_count": len(b.symbols),
            "symbols_first": 36,
            "symbols": [
                {k: v for k, v in e.items() if k != "front"} for e in symbols(b, 36, 66)
            ],
            "runs": {
                "all": len(runs),
                "thin": sum(1 for r in runs if r[1] <= o.limit),
                "thick": sum(1 for r in runs if r[1] > o.limit),
                "thin_rows": sum(r[1] for r in runs if r[1] <= o.limit),
                "thick_rows": sum(r[1] for r in runs if r[1] > o.limit),
                "longest": max(r[1] for r in runs),
                # The decoder's run records hold at most 127 rows each (`CAP`, src/runs.rs)
                "records": sum(-(-r[1] // 127) for r in runs),
            },
            "open": {
                "limit": o.limit,
                "m": o.m,
                "strips": len(o.strips),
                "ribbons": len(o.ribbons),
                "steps": len(o.steps),
                "equal": kinds["equal"],
                "cut_out": kinds["cut-out"],
                "cut_in": kinds["cut-in"],
                "loop": kinds["loop"],
                "removed_mean": round(o.n / len(o.steps), 2),
                "removed_median": removed[len(removed) // 2],
                "removed_max": removed[-1],
                "copies": o.puts,
                "tape_bytes": len(o.tape),
                "bands": len(bands),
                "hops": len(hops),
                "distinct_words": len(distinct),
                "distinct_bytes": sum(map(len, distinct)),
            },
            "codes": {k: codes[k] for k in ("letter", "short", "long")},
            "code_bytes": {k: bytes_[k] for k in ("letter", "short", "long")},
            "walk_first": visits,
            "walk_new_line": lines,
            "walk_new_page": pages,
            "left": samples,
            "first_steps": [
                [s.kind, s.rows, s.joined[:24].decode("latin1")] for s in o.steps[:40]
            ],
            "strips": [[r, w, c] for r, w, c in o.strips],
            "strip_from": [o.lf[r] for r, _, _ in o.strips],
            "exchange": {
                "width": [r.width for r in start.ribbons],
                "kind": "".join({"strip": "s", "from-dock": "f", "to-dock": "t"}[r.kind] for r in start.ribbons),
                "lands": start.lands0,
                "leaves": start.leaves0,
            },
            "words": [
                {
                    "links": len(landed[q.word]),
                    "bytes": len(q.word),
                    "text": q.word.decode("latin1"),
                    "bands": [b.width for b in bands if b.word == q.word],
                    "at": landed[q.word],
                }
                for q in pick
            ],
            "parts": {"hops": parts, "order": order},
            "tour_first": [[r, bands[i].word[:40].decode("latin1"), len(bands[i].word)] for r, i in hops[:48]],
            "text_first": out[:600].decode("latin1"),
        },
    )


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--corpus", type=Path, help="wikidata.bz2, as bench/corpus.sh fetches it")
    a = ap.parse_args()
    miniature("mini.json", b"a banana, a banana, a banana!!!!!!", 2)
    miniature("loop.json", b"bananabananabanana", 2)
    if a.corpus:
        genuine(a.corpus)
