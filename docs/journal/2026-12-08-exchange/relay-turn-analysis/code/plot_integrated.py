import matplotlib

matplotlib.use("Agg")
from matplotlib import pyplot as plt
import matplotlib.patheffects as pe
from matplotlib.lines import Line2D
from matplotlib.patches import (
    FancyArrowPatch,
    Patch,
    Rectangle,
    PathPatch,
    Polygon,
    ConnectionStyle,
)
from matplotlib.path import Path
from matplotlib.transforms import IdentityTransform
from matplotlib.ticker import StrMethodFormatter
import numpy as np
import argparse, json, math
from datetime import datetime
from pathlib import Path as FilePath

base = FilePath(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("--data", type=FilePath, default=base / "data" / "observations.json")
parser.add_argument("--out", type=FilePath, default=base / "figures" / "02-integrated-rebuilt.png")
args = parser.parse_args()
data = json.loads(args.data.read_text())
parse = lambda x: datetime.fromisoformat(x.replace("Z", "+00:00"))
starts = [parse(g["start_utc"]) for g in data["groups"]]
ends = [parse(g["end_utc"]) for g in data["groups"]]
minutes = (ends[0] - starts[0]).total_seconds() / 60
if len(starts) != 2 or any((b - a).total_seconds() / 60 != minutes for a, b in zip(starts, ends)):
    raise ValueError("Use exactly two equal-length comparison windows")
T, P, K = data["times"], data["P"], data["K"]
bg = "#FDFAF6"
ink = "#17283F"
note = "#53627A"
freq = ["#985A42", "#3B5DB8"]
sp = ["#E5780A", "#E8233C"]
edge = ["#00B879", "#0088FA", "#E325AD"]
edged = ["#08765B", "#1265B6", "#A92079"]
mt = ["#6545A0", "#AD561C", "#156B95", "#A53B49"]
gold = "#B68100"
fig = plt.figure(figsize=(12.4, 9.6), dpi=200, facecolor=bg)
L = 0.252
W = 0.636
fig.text(
    L, 0.952, "When turns landed, and what they built on", fontsize=22, weight="bold", color=ink
)
fig.text(L, 0.918, "Equal-length windows · " + data["date_label"] + "", fontsize=11, color=note)
handles = [
    Line2D([0], [0], color=freq[1], lw=2, label="Turn frequency"),
    Line2D([0], [0], ls="--", color=gold, label="Mean words per reply"),
    Patch(facecolor="#FFD42A", alpha=0.30, label="±1 SD of words per reply"),
    Line2D([0], [0], marker="o", ls="", color=sp[0], label="Claude words"),
    Line2D([0], [0], marker="o", ls="", color=sp[1], label="ChatGPT / Codex words"),
]
fig.legend(
    handles=handles,
    loc="upper left",
    bbox_to_anchor=(L - 0.012, 0.899),
    frameon=False,
    ncol=5,
    columnspacing=0.78,
    handlelength=1.45,
    fontsize=8.4,
    labelcolor=note,
)
fig.text(L, 0.850, "Continuation arrows:", fontsize=9, color=note)
for x, lab, c in zip([0.407, 0.503, 0.601], ["checked", "extended", "changed the verdict"], edged):
    fig.text(x, 0.850, lab, fontsize=9, color=c, weight="semibold")
phases = data["phases"]
word_max = max([2100] + [100 * math.ceil(row[2] / 100) for row in P])


def rate_bound(xs):
    a = np.array(xs)
    z = np.linspace(0, minutes, 1201)
    return float(
        (
            np.exp(-0.5 * ((z[:, None] - a) / 5) ** 2).sum(axis=-1) * 15 / (5 * np.sqrt(2 * np.pi))
        ).max()
    )


rate_max = max(8.4, math.ceil(max(map(rate_bound, T))) + 0.4)
for g, y in enumerate([0.603, 0.231]):
    fig.text(
        L,
        y + 0.205,
        f"{data['groups'][g]['label']} · {len(T[g])} turns",
        fontsize=14,
        weight="bold",
        color=ink,
    )
    fig.text(
        L + W,
        y + 0.205,
        starts[g].strftime("%H:%M") + "–" + ends[g].strftime("%H:%M") + " UTC",
        fontsize=9.5,
        ha="right",
        color=note,
    )
    phase = fig.add_axes([L, y + 0.164, W, 0.031], frameon=False)
    phase.set(xlim=(0, minutes), ylim=(0, 1))
    phase.set_axis_off()
    for j, (l, h, label) in enumerate(phases[g]):
        phase.add_patch(
            Rectangle((l + 0.1, 0), h - l - 0.2, 1, color=["#E4EFEA", "#D6EAE3"][j % 2], lw=0)
        )
        phase.text((l + h) / 2, 0.5, label, ha="center", va="center", fontsize=8.5, color="#196A5E")
    ax = fig.add_axes([L, y, W, 0.149], facecolor=bg)
    a = np.array(T[g])
    z = np.linspace(0, minutes, 1201)

    def rate(q):
        return (
            np.exp(-0.5 * ((np.asarray(q)[..., None] - a) / 5) ** 2).sum(axis=-1)
            * 15
            / (5 * np.sqrt(2 * np.pi))
        )

    ax.fill_between(z, rate(z), color=freq[g], alpha=0.095, linewidth=0, zorder=1)
    ax.set(xlim=(0, minutes), ylim=(0, rate_max))
    ax.set_yticks([0, 4, 8] if rate_max == 8.4 else np.linspace(0, rate_max, 3))
    ax.set_xticks(np.linspace(0, minutes, 7), [])
    ax.tick_params(length=0, pad=5, labelsize=9, labelcolor=freq[g])
    ax.grid(axis="y", color="#E0E4E9", lw=0.7)
    ax.set_axisbelow(True)
    ax.set_ylabel("Turns / 15 min", fontsize=9, color=freq[g], labelpad=6)
    for s in ax.spines.values():
        s.set_visible(False)
    wr = ax.twinx()
    wr.set_ylim(0, word_max)
    wr.set_yticks([0, 1000, 2000] if word_max == 2100 else np.linspace(0, word_max, 3))
    wr.yaxis.set_major_formatter(StrMethodFormatter("{x:,.0f}"))
    wr.tick_params(length=0, pad=5, labelsize=8.5, labelcolor=note)
    wr.set_ylabel("Words per turn", fontsize=9, color=note, labelpad=7)
    for s in wr.spines.values():
        s.set_visible(False)
    pts = np.array([r[1:4] for r in P if r[0] == g], dtype=float).reshape(-1, 3)
    tm = pts[:, 0]
    words = pts[:, 1]
    zm = np.linspace(0, minutes, 601)
    mean = []
    sd = []
    for v in zm:
        near = np.abs(tm - v) <= 22.5
        if near.sum() < 3:
            mean.append(np.nan)
            sd.append(np.nan)
            continue
        w = np.exp(-0.5 * ((tm[near] - v) / 14) ** 2)
        m = np.average(words[near], weights=w)
        mean.append(m)
        sd.append(np.sqrt(np.average((words[near] - m) ** 2, weights=w)))
    mean, sd = np.asarray(mean), np.asarray(sd)
    wr.fill_between(
        zm, np.maximum(0, mean - sd), mean + sd, color="#FFD42A", alpha=0.24, lw=0, zorder=1
    )
    wr.plot(zm, mean, ls=(0, (4, 3)), color=gold, lw=1.65, zorder=3)
    for j, (s, e, k) in enumerate(K[g]):
        rad = (
            (-0.25 if j % 2 == 0 else 0.22)
            if g == 1
            else [-0.26, 0.19, -0.23, 0.105, 0.20, -0.16, 0.21, -0.24][j % 8]
        )
        start, end = ax.transData.transform([(s, float(rate(s))), (e, float(rate(e)))])
        arc = ConnectionStyle.Arc3(rad=rad).connect(start, end)
        a0, c0, b0 = arc.vertices
        tangent = b0 - c0
        size = np.linalg.norm(tangent)
        if size < 1e-5:
            continue
        direction = tangent / size
        normal = np.array([-direction[1], direction[0]])
        length = min(5.3 * fig.dpi / 72, 0.39 * np.linalg.norm(b0 - a0))
        half = min(2.05 * fig.dpi / 72, 0.37 * length)
        tip = b0
        base = b0 - length * direction
        # One curved shaft and one head, sharing the same tangent.
        u = max(0.05, 1 - length / (2 * size))
        q0 = (1 - u) * a0 + u * c0
        cut = (1 - u) ** 2 * a0 + 2 * u * (1 - u) * c0 + u * u * b0
        stem = Path([a0, q0, cut], [Path.MOVETO, Path.CURVE3, Path.CURVE3])
        wr.add_patch(
            PathPatch(
                stem,
                transform=IdentityTransform(),
                facecolor="none",
                edgecolor=edge[k],
                lw=1.75,
                alpha=0.70,
                zorder=4.6,
                capstyle="round",
            )
        )
        wr.add_patch(
            Polygon(
                [tip, base + half * normal, base - half * normal],
                closed=True,
                transform=IdentityTransform(),
                color=edge[k],
                linewidth=0,
                alpha=0.79,
                zorder=16,
            )
        )
    curve = Line2D(z, rate(z), color=freq[g], lw=1.9, zorder=14, transform=ax.transData)
    curve.set_path_effects([pe.Stroke(linewidth=4.0, foreground=bg, alpha=0.92), pe.Normal()])
    wr.add_line(curve)
    for k in (0, 1):
        mask = pts[:, 2] == k
        wr.scatter(tm[mask], words[mask], s=30, color=sp[k], edgecolor=bg, lw=0.65, zorder=18)
    mini = fig.add_axes([0.026, y + 0.003, 0.163, 0.145], facecolor=bg)
    mini.set(xlim=(0, 1), ylim=(0, word_max))
    mini.set_axis_off()
    fig.text(0.027, y + 0.185, "Word-count range", fontsize=10, weight="semibold", color=ink)
    spans = []
    if len(words):
        spans.append((0.300, words.min(), words.max(), "#40546D", "Replies", "right"))
    if np.any(np.isfinite(mean)):
        spans.append((0.728, np.nanmin(mean), np.nanmax(mean), gold, "Local mean", "left"))
    if not spans:
        mini.text(
            0.5,
            0.5,
            "No matched text",
            transform=mini.transAxes,
            ha="center",
            color=note,
            fontsize=8,
        )
    for xx, lo, hi, c, name, align in spans:
        mini.plot([xx, xx], [lo, hi], color=c, lw=1.65)
        mini.hlines([lo, hi], xx - 0.042, xx + 0.042, color=c, lw=1.65)
        tx = xx - 0.060 if align == "right" else xx + 0.060
        mini.text(
            tx, hi, f"{hi:,.0f}", va="center", ha=align, fontsize=9.7, weight="semibold", color=c
        )
        mini.text(
            tx, lo, f"{lo:,.0f}", va="center", ha=align, fontsize=9.7, weight="semibold", color=c
        )
        mini.text(
            xx,
            1.06,
            name,
            transform=mini.get_xaxis_transform(),
            ha="center",
            va="bottom",
            fontsize=8.8,
            color=c,
            clip_on=False,
        )
        mini.text(
            xx,
            0.042,
            f"↕ {hi - lo:,.0f}",
            transform=mini.get_xaxis_transform(),
            ha="center",
            va="top",
            fontsize=9.3,
            weight="semibold",
            color=c,
            clip_on=False,
        )
    lane = fig.add_axes([L, y - 0.123, W, 0.113], facecolor=bg)
    lane.set(xlim=(0, minutes), ylim=(-0.55, 3.54))
    lane.set_yticks([])
    lane.set_xticks(
        np.linspace(0, minutes, 7),
        [
            datetime.fromtimestamp(starts[g].timestamp() + x * 60, starts[g].tzinfo).strftime(
                "%H:%M"
            )
            for x in np.linspace(0, minutes, 7)
        ],
    )
    lane.tick_params(length=0, pad=5, labelsize=8.8, labelcolor=note)
    for s in lane.spines.values():
        s.set_visible(False)
    for k, name in enumerate(
        ["Model or assumption", "Example or witness", "Matched comparison", "Numbers with units"]
    ):
        pos = 3 - k
        lane.axhspan(
            pos - 0.36,
            pos + 0.36,
            color=["#ECE9F0", "#F2EBE4", "#E9EEF5", "#F4E7EA"][k],
            alpha=0.69,
        )
        lane.text(
            -0.025,
            pos,
            name,
            transform=lane.get_yaxis_transform(),
            ha="right",
            va="center",
            fontsize=8.6,
            color=ink,
            clip_on=False,
        )
        hit = [(x, cues[k]) for gg, x, w, author, *cues in P if gg == g and cues[k]]
        lane.scatter(
            [x for x, _ in hit],
            [pos] * len(hit),
            s=([9 + min(v, 40) * 1.15 for _, v in hit] if k == 3 else 17),
            c=mt[k],
            edgecolor=bg,
            lw=0.45,
            clip_on=False,
        )
fig.text(
    L,
    0.052,
    "Arrows are selected, verified links. Larger dots in the bottom strip mean more numbers with units per 1,000 words.",
    fontsize=8.25,
    color=note,
)
fig.text(
    L,
    0.029,
    "Word band: local mean ±1 SD (45-minute window; at least 3 replies). Matched reply text: "
    + ", ".join(
        f"{sum(int(row[0]) == i for row in P)}/{len(T[i])} {data['groups'][i]['label'].lower()}"
        for i in range(2)
    )
    + ".",
    fontsize=8.25,
    color=note,
)
fig.savefig(args.out, facecolor=bg)
