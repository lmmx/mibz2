"""Cross-check the release walk against its permutation, its queue obligations and prior counts."""
import csv
import sys
from collections import Counter, defaultdict
from pathlib import Path
from statistics import median

import numpy as np

from receipts import RES, table
from stage import ROOT


def events(path):
    rows = defaultdict(dict)
    scan, total = {}, 0
    for line in path.read_text().splitlines():
        kind, bit, key, value = line.split()
        if kind == "scan":
            scan[int(bit)] = int(key)
            total += int(value)
        else:
            assert kind == "event" and key not in rows[int(bit)]
            rows[int(bit)][key] = int(value)
    for bit, row in rows.items():
        row.update(block=scan[bit], bit=bit)
    assert set(r["block"] for r in rows.values()) == set(range(len(rows)))
    return sorted(rows.values(), key=lambda r: r["bit"]), total


def read_image(folder, row):
    raw = (folder / (str(row["bit"]) + ".bin")).read_bytes()
    m, codes, bands = row["m"], row["codes"], row["bands"]
    links = np.frombuffer(raw, "<u4", m)
    pos = 4 * m
    band = np.frombuffer(raw, "<u8", bands, pos)
    pos += 8 * bands
    lengths = np.frombuffer(raw, "u1", codes, pos).astype(np.int64)
    slots = np.frombuffer(raw, "<u4", 4 * codes, pos + codes).reshape(-1, 4)
    pos += 17 * codes
    long = lengths == 255
    assert np.all(lengths[~long] <= 16)
    lengths[long] = slots[long, 1] - slots[long, 0]
    assert np.all(lengths[long] > 16) and np.all(slots[long, 1] <= row["dict_long"])
    assert len(raw) == pos + row["dict_long"] + 12 * row.get("strips", 0)
    return links, band, lengths, slots


