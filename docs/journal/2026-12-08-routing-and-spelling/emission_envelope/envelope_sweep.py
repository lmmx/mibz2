import sys, glob, os

exec(
    open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "lz77_envelope.py"))
    .read()
    .split("src=bz2.decompress")[0]
)
R = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../../") + ""


def cat(paths, cap=900000):
    out = b""
    for p in paths:
        try:
            out += open(p, "rb").read()
        except Exception:
            pass
        if len(out) >= cap:
            break
    return out[:cap]


srcs = {
    "runs.jsonl (bench records)": [
        R + "docs/notebook/2026-12-02-segmented-scratch-decoupled-flush/runs.jsonl"
    ],
    "slot20-k64.jsonl": [
        R + "docs/journal/monodromy/2026-11-14-locality-bound/out/slot20-k64.jsonl"
    ],
    "stopwalk + width-orders jsonl": [
        R + "docs/journal/monodromy/2026-11-16-stop-and-walk/stopwalk_wikidata_k10.jsonl",
        R + "docs/journal/monodromy/2026-11-15-width-orders/wikidata.jsonl",
        R + "docs/journal/monodromy/2026-11-14-locality-bound/out/slot24-R.jsonl",
    ],
    "coop-decoder + binding json": [
        R + "docs/journal/2026-10-29-cooperative-decoder/coop-decoder-20261029T174657Z.jsonl",
        R + "docs/journal/2026-11-05-binding-census/results.json",
        R + "docs/notebook/2026-12-02-default-a5a6a-vm-gate/run1-guards.jsonl",
    ],
    "journal markdown": sorted(glob.glob(R + "docs/journal/**/*.md", recursive=True)),
    "tsv data": sorted(glob.glob(R + "research/**/*.tsv", recursive=True)),
}
print(
    f"{'source':32s} {'bzip2x':>7s} {'r/n':>7s} | bytes in LZ77 phrases >= L: 16, 32, 64, 128 | median distance (>=64)"
)
for name, paths in srcs.items():
    raw = cat(paths)
    if len(raw) < 200000:
        print(name, "too small", len(raw))
        continue
    enc = rle1(raw)
    n = len(enc)
    r = runs_of_bwt(enc)
    ratio = len(raw) / len(bz2.compress(raw, 9))
    ph = lz_envelope(raw)
    N = len(raw)
    cov = [sum(l for i, l, s in ph if l >= L and s >= 0) / N for L in (16, 32, 64, 128)]
    d = sorted(i - s for i, l, s in ph if l >= 64 and s >= 0)
    print(
        f"{name:32s} {ratio:7.1f} {r / n:7.4f} | {cov[0]:6.1%} {cov[1]:6.1%} {cov[2]:6.1%} {cov[3]:6.1%} | {d[len(d) // 2] if d else '-'}  (N={N})",
        flush=True,
    )
