"""Rebuild the earlier rolling-count chart from the shared data snapshot."""

import argparse
from datetime import datetime
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
from matplotlib import pyplot as plt
import numpy as np

base = Path(__file__).resolve().parents[1]
p = argparse.ArgumentParser()
p.add_argument("--data", type=Path, default=base / "data" / "observations.json")
p.add_argument("--out", type=Path, default=base / "figures" / "01-turn-frequency-rebuilt.png")
args = p.parse_args()
d = json.loads(args.data.read_text())
parse = lambda x: datetime.fromisoformat(x.replace("Z", "+00:00"))
starts = [parse(g["start_utc"]) for g in d["groups"]]
ends = [parse(g["end_utc"]) for g in d["groups"]]
duration = (ends[0] - starts[0]).total_seconds() / 60
if any((end - start).total_seconds() / 60 != duration for start, end in zip(starts, ends)):
    raise ValueError("Use equal-length windows")
bg = "#FAF8F5"
ink = "#142037"
muted = "#455875"
fig, axes = plt.subplots(2, 1, figsize=(9.2, 7.3), dpi=200)
fig.patch.set_facecolor(bg)
fig.subplots_adjust(left=0.11, right=0.96, top=0.80, bottom=0.15, hspace=0.69)
fig.text(
    0.11,
    0.94,
    "Two hours with chatbots. Two with agents."
    if duration == 120
    else "Comparing two research windows",
    fontsize=22,
    fontweight="bold",
    color=ink,
)
fig.text(
    0.11,
    0.887,
    "Research turns published in the preceding 15 minutes · " + d["date_label"],
    fontsize=11.5,
    color=muted,
)
for i, (ax, color) in enumerate(zip(axes, ["#AC5227", "#234BD4"])):
    ax.set_facecolor(bg)
    a = np.array(d["times"][i])
    x = np.unique(np.r_[0, a, a + 15, duration])
    x = x[x <= duration]
    y = np.searchsorted(a, x + 1e-8, side="right") - np.searchsorted(a, x - 15 + 1e-8, side="right")
    ax.fill_between(x, y, step="post", color=color, alpha=0.15)
    ax.step(x, y, where="post", color=color, lw=2.4)
    ax.vlines(a, 0.03, 0.36, color=color, linewidth=0.8, alpha=0.7)
    ax.set_title(
        f"{d['groups'][i]['label']} · {len(a)} turns",
        loc="left",
        fontsize=14,
        weight="bold",
        color=color,
        pad=14 if i == 0 else 30,
    )
    ax.set(xlim=(0, duration), ylim=(0, 8))
    ax.set_yticks(range(0, 9, 2))
    ticks = np.linspace(0, duration, 7)
    ax.set_xticks(
        ticks,
        [
            datetime.fromtimestamp(starts[i].timestamp() + z * 60, starts[i].tzinfo).strftime(
                "%H:%M"
            )
            for z in ticks
        ],
    )
    ax.grid(axis="y", color="#DCE1E7", lw=0.8)
    ax.set_axisbelow(True)
    ax.tick_params(length=0, pad=8, labelcolor=muted)
    for k in ["top", "right", "left"]:
        ax.spines[k].set_visible(False)
    ax.spines["bottom"].set_color("#C8CFDA")
    for j, m in enumerate(d.get("markers", [])):
        xx = (parse(m["published_at"]) - starts[i]).total_seconds() / 60
        if not 0 <= xx <= duration:
            continue
        c = "#386F64" if j in (0, 3) else "#836D56"
        ax.axvline(xx, color=c, linestyle="--", lw=1.1, alpha=0.8)
        ax.text(
            xx,
            1.09 if j % 2 == 0 else 1.02,
            parse(m["published_at"]).strftime("%H:%M") + "  " + m["label"],
            transform=ax.get_xaxis_transform(),
            ha="right" if j % 2 else "center",
            va="bottom",
            fontsize=8.8,
            color=c,
            clip_on=False,
        )
fig.text(
    0.036,
    0.5,
    "Turns in preceding 15 min",
    rotation=90,
    ha="center",
    va="center",
    fontsize=10.5,
    color=muted,
)
fig.text(
    0.11,
    0.078,
    "Equal windows and identical axes. Each small tick is a published turn.",
    fontsize=9,
    color=muted,
)
fig.text(
    0.11,
    0.044,
    "GitHub publication times; first rolling window clipped. Dashed lines mark instruction commits, not when read.",
    fontsize=8.7,
    color=muted,
)
fig.savefig(args.out, facecolor=bg)
