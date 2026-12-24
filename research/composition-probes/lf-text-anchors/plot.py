"""Optional static scientific figure. Uses observed pairs, no fitted estimates."""
from pathlib import Path
import statistics

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.ticker import FixedLocator, NullLocator

from verify import table


def points(arm):
    rows = list(table(f"direct-{arm}"))[2:]
    assert len(rows) == 20
    ratios = []
    for x, y in zip(rows[::2], rows[1::2]):
        c, t = sorted([x, y], key=lambda r: int(r["mode"]))
        ratios.append(int(t["wall_ns"]) / int(c["wall_ns"]))
    return ratios


def plot():
    ink = "#142c45"
    muted = "#4d6276"
    teal = "#00776b"
    orange = "#bd491c"
    blue = "#2c5795"
    plt.rcParams.update({"font.family": "DejaVu Sans", "font.size": 11, "text.color": ink})
    fig = plt.figure(figsize=(12.2, 7.15), dpi=145, facecolor="white")
    ax = fig.add_axes([.394, .142, .452, .705])
    ax.set_xscale("log")
    ax.set_xlim(.45, 18.5)
    ax.set_ylim(-.99, 9.55)
    ax.set_yticks([])
    ticks = [.5, 1, 2, 4, 8, 16]
    ax.xaxis.set_major_locator(FixedLocator(ticks))
    ax.xaxis.set_minor_locator(NullLocator())
    ax.set_xticklabels([f"{x:g}×" for x in ticks])
    ax.tick_params(axis="x", length=0, pad=6, colors=muted)
    ax.spines[:].set_visible(False)
    for x in ticks:
        ax.axvline(x, lw=1.4 if x == 1 else .65, color=ink if x == 1 else "#dae2e9", zorder=0)
    ax.axvspan(.45, 1, color="#f0f8f6", zorder=-2)
    trans = ax.get_yaxis_transform()
    fig.text(.033, .945, "Text-coordinate anchors in the whole-output call", fontsize=20, weight="bold")
    fig.text(.033, .897, "Fresh contiguous output on Wikidata ×4    /    Four workers on a shared VM    /    Ten pairs per row", color=muted)
    for y, title, color in [(9.19, "ALL WORK CHARGED", orange), (6.12, "SUPPLIED  ·  PRE-RLE WORDS OR OPEN", blue),
                            (2.11, "SUPPLIED  ·  DIRECT FINAL PAGES", teal)]:
        ax.text(-.80, y, title, fontsize=10, weight="bold", color=color, transform=trans, va="center")
    for x, label in [(1.15, "MEDIAN"), (1.28, "WINS")]:
        ax.text(x, 9.19, label, color=muted, fontsize=9, weight="bold", ha="right", transform=trans, va="center")
    for y, arm, label, color in [
        (8.26, 1, "8-step table and samples", orange),
        (7.26, 2, "32-step table and samples", orange),
        (5.19, 3, "32-step table supplied", blue),
        (4.19, 4, "Table and sampled IDs supplied", blue),
        (3.19, 5, "Open segment starts supplied", blue),
        (1.31, 13, "32-step table supplied", teal),
        (.40, 10, "Table and sampled IDs supplied", teal),
        (-.48, 11, "Table, IDs and edit plan supplied", teal),
    ]:
        v = points(arm)
        ax.text(-.80, y, f"{arm:02d}", color=muted, family="monospace", fontsize=9, transform=trans, va="center")
        ax.text(-.72, y, label, transform=trans, va="center")
        ax.hlines(y, min(v), max(v), color=color, lw=.8, alpha=.65)
        for order in (0, 1):
            ax.scatter(v[order::2], [y + .115 * (1 - 2*order)] * 5, s=19, marker="o",
                       edgecolors=color, linewidths=.95, facecolors="none" if order else color)
        median = statistics.median(v)
        ax.scatter([median], [y], s=68, color=ink, marker="D", edgecolors="white", linewidths=.7, zorder=3)
        ax.text(1.15, y, f"{median:.3f}×", ha="right", weight="bold", transform=trans, va="center")
        ax.text(1.28, y, f"{sum(x < 1 for x in v)}/10", ha="right", transform=trans, va="center", color=muted)
    fig.text(.033, .064, "●  Control first      ○  Trial first      ◆  Median", fontsize=10)
    fig.text(.395, .064, "Trial / control wall time   ·   Lower is faster   ·   Log scale", fontsize=10)
    fig.text(.033, .016, "Supplied data are prepared before timing. The fully paid final-page run was a single validation and is excluded.", color=muted, fontsize=9.3)
    fig.savefig(Path("data") / "pairs.png", metadata={"Software": "Matplotlib"})


if __name__ == "__main__":
    plot()
