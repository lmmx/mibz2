"""Figures for the three decoder posts of 26 December 2026.

    python3 docs/scripts/figures_december_decoder.py --inject POST.md

`--inject` replaces the line after each `<!-- fig:NAME -->` marker in the post with that figure's <svg>.

Sources:
- twice: median call times at ten threads from the acceptance run of the change (origin/evidence 262cb197,
  bench-contiguous-large-output-i9, 550.8 and 268.1 ms). Where 0.5.35's bar is divided is an estimate:
  1 GiB at the 6.08 GB/s that 0.5.35 reached on the 839 MB file in the same run is 177 ms.
- outgrow: conceptual; the rule is `attempt_with` in src/placed/contiguous/budget.rs at v0.5.36.
- kink: median wall times of bench/release-scaling's 0.5.37 run, both releases.
- pieces: worked by hand on the column of "bananabandana", with a run of one row as "short".
- handoff: conceptual; `runs::ranks` in src/ at v0.5.38, with its threshold of 16 rows.
- seam: conceptual; the scanner's input window in src/parallel.rs at v0.5.38.
"""

import re
import sys

INK, FRAME, SURFACE = "var(--bf-ink)", "var(--bf-frame)", "var(--bf-surface)"
COLOURS = {c: (f"var(--bf-{c}-tint)", f"var(--bf-{c})") for c in ("blue", "green", "steel", "amber")}


def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;").replace('"', "&quot;")


def svg(h, body, aria):
    return f'<svg viewBox="0 0 720 {h}" role="img" aria-label="{esc(aria)}">' + "".join(body) + "</svg>"


def text(o, x, y, s, size=14, cls="bf-t", anchor="start"):
    o.append(f'<text class="{cls}" x="{x:.1f}" y="{y:.1f}" text-anchor="{anchor}" style="font-size:{size}px">{esc(s)}</text>')


def rect(o, x, y, w, h, colour=None, dash=None):
    fill, stroke = COLOURS[colour] if colour else (SURFACE, FRAME)
    d = f";stroke-dasharray:{dash}" if dash else ""
    o.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" style="fill:{fill};stroke:{stroke};stroke-width:1{d}"/>')


def box(o, x, y, w, h, s, colour=None, dash=None, size=14):
    rect(o, x, y, w, h, colour, dash)
    text(o, x + w / 2, y + h / 2 + 5, s, size, "bf-t", "middle")


