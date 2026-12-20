"""Render the price table and check the frozen notebook against it."""

from pathlib import Path
import csv
import sys

HERE = Path(__file__).resolve().parent
NOTE = HERE.parents[2] / "docs/journal/2026-12-20-astra-codesign.md"


def read(path):
    """Read the fixed-width schema as tab-delimited records."""
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def table():
    """Render the exact ordering and decision reasons as Markdown."""
    rows = read(HERE / "results/ranking.tsv")
    desc = {r["id"]: r for r in read(HERE / "decisions.tsv")}
    assert {r["id"] for r in rows} == set(desc)
    assert len(rows) == len(desc) == 24
    assert all(float(a["wall_ms"]) <= float(b["wall_ms"]) for a, b in zip(rows, rows[1:]))
    assert all(r["verdict"] == "STOP" for r in rows)
    assert [r["id"] for r in rows[:2]] == ["W1", "R1"]
    yield "| Rank | Design | Events, x1 | Free Δ ms | Removed / added, x1 core-ms | Default ms | jcc32 ms | Screen and binding cost |"
    yield "|---:|---|---:|---:|---:|---:|---:|---|"
    for r in rows:
        key = r["id"]
        d = desc[key]
        price = f"{float(r['removed_core_ms']):.3f} / {float(r['added_core_ms']):.3f}"
        ceiling = float(r["ceiling_ms"])
        bound = f"{ceiling:.3f}" if ceiling >= 0.001 or not ceiling else "<0.001"
        yield (
            f"| {r['rank']} | **{key}** {d['mechanism']} | {int(r['opportunities']):,} {d['unit']} | "
            f"{bound} | {price} | {float(r['wall_ms']):.3f} | {float(r['jcc32_ms']):.3f} | "
            f"{r['verdict']} · {d['reason']} |"
        )


if __name__ == "__main__":
    text = "\n".join(table())
    if "--check" in sys.argv:
        assert NOTE.read_text().count(text) == 1
    else:
        print(text)