def image(folder, row, hist):
    links, bands, lens, _ = read_image(folder, row)
    m, b = row["m"], row["bits"]
    dests = links & ((1 << b) - 1)
    assert np.array_equal(np.bincount(dests), np.ones(m))
    keys = links >> b
    count = np.bincount(keys, minlength=len(lens))
    assert int(lens @ count) == row["n"]
    ends = (bands & 0xfffff).astype(np.int64)
    size = np.diff(ends, prepend=0)
    assert min(size) > 0 and ends[-1] == m
    assert np.array_equal(np.bincount((bands >> 40).astype(np.int64),
                                      weights=size, minlength=len(lens)), count)
    long = lens > 16
    row.update(literal=int(count[:256].sum()), long=int(count[long].sum()),
               long_bytes=int(lens[long] @ count[long]), small_bands=int((size <= 4).sum()),
               table=4*m, pages_bytes=512*row["pages"], codes_bytes=2*m,
               max_page_bytes=512*(m//256+98), short_store=16*int(count[~long].sum()),
               dict_bytes=17*len(lens)+row["dict_long"], raw_short=int(lens[~long] @ count[~long]))
    for j, weight in enumerate([count, count*lens, np.ones_like(lens)]):
        np.add.at(hist[j], lens, weight)
    if "queued" not in row:
        return
    # Replay actual (byte, width) writes. Count a straddling run twice only
    # when its first fragment is nonempty. The overstore is not all live.
    ops = (folder / (str(row["bit"]) + ".queue")).read_bytes()
    letter = np.frombuffer(ops, "u1")[::2]
    w = np.frombuffer(ops, "u1")[1::2].astype(np.int64)
    assert 1 <= w.min() and w.max() <= 16 and w.sum() == m
    totals = np.bincount(letter, weights=w, minlength=256).astype(np.int64)
    chunks = (totals + 1007)//1008
    assert 2048*chunks.sum() == row["queued_bytes"]
    assert (totals > 0).sum() == row["live_bytes"]
    idx = np.argsort(letter, kind="stable")
    end = w[idx].cumsum() - (totals.cumsum()-totals)[letter[idx]]
    before = (end-w[idx]) % 1008
    cross = before + w[idx] > 1008
    saves = w[idx] == 1
    # Last issued vector per chunk is enough to identify touched lines.
    # Assume line-aligned chunk bases and an otherwise untouched buffer.
    final_extent = np.zeros(int(chunks.sum()), dtype=np.int64)
    prev = (chunks.cumsum()-chunks)[letter[idx]]
    loc = prev + (end-w[idx])//1008
    np.maximum.at(final_extent, loc, 2*before + 32)
    np.maximum.at(final_extent, loc[cross]+1, 32)
    assert np.all((final_extent >= 32) & (final_extent <= 2048))
    row.update(single=int(saves.sum()), thin_runs=len(w), split=int(cross.sum()),
               issued=32*(len(w)+int(cross.sum())), queue_lines=int(((final_extent+63)//64).sum()),
               payload=2*m, queued_end=int(chunks.sum()*2048),
               slot_union=int((np.minimum((final_extent+63)//64, 32)*64).sum()))
    # Avoid conflating worker-specific Vec capacity or recycled length with demand.
    row["core_objects"] = (row["syms"] + row["bitmaps"] + 12*row["strips"] +
                           row["slot_union"] + row["tape"] +
                           max(4*m, 20*row["strips"]+row["node_bytes"]) +
                           8*row["bands"] + row["dict_bytes"] + row["n"] + 16)


def profiles(path):
    result = []
    for corpus in ["wikidata", "text"]:
        rounds = []
        for i in range(1, 9):
            rows, scan = events(path / f"{corpus}.{i}.log")
            s = Counter()
            s["scan_ns"] = scan
            for r in rows:
                s.update({k: v for k, v in r.items() if k.endswith("_ns")})
            rounds.append(s)
        for key in sorted(rounds[0]):
            v = [round(s[key]/1e6, 5) for s in rounds]
            result.append([corpus, key[:-3], round(median(v), 5), *v])
    table("diagnostics.tsv", "corpus event median_ms " + " ".join(f"r{i}" for i in range(1, 9)), result)


def census(path):
    hist = np.zeros((3, 900001), dtype=np.int64)
    with (ROOT / "docs/journal/2026-12-29-evacuation-census/blocks.tsv").open() as f:
        prior = {int(r["block"]): r for r in csv.DictReader(f, delimiter="\t")}
    all_rows = []
    for corpus in ["wikidata", "text"]:
        rows, _ = events(path / f"{corpus}.log")
        for r in rows:
            if "m" in r:
                image(path / corpus, r, hist)
                old = prior.pop(r["block"])
                assert int(old["settled"]) == r["evac"] and int(old["pages"]) == r["pages"]
            r["corpus"] = corpus
            r["route"] = ("rank" if "queued" in r else "open" if "m" in r else
                          "column" if "column" in r else "runs")
            all_rows.append(r)
    fields = ("corpus block bit route syms n result records table orig m runs strips steps "
              "mark bits codes dict_long literal long long_bytes raw_short short_store dict_bytes "
              "bands small_bands epochs thin_runs single split live_bytes queued_bytes payload "
              "issued queue_lines slot_union bitmaps tape node_bytes pages codes_bytes pages_bytes "
              "max_page_bytes evac core_objects").split()
    table("blocks.tsv", " ".join(fields), [[r.get(k, "") for k in fields] for r in all_rows])
    assert not prior and hist[0, 17:].sum() == 1708133
    table("widths.tsv", "wider_than visits raw_bytes slots", [[v, *hist[:, v+1:].sum(axis=1)]
          for v in [0, 1, 2, 4, 8, 15, 16, 24, 32, 48, 64, 96, 128, 192, 256, 512, 1024]])
    summaries = []
    for corpus, route in [("wikidata", "rank"), ("wikidata", "open"),
                          ("wikidata", "runs"), ("wikidata", "column"), ("text", "runs")]:
        part = [r for r in all_rows if r["corpus"] == corpus and r["route"] == route]
        for key in fields[4:]:
            seq = [r[key] for r in part if key in r]
            if seq:
                summaries.append([corpus, route, key, len(seq), sum(seq), min(seq),
                                  median(seq), sorted(seq)[(95*len(seq)-1)//100], max(seq)])
    table("objects.tsv", "corpus route field blocks total min median p95 max", summaries)


if __name__ == "__main__":
    census(Path(sys.argv[1]))
    profiles(Path(sys.argv[2]))
