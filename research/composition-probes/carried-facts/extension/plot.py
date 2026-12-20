"""Render the free ceiling and paid change in the same wall-time units."""

import argparse
import csv
from html import escape
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent / "results"


def picture():
    """Ranked figure from the unrounded default ledger. No graphics dependencies."""
    model = json.loads((HERE / "ledger.json").read_bytes())["default"]
    with (HERE / "ranking.tsv").open() as src:
        rows = list(csv.DictReader(src, delimiter="\t"))
    assert len(rows) == len(model["rows"]) == 29
    anchor = model["split_ms"]
    assert model["mode"] == "10t_par_fused"
    ink, muted = "#162d43", "#475e72"
    teal, rust = "#006c66", "#ad412a"
    top, gap = 164, 30
    last = top + gap * (len(rows) - 1)
    out = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="1080" height="1096" viewBox="0 0 1080 1096" role="img" aria-labelledby="title desc">',
        '<title id="title">Modeled full-decode savings for 29 producer and consumer pairs</title>',
        '<desc id="desc">Each row joins free replacement savings to the paid estimate. Width queues lead at 0.771 ms. No paid default estimate reaches one percent. Full data and reasons follow in the journal.</desc>',
        '<rect width="1080" height="1096" fill="#ffffff"/>',
        f'<g font-family="DejaVu Sans, Arial, sans-serif" fill="{ink}">',
    ]

    def text(x, y, s, size=15, color=ink, align="start", bold=False):
        w = 700 if bold else 400
        out.append(
            f'<text x="{x}" y="{y}" font-size="{size}" fill="{color}" text-anchor="{align}" font-weight="{w}">{escape(s)}</text>'
        )

    def line(x1, y1, x2, y2, color, width=1, dash=False):
        stroke = ' stroke-dasharray="5 4"' if dash else ""
        out.append(
            f'<line x1="{x1:.2f}" x2="{x2:.2f}" y1="{y1}" y2="{y2}" stroke="{color}" stroke-width="{width}"{stroke}/>'
        )

    def point(x, y, free, color):
        fill = "#ffffff" if free else color
        r = 6 if free else 4
        out.append(
            f'<circle cx="{x:.2f}" cy="{y}" r="{r}" fill="{fill}" stroke="{color}" stroke-width="1.5"/>'
        )

    def pos(ms):
        assert -6.01 < ms < 9.01
        return 540 + ms * 38

    def value(v):
        if 0 < abs(v) < 0.0005:
            return f"−{abs(v):.4f}" if v < 0 else "<0.001"
        return f"{v:.3f}".replace("-", "−")

    text(22, 38, "Full-decode savings before and after costs", 27, bold=True)
    text(
        22,
        66,
        f"Wikidata ×4   /   10 threads   /   default build   /   split worker control {anchor:.3f} ms   /   estimates in ms",
        16,
        muted,
    )
    point(30, 99, True, muted)
    text(45, 104, "Free replacement")
    point(227, 99, False, teal)
    text(241, 104, "Paid gain", 15, teal)
    point(354, 99, False, rust)
    text(368, 104, "Paid loss", 15, rust)
    line(481, 89, 481, 108, "#5c549e", 2, True)
    text(494, 104, f"1% threshold  {anchor * 0.01:.3f} ms", 15, "#5c549e")
    text(1056, 104, "More saved →", 15, muted, "end", True)
    for i in range(len(rows)):
        if i % 2 == 0:
            out.append(
                f'<rect x="15" y="{top + gap * i - 15}" width="1050" height="30" fill="#f2f6f8"/>'
            )
    text(22, 138, "ID", 13, muted, bold=True)
    text(65, 138, "Pairing", 13, muted, bold=True)
    text(975, 138, "Free", 13, muted, "end", True)
    text(1056, 138, "Paid", 13, muted, "end", True)
    for v in range(-6, 10, 3):
        line(
            pos(v), 146, pos(v), last + 14, "#8297a8" if v == 0 else "#dbe4ea", 1.5 if v == 0 else 1
        )
        text(pos(v), 138, str(v).replace("-", "−"), 13, muted, "middle", True)
    line(pos(anchor * 0.01), 146, pos(anchor * 0.01), last + 14, "#5c549e", 1.75, True)
    prev = 10.0
    for i, r in enumerate(rows):
        offer = model["rows"][r["id"]]
        ceiling, net = offer["ceiling_ms"], offer["saving_ms"]
        assert int(r["rank"]) == i + 1 and net <= prev and net <= ceiling
        assert abs(ceiling - float(r["ceiling_ms"])) < 1e-8
        assert abs(anchor - net - float(r["wall_ms"])) < 1e-8
        prev = net
        y = top + i * gap
        tone = teal if net > 0 else rust
        text(22, y + 5, r["id"], 15, ink, bold=True)
        text(65, y + 5, r["mechanism"], 15)
        line(pos(net), y, pos(ceiling), y, "#859aab", 2.5)
        point(pos(ceiling), y, True, muted)
        point(pos(net), y, False, tone)
        text(975, y + 5, value(ceiling), 15, muted, "end")
        text(1056, y + 5, value(net), 15, tone, "end", True)
    line(22, 1026, 1056, 1026, "#b7c6d0")
    text(
        22,
        1053,
        "Each line includes eligibility adjustments and the cost of the replacement at both ends.",
        15,
        muted,
    )
    text(
        22,
        1077,
        "The screen used paper estimates. Only W1 and R1 reached decoder tests. Their observed verdicts are separate.",
        15,
        muted,
    )
    out.append("</g></svg>")
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--check", action="store_true")
    args = ap.parse_args()
    svg = picture()
    path = HERE / "savings.svg"
    if args.check:
        assert svg == path.read_text()
    else:
        path.write_text(svg)
