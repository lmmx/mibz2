import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as p
from pathlib import Path
from matplotlib.patches import FancyArrowPatch, Patch
from matplotlib.lines import Line2D

bg = "#faf9f6"
ink = "#172438"
muted = "#526477"
grid = "#e4e7eb"
colors = {"A": "#2458be", "B": "#951f68", "C": "#087f73"}
p.rcParams.update({"font.family": "DejaVu Sans", "font.size": 13, "hatch.linewidth": 1.4})
fig, axs = p.subplots(
    4, 1, figsize=(11.4, 12.4), facecolor=bg, gridspec_kw={"height_ratios": [1, 1, 1.26, 1.26]}
)
fig.subplots_adjust(left=0.105, right=0.96, top=0.865, bottom=0.108, hspace=0.67)
fig.text(0.064, 0.963, "When can the next turn start?", fontsize=29, fontweight="bold", color=ink)
fig.text(
    0.065,
    0.925,
    "Same incoming work within each pair of panels. Time flows left to right.",
    fontsize=14,
    color=muted,
)


def panel(ax, n, mode):
    ax.set_facecolor(bg)
    ax.set_xlim(0, 16.35)
    ax.set_ylim(-0.63, n - 0.43)
    ax.set_xticks([0, 2, 4, 6, 8, 10, 12, 14, 16])
    ax.tick_params(axis="x", colors=muted, length=0, labelsize=10)
    rows = {k: n - 1 - j for j, k in enumerate("ABC"[:n])}
    ax.set_yticks(list(rows.values()), list(rows.keys()), fontweight="bold", color=ink)
    ax.tick_params(axis="y", length=0, pad=11)
    for side in ax.spines.values():
        side.set_visible(False)
    ax.grid(axis="x", color=grid, lw=0.8)
    ax.set_axisbelow(True)
    ax.set_title(
        f"{n} seats  /  {mode}", loc="left", fontsize=18, fontweight="bold", color=ink, pad=11
    )

    def block(k, a, b, response=False):
        c = colors[k]
        ax.barh(
            rows[k],
            b - a,
            left=a,
            height=0.34,
            facecolor="#fffdf9" if response else c,
            edgecolor=c,
            linewidth=1.35,
            hatch="////" if response else None,
            zorder=3,
        )

    def pub(k, t):
        ax.scatter([t], [rows[k]], s=122, color=colors[k], edgecolor=bg, linewidth=1.9, zorder=6)

    def idle(k, a, b):
        ax.hlines(rows[k], a, b, colors="#8b96a3", lw=2, linestyle=(0, (2, 3)), zorder=2)

    def dep(k, t, j, u, rad=0):
        arrow = FancyArrowPatch(
            (t, rows[k]),
            (u, rows[j]),
            connectionstyle=f"arc3,rad={rad}",
            arrowstyle="-|>",
            shrinkA=8,
            shrinkB=8,
            mutation_scale=13,
            color="#35455c",
            alpha=0.8,
            lw=1.3,
            zorder=4,
        )
        ax.add_patch(arrow)

    def note(x, y, s, ha="left"):
        ax.text(
            x,
            y,
            s,
            ha=ha,
            va="center",
            color=muted,
            fontsize=10.5,
            zorder=8,
            bbox=dict(facecolor=bg, edgecolor="none", pad=1.6, alpha=0.98),
        )

    def barrier(t):
        ax.axvline(t, color=ink, lw=1.35, ls=(0, (5, 4)), zorder=2)
        note(t + 0.13, n - 0.53, "Round opens")

    isbar = mode == "Sync barrier"
    if n == 2:
        block("A", 0, 10)
        block("A", 10, 12, True)
        pub("A", 12)
        block("B", 0, 4)
        pub("B", 4)
        idle("B", 4, 12)
        dep("B", 4, "A", 10, -0.15)
        note(6.0, 0.24, "No new work for B")
        if isbar:
            barrier(12)
        note(11.7, -0.41, "A publishes; B can respond", ha="right")
        block("B", 12.16, 16, True)
        dep("A", 12, "B", 12.16, -0.10)
    else:
        block("A", 0, 3)
        block("A", 3, 4, True)
        block("A", 4, 11)
        block("A", 11, 14, True)
        pub("A", 14)
        block("B", 0, 4)
        block("B", 4, 6, True)
        pub("B", 6)
        block("C", 0, 2)
        pub("C", 2)
        dep("C", 2, "B", 4, 0.10)
        dep("C", 2, "A", 3, -0.07)
        dep("B", 6, "A", 11, -0.15)
        if isbar:
            idle("B", 6, 14)
            idle("C", 2, 14)
            barrier(14)
            note(7.2, 0.23, "C has read B; waits for A")
            block("C", 14.16, 16, True)
        else:
            idle("C", 2, 6)
            note(2.4, -0.36, "No new work until B publishes")
            block("C", 6.18, 16, True)
            dep("B", 6, "C", 6.18, -0.1)
            note(7.2, 0.25, "C starts responding to B while A is still working")
    ax.text(
        1.0,
        -0.21,
        "Illustrative minutes",
        ha="right",
        va="top",
        transform=ax.transAxes,
        fontsize=9.6,
        color=muted,
    )


for ax, n, m in zip(axs, [2, 2, 3, 3], ["Sync barrier", "Continuous exchange"] * 2):
    panel(ax, n, m)
fig.legend(
    handles=[
        Patch(facecolor="#406997", label="Initial work"),
        Patch(facecolor=bg, edgecolor="#406997", hatch="////", label="Response work"),
        Line2D([], [], color=ink, marker="o", linestyle="none", label="Publishes"),
        Line2D([], [], color="#8b96a3", linestyle=":", label="Idle / waiting"),
    ],
    ncol=4,
    loc="lower left",
    bbox_to_anchor=(0.061, 0.027),
    frameon=False,
    fontsize=12,
)
fig.text(
    0.067,
    0.019,
    "Arrows connect a published result to work that uses it. Bars at the right edge may still be in progress.",
    fontsize=10.5,
    color=muted,
)
fig.savefig(Path(__file__).with_name("relay-timing-two-and-three-seats.png"), dpi=160, facecolor=bg)
