"""Bounds on array writes only. These are not cache counters."""

from pathlib import Path

from prices import data

here = Path(__file__).resolve().parent / "results"
blocks = data(here / "oracle-blocks.tsv")
calls = data(here / "oracle.tsv")
print(
    "train decoded eligible groups_min saved_word_bytes_min extra_records_read saved_word_bytes_per_decoded_byte"
)
for name in ("text", "wiki", "pattern"):
    eligible = [r for r in blocks if r["input"] == name and r["arm"] == "base" and r["round"] == 0]
    (size,) = {r["bytes"] for r in calls if r["input"] == name}
    # Every complete record gets one or more eight-code stores. A record
    # of length w uses ceil(w/8) in both representations.
    groups = sum(max(r["records"], (r["rows"] + 7) // 8) for r in eligible)
    seams = sum((r["rows"] - 1) // 32768 for r in eligible)
    # Deduct the full possible u16 prefix overwrite at every seam.
    saved = 16 * groups - 252 * seams
    print(
        name,
        size,
        sum(r["rows"] for r in eligible),
        groups,
        saved,
        2 * sum(r["records"] for r in eligible),
        f"{saved / size:.3f}",
    )
