import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as p
from datetime import datetime
from pathlib import Path
from matplotlib.ticker import MultipleLocator
import json

root = Path(__file__).resolve().parents[1]
out = root / "figures"
out.mkdir(exist_ok=True)
inputs = json.loads((root / "data/three-setups.json").read_text())
bg = "#f8f8f5"
ink = "#162337"
soft = "#506079"
grid = "#d6dce3"
blue = "#2350c9"
green = "#077e6e"
amber = "#b36025"
p.rcParams.update(
    {
        "font.family": "DejaVu Sans",
        "figure.facecolor": bg,
        "axes.facecolor": bg,
        "text.color": ink,
        "axes.labelcolor": ink,
        "xtick.color": soft,
        "ytick.color": soft,
        "font.size": 13,
        "savefig.facecolor": bg,
    }
)


def fig(title, sub, h=8):
    f = p.figure(figsize=(10, h))
    f.text(0.10, 0.94, title, fontsize=26, weight="bold")
    f.text(0.10, 0.896, sub, fontsize=13, color=soft)
    return f


def axstyle(a):
    a.spines[["top", "right", "left"]].set_visible(False)
    a.spines["bottom"].set_color(grid)
    a.grid(axis="y", color=grid, lw=1)
    a.set_axisbelow(True)
    a.tick_params(length=0, pad=7)


def mins(s, t):
    return (
        datetime.fromisoformat(t.replace("Z", "")) - datetime.fromisoformat(s)
    ).total_seconds() / 60


raw = inputs["agents"]


def events(s, d):
    return sorted(
        mins(s, t) for t, _, m in raw if m.startswith("exchange(") and 0 <= mins(s, t) < d
    )


def draw(a, x, c, limit, lw=3):
    a.step([0, *x, limit], [0, *range(1, len(x) + 1), len(x)], where="post", color=c, lw=lw)
    a.scatter(x, range(1, len(x) + 1), s=20, color=c, zorder=4, edgecolor=bg, lw=0.5)


s2 = "2026-12-10T21:20:00"
s3 = "2026-12-11T02:40:00"
x2 = events(s2, 60)
x3 = events(s3, 60)
xn = events(s3, 350)
assert (len(x2), len(x3), len(xn)) == (21, 5, 16)
f = fig("Relay pace across three setups", "Cumulative research turns in equal one-hour windows")
a = f.add_axes([0.12, 0.45, 0.79, 0.37])
axstyle(a)
chat = sorted(mins("2026-12-10T18:59:00", t) for t, _, _ in inputs["chatbots"])
for x, c, label, dy in [
    (x2, blue, "Two seats", 0.7),
    (chat, amber, "Chatbots", 1.6),
    (x3, green, "Three seats", -3.0),
]:
    draw(a, x, c, 60)
    a.text(59.8, len(x) + dy, f"{label}  ·  {len(x)}", ha="right", color=c, weight="bold")
a.set(xlim=(0, 60), ylim=(0, 24), xlabel="Minutes into each window", ylabel="Published turns")
a.yaxis.set_major_locator(MultipleLocator(5))
b = f.add_axes([0.12, 0.14, 0.79, 0.20])
axstyle(b)
draw(b, xn, green, 350, 2.6)
i = max(x - y for y, x in zip(xn, xn[1:]))
left, right = next((y, x) for y, x in zip(xn, xn[1:]) if x - y == i)
b.axvspan(left, right, color="#f1d8bd", alpha=0.55, zorder=0)
b.text(
    (left + right) / 2,
    13.6,
    "2h 55m with no published turn",
    ha="center",
    fontsize=12,
    color="#764520",
)
b.set(
    xlim=(0, 350),
    ylim=(0, 18),
    xticks=[20, 80, 140, 200, 260, 320],
    xticklabels=["03:00", "04:00", "05:00", "06:00", "07:00", "08:00"],
    ylabel="Published turns",
)
b.set_title(
    "Three seats overnight  ·  16 turns by the 08:30 cutoff",
    loc="left",
    fontsize=13,
    weight="bold",
    pad=7,
)
f.text(
    0.10,
    0.055,
    "UTC · 10 Dec: Chatbots 18:59–19:59; two seats 21:20–22:20. 11 Dec: three seats 02:40–03:40.",
    fontsize=10.6,
    color=soft,
)
f.text(
    0.10,
    0.028,
    "Git commit times. Setup, interventions and swarm PRs excluded. Seat count and protocol both changed.",
    fontsize=9.6,
    color=soft,
)
f.savefig(out / "03-relay-pace-all-three.png", dpi=165)
p.close(f)
