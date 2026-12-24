from pathlib import Path
import argparse
import matplotlib.pyplot as plt
from matplotlib.lines import Line2D
from matplotlib.patches import Patch, FancyArrowPatch

p = argparse.ArgumentParser()
p.add_argument("--out", type=Path, default=Path(__file__).with_name("sync-barrier-with-glider.png"))
args = p.parse_args()
bg, ink, muted = "#f8f7f4", "#162337", "#50647a"
colors = ["#2456b7", "#951c62", "#0b8075"]
plt.rcParams.update(
    {
        "font.family": "DejaVu Sans",
        "text.color": ink,
        "axes.labelcolor": muted,
        "xtick.color": muted,
        "axes.facecolor": bg,
        "figure.facecolor": bg,
    }
)
fig, axes = plt.subplots(2, 1, figsize=(10.5, 7.5))
fig.subplots_adjust(left=0.12, right=0.93, top=0.75, bottom=0.19, hspace=0.58)
fig.text(0.075, 0.935, "Let two sync. Let one glide.", fontsize=30, weight="bold")
fig.text(0.075, 0.879, "B is fastest, C is in the middle, A is slowest.", fontsize=14, color=muted)


def block(a, y, start, end, c, response=False):
    a.barh(
        y,
        end - start,
        left=start,
        height=0.30,
        color=bg if response else c,
        edgecolor=c,
        hatch="////" if response else "",
        linewidth=1.35,
        zorder=3,
    )


def dot(a, x, y, c):
    a.scatter([x], [y], c=c, s=104, edgecolor=bg, linewidth=1.6, zorder=7)


def wait(a, y, start, end):
    a.plot([start, end], [y, y], color="#8795a5", ls=(0, (2, 3)), lw=2, zorder=2)


def arrow(a, x, y, x2, y2, rad):
    a.add_patch(
        FancyArrowPatch(
            (x, y),
            (x2, y2),
            arrowstyle="-|>",
            mutation_scale=13,
            connectionstyle=f"arc3,rad={rad}",
            color="#546780",
            lw=1.4,
            zorder=6,
        )
    )


for a, hybrid in zip(axes, [False, True]):
    a.set(
        xlim=(0, 16),
        ylim=(-0.52, 2.62),
        xticks=list(range(0, 17, 2)),
        yticks=[2, 1, 0],
        yticklabels=["A", "B", "C  ·  glider" if hybrid else "C"],
    )
    a.spines[:].set_visible(False)
    a.tick_params(length=0, pad=7, labelsize=10)
    for label in a.get_yticklabels():
        label.set_fontweight("bold")
        label.set_color(ink)
    a.grid(axis="x", color="#dfe3e8")
    a.set_axisbelow(True)
    a.set_title(
        "A + B sync  /  C glides" if hybrid else "A + B + C  /  one sync barrier",
        loc="left",
        fontsize=18,
        weight="bold",
        pad=11,
    )
    block(a, 2, 0, 10, colors[0])
    block(a, 1, 0, 4, colors[1])
    block(a, 0, 0, 4, colors[2])
    block(a, 0, 4, 6, colors[2], True)
    arrow(a, 4.05, 0.90, 4.65, 0.16, 0.10)
    wait(a, 1, 4, 10)
    # A is last in either mode. C's second task does not belong to the A/B gate.
    a.axvline(10, color=ink, ls=(0, (5, 3)), lw=1.35, zorder=2)
    a.text(
        10.14,
        2.43,
        "Next A/B round" if hybrid else "Next round for all",
        fontsize=10.5,
        color=muted,
    )
    block(a, 2, 10, 16, colors[0])
    block(a, 1, 10, 14, colors[1])
    if hybrid:
        block(a, 0, 6, 9, colors[2], True)
        wait(a, 0, 9, 16)
        a.text(7.56, -0.36, "C follows up immediately", ha="center", fontsize=10, color=muted)
        dot(a, 9, 0, colors[2])
    else:
        wait(a, 0, 6, 10)
        block(a, 0, 10, 13, colors[2], True)
        a.text(8, -0.36, "C waits for A", ha="center", fontsize=10, color=muted)
        dot(a, 13, 0, colors[2])
    for x, y, c in [(10, 2, colors[0]), (4, 1, colors[1]), (6, 0, colors[2])]:
        dot(a, x, y, c)
fig.text(0.93, 0.135, "Illustrative minutes", ha="right", fontsize=10, color=muted)
handles = [
    Patch(facecolor=colors[0], label="Initial work"),
    Patch(facecolor=bg, edgecolor=colors[1], hatch="////", label="Response work"),
    Line2D([], [], marker="o", color=ink, linestyle="", label="Publishes"),
    Line2D([], [], color="#8795a5", ls=":", lw=2, label="Idle / waiting"),
]
fig.legend(handles=handles, loc="lower left", bbox_to_anchor=(0.072, 0.074), ncol=4, frameon=False)
fig.text(
    0.075,
    0.044,
    "C answers B at minute 6 in both cases. Its follow-up lands at minute 9 instead of 13.",
    fontsize=10,
    color=muted,
)
args.out.parent.mkdir(parents=True, exist_ok=True)
fig.savefig(args.out, dpi=165)