def line(o, x1, y1, x2, y2, stroke="var(--bf-vz-grid)", sw=1.0, dash=None):
    d = f";stroke-dasharray:{dash}" if dash else ""
    o.append(f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" style="stroke:{stroke};stroke-width:{sw}{d}"/>')


def arrow(o, x1, y1, x2, y2):
    """A horizontal or vertical arrow."""
    line(o, x1, y1, x2, y2, INK, 1.5)
    if x1 == x2:
        s = 5 if y2 > y1 else -5
        d = f"M {x2 - 4} {y2 - s} L {x2} {y2} L {x2 + 4} {y2 - s}"
    else:
        s = 5 if x2 > x1 else -5
        d = f"M {x2 - s} {y2 - 4} L {x2} {y2} L {x2 - s} {y2 + 4}"
    o.append(f'<path d="{d}" style="fill:none;stroke:{INK};stroke-width:1.5"/>')


def twice():
    o, x0, k = [], 90, 1.0
    first = 2**30 / 6.08e9 * 1000
    assert round(first) == 177
    text(o, x0 - 12, 45, "0.5.35", 15, "bf-ts", "end")
    box(o, x0, 22, first * k, 36, "decode 1 GiB", "amber")
    box(o, x0 + first * k, 22, (550.8 - first) * k, 36, "decode all 1.68 GB again", "steel")
    text(o, x0 + 550.8 * k + 8, 45, "551 ms", 15, "bf-ts")
    text(o, x0 + first * k, 76, "↑ given up here, and discarded", 13, "bf-tm", "start")
    text(o, x0 - 12, 117, "0.5.36", 15, "bf-ts", "end")
    box(o, x0, 94, 268.1 * k, 36, "decode 1.68 GB once", "green")
    text(o, x0 + 268.1 * k + 8, 117, "268 ms", 15, "bf-ts")
    line(o, x0, 146, x0 + 600, 146, FRAME)
    for t in range(0, 601, 100):
        line(o, x0 + t * k, 146, x0 + t * k, 151, FRAME)
        text(o, x0 + t * k, 167, str(t), 13, "bf-tm", "middle")
    text(o, x0 + 300, 188, "milliseconds for the call, ten threads", 14, "bf-t", "middle")
    return svg(198, o, "Two bars of time for one call. 0.5.35: about 177 ms decoding the first GiB, then about 374 ms "
               "decoding the whole 1.68 GB again, 551 ms in all. 0.5.36: 268 ms, decoding it once.")


def outgrow():
    o, x0, c, h = [], 60, 44, 32
    lengths = {"A": 4, "B": 3, "C": 5}
    assert sum(lengths.values()) == 12

    def buffer(y, size, blocks, spare=None):
        rect(o, x0, y, size * c, h)
        for i in range(1, size):
            line(o, x0 + i * c, y, x0 + i * c, y + h)
        x = 0
        for b in blocks:
            box(o, x0 + x * c, y, lengths[b] * c, h, f"block {b}", "green" if b != "C" else "blue")
            x += lengths[b]
        if spare:
            text(o, x0 + (x + size) / 2 * c, y + 21, spare, 13, "bf-tm", "middle")

    text(o, x0, 20, "1  The guess was 10. A and B are written; C is known to need 5, and 3 are left.", 14, "bf-ts")
    buffer(32, 10, "AB", "3 left")
    box(o, x0 + 10.5 * c, 32, 3.5 * c, h, "C waits: 5", "blue", "5 4")
    text(o, x0, 104, "2  Before 0.5.36: everything is thrown away, and another method starts at A.", 14, "bf-ts")
    rect(o, x0, 116, 10 * c, h, None, "5 4")
    text(o, x0 + 5 * c, 137, "A and B must be decoded again", 14, "bf-tm", "middle")
    text(o, x0, 188, "3  From 0.5.36: the threads stop, the buffer grows, and C is written.", 14, "bf-ts")
    buffer(200, 14, "ABC", "spare")
    text(o, x0, 252, "A and B are kept. C is not decoded again either: its text was only waiting for a place.", 14, "bf-t")
    return svg(264, o, "A buffer of ten cells holds block A, four cells, and block B, three. Block C needs five and three are "
               "left. Before 0.5.36 the buffer was discarded and all blocks decoded again. From 0.5.36 the buffer grows "
               "to fourteen cells, A and B stay, and C is written after them.")


KINK = {"0.5.36": {1: 227.8, 2: 204.9, 4: 71.5, 8: 42.1}, "0.5.37": {1: 225.2, 2: 126.5, 4: 71.8, 8: 42.1}}


def kink():
    o, x0, top, H, vmax = [], 70, 40, 220, 250
    Y = lambda v: top + H - v / vmax * H
    for v in range(0, vmax + 1, 50):
        line(o, x0, Y(v), 700, Y(v))
        text(o, x0 - 8, Y(v) + 5, str(v), 13, "bf-tm", "end")
    text(o, x0, 20, "milliseconds for the 210 MB file", 14, "bf-t")
    for i, t in enumerate((1, 2, 4, 8)):
        x = x0 + 24 + i * 156
        for j, (rel, colour) in enumerate((("0.5.36", "steel"), ("0.5.37", "green"))):
            v = KINK[rel][t]
            rect(o, x + j * 56, Y(v), 52, v / vmax * H, colour)
            text(o, x + j * 56 + 26, Y(v) - 6, str(int(v + 0.5)), 14, "bf-ts", "middle")
        text(o, x + 54, top + H + 20, f"{t} thread" + "s" * (t > 1), 14, "bf-t", "middle")
    for x, colour, rel in ((430, "steel", "0.5.36"), (530, "green", "0.5.37")):
        rect(o, x, 9, 14, 14, colour)
        text(o, x + 21, 21, rel, 14, "bf-t")
    return svg(292, o, "Bars of time by thread count for 0.5.36 and 0.5.37. One thread: 228 and 225 ms. Two: 205 and 127. "
               "Four: 72 and 72. Eight: 42 and 42.")


COLUMN, START = "nndnbbaanaaaa", 6


def cut():
    """The column's runs, with the start row on its own: (first row, letters)."""
    out = []
    for i, ch in enumerate(COLUMN):
        if out and out[-1][1][0] == ch and i not in (START, START + 1):
            out[-1] = (out[-1][0], out[-1][1] + ch)
        else:
            out.append((i, ch))
    return out


def pieces():
    o, x0, c, h = [], 80, 44, 34
    ps = cut()
    whole = [m.group() for m in re.finditer(r"(.)\1*", COLUMN)]
    at, kept = 0, {START}
    for w in whole:
        if len(w) == 1:
            kept.add(at)
        at += len(w)
    assert len(ps) == 8 and kept == {2, 3, 6, 8}

    def row(y, colour):
        for a, w in ps:
            col = colour(a)
            rect(o, x0 + a * c, y, len(w) * c, h, col)
            for i, ch in enumerate(w):
                text(o, x0 + (a + i + 0.5) * c, y + 23, ch, 17, "bf-ts", "middle")

    for i in range(13):
        text(o, x0 + (i + 0.5) * c, 16, str(i), 13, "bf-tm", "middle")
    text(o, x0 - 10, 16, "row", 13, "bf-tm", "end")
    text(o, x0, 48, "The older method: all eight pieces are joined", 15, "bf-ts")
    row(58, lambda a: "steel")
    text(o, x0, 128, "Open: four rows are kept, and only four pieces are joined", 15, "bf-ts")
    row(138, lambda a: "amber" if a in kept else "steel")
    for x, colour, s in ((x0, "steel", "piece to be joined"), (x0 + 200, "amber", "row kept, for the final walk")):
        rect(o, x, 192, 14, 14, colour)
        text(o, x + 21, 204, s, 14, "bf-t")
    return svg(216, o, "The column nndnbbaanaaaa cut into eight pieces, with row 6 on its own. The older method joins all eight. "
               "Open keeps rows 2, 3, 6 and 8 and joins the other four pieces: rows 0 to 1, 4 to 5, 7, and 9 to 12.")


def handoff():
    o = []
    W, h = 150, 42

    def stage(x, y, s, colour="steel"):
        box(o, x, y, W, h, s, colour, None, 15)

    text(o, 10, 20, "Before", 15, "bf-ts")
    stage(10, 32, "move-to-front")
    arrow(o, 162, 53, 190, 53)
    for i, s in enumerate(("a × 3", "b × 1", "a × 20")):
        box(o, 194, 26 + i * 27, 88, 24, s, "amber", None, 14)
    text(o, 238, 124, "a list of runs", 13, "bf-tm", "middle")
    arrow(o, 286, 53, 314, 53)
    stage(318, 32, "Pass 1 reads it")
    arrow(o, 470, 53, 498, 53)
    line(o, 10, 142, 710, 142)
    text(o, 10, 166, "From 0.5.38, in the whole-output call", 15, "bf-ts")
    stage(10, 178, "move-to-front", "green")
    arrow(o, 162, 199, 498, 199)
    text(o, 330, 190, "no list, no second reading", 14, "bf-tm", "middle")
    for y in (26, 172):
        for i, (s, colour) in enumerate((("a:  rows 0, 1, 2", "blue"), ("b:  row 3", "blue"), ("long run: a, 20 rows", "green"))):
            box(o, 502, y + i * 27, 208, 24, s, colour, None, 14)
    text(o, 606, 270, "what the next stage needs", 13, "bf-tm", "middle")
    return svg(282, o, "Before: the move-to-front stage writes a list of runs, a times 3, b times 1, a times 20; Pass 1 reads it and "
               "queues the rows of the short runs under their letters and notes the long run. After: the move-to-front stage "
               "makes the same queues and note directly.")


def seam():
    o, x0 = [], 20
    text(o, x0, 20, "Before: every piece is copied into one window, which is then scanned", 15, "bf-ts")
    box(o, x0, 32, 320, 32, "piece 1, as read", "steel")
    box(o, x0 + 360, 32, 320, 32, "piece 2, as read", "steel")
    arrow(o, x0 + 160, 68, x0 + 160, 90)
    arrow(o, x0 + 520, 68, x0 + 520, 90)
    box(o, x0, 94, 680, 32, "a copy of both, scanned for blocks", "amber")
    text(o, x0, 168, "From 0.5.38: each piece is scanned where it is", 15, "bf-ts")
    box(o, x0, 180, 320, 32, "piece 1, scanned in place", "green")
    box(o, x0 + 360, 180, 320, 32, "piece 2, scanned in place", "green")
    rect(o, x0 + 284, 180, 36, 32, "amber")
    rect(o, x0 + 360, 180, 36, 32, "amber")
    line(o, x0 + 302, 212, x0 + 322, 238, INK, 1.2)
    line(o, x0 + 378, 212, x0 + 358, 238, INK, 1.2)
    box(o, x0 + 304, 240, 36, 28, "", "amber")
    box(o, x0 + 340, 240, 36, 28, "", "amber")
    text(o, x0 + 390, 259, "only the bytes at the join are copied", 14, "bf-t")
    return svg(278, o, "Before: two pieces of input are both copied whole into one window. After: each piece is scanned in place, "
               "and only a few bytes on either side of the boundary between them are copied together.")


FIGS = {f.__name__: f for f in (twice, outgrow, kink, pieces, handoff, seam)}

if __name__ == "__main__":
    if sys.argv[1] == "--inject":
        s = open(sys.argv[2], encoding="utf-8").read()
        for name in re.findall(r"<!-- fig:(\w+) -->", s):
            s, k = re.subn(rf"(<!-- fig:{name} -->\n)[^\n]*", lambda m, f=FIGS[name]: m.group(1) + f(), s)
            assert k == 1, name
        open(sys.argv[2], "w", encoding="utf-8").write(s)
    else:
        print(FIGS[sys.argv[1]]())
