"""Research-flow figures for the blog: who works, who waits and how a result passes on.

The primitives draw with the bf-rf-* classes in docs/site/assets/stylesheets/blog.css, so any
post can reuse them: a lane of work (bar), a publication (bead), an idle or blocked stretch
(dots), a result taken up elsewhere (curve), a label (pill). figure() draws the graphical
abstract of "A physical research glider for three long-horizon researchers", in a wide and a
phone version; run this file to print both SVGs for pasting into the post.
"""

FONT_SCALE = 1.0
LANE = {"I": "vz-1", "II": "vz-2", "III": "vz-3", "G": "vz-4"}


def T(x, y, s, sz=13, w=400, c="ink", a="start", it=False):
    cls = "bf-ts" if w == 600 and sz >= 14 else "bf-t-strong" if w == 600 else "bf-tm" if c == "muted" else "bf-t"
    st = f"font-size:{sz * FONT_SCALE:.1f}px" + (";font-style:italic" if it else "")
    return f'<text class="{cls}" style="{st}" x="{x:.1f}" y="{y:.1f}" text-anchor="{a}">{s}</text>'


def bar(x0, x1, y, col, w=None, op=None, arrow=None):
    n = col[-1]
    s = f'<line class="bf-rf-lane bf-rf-{n}" x1="{x0:.1f}" y1="{y}" x2="{x1:.1f}" y2="{y}"/>'
    if arrow:
        s += f'<path class="bf-rf-head bf-rf-{n}" d="M{x1 + 2:.1f} {y - 6} L{x1 + 11:.1f} {y} L{x1 + 2:.1f} {y + 6}"/>'
    return s


def dots(x0, x1, y):
    return f'<line class="bf-rf-wait" x1="{x0:.1f}" y1="{y}" x2="{x1:.1f}" y2="{y}"/>'


def bead(x, y, col, r=6.5):
    n = col[-1]
    return f'<circle class="bf-rf-bead bf-rf-{n}" cx="{x:.1f}" cy="{y}" r="{r}"/><circle class="bf-rf-glint bf-rf-{n}" cx="{x - r * 0.3:.1f}" cy="{y - r * 0.3:.1f}" r="{r * 0.28:.1f}"/>'


def curve(xa, ya, xb, yb, col, w=2, dash=""):
    my = (ya + yb) / 2
    return f'<path class="bf-rf-pass bf-rf-{col[-1]}" d="M{xa:.1f} {ya} C{xa:.1f} {my:.1f} {xb:.1f} {my:.1f} {xb:.1f} {yb}"/>'


def pill(x, y, s, col="vz-axis", sz=12, pad=8, c="ink"):
    wdt = len(s) * sz * 0.53 + 2 * pad
    k = "bf-rf-chip" + (f" bf-rf-chip-hi bf-rf-{col[-1]}" if col.startswith("vz-") else "")
    return (f'<rect class="{k}" x="{x - wdt / 2:.1f}" y="{y - sz + 1:.1f}" width="{wdt:.1f}" height="{sz + 8}" rx="{(sz + 8) / 2:.1f}"/>'
            + T(x, y + 2.5, s, sz, 400, c, "middle"))


def figure(narrow=False):
    global FONT_SCALE
    FONT_SCALE = 1.15 if narrow else 1.0
    if narrow:
        W, X0, S = 360, 46, 18.0
        yA, yB, yC = 52, 196, 300
        lab = lambda y, a, b: T(8, y, a, 14, 600) + T(8, y + 16, b, 12, 400, "muted")
    else:
        W, X0, S = 720, 196, 30.0
        yA, yB, yC = 30, 146, 222
        lab = lambda y, a, b: T(8, y + 18, a, 14, 600) + T(8, y + 36, b, 12, 400, "muted")
    X = lambda t: X0 + S * t
    o = []
    gap = 22 if narrow else 24
    # --- A: relay under a barrier
    la = [("I", 6), ("II", 8), ("III", 10)]
    ay = [yA + (gap if narrow else 0) + i * gap for i in range(3)] if narrow else [yA + 10 + i * gap for i in range(3)]
    if narrow:
        o.append(lab(yA - 30, "A · the three, behind a barrier", "each publishes, then waits for the round"))
    else:
        o.append(lab(yA, "A · a relay of the three", "each publishes, then waits"))
    for (k, tp), y in zip(la, ay):
        o.append(T(X(0) - 10, y + 4.5, k, 12, 600, "muted", "end"))
        o.append(bar(X(0), X(tp), y, LANE[k]))
        o.append(dots(X(tp) + 8, X(12) - 6, y))
        o.append(bar(X(12) + 8, X(16), y, LANE[k], arrow=True))
        o.append(bead(X(tp), y, LANE[k]))
    bx = X(12)
    o.append(f'<rect class="bf-rf-barrier" x="{bx - 5:.1f}" y="{ay[0] - 13}" width="10" height="{ay[2] - ay[0] + 26}" rx="5"/>')
    o.append(T(bx, ay[0] - 20, "round boundary: all wait", 12, 400, "ink", "middle"))
    # --- B: one researcher
    if narrow:
        o.append(lab(yB - 30, "B · one researcher", "one inquiry from construction to design"))
        by = yB + 10
    else:
        o.append(lab(yB, "B · one researcher", "one inquiry, end to end"))
        by = yB + 26
    lobes = [("construct", 0.4, 5.6, "vz-1"), ("prove", 5.6, 10.8, "vz-2"), ("design", 10.8, 16, "vz-3")]
    h = 15 if narrow else 19
    for name, a, b, col in lobes:
        cx, rx = (X(a) + X(b)) / 2, (X(b) - X(a)) / 2
        o.append(f'<ellipse class="bf-rf-lobe bf-rf-{col[-1]}" cx="{cx:.1f}" cy="{by}" rx="{rx:.1f}" ry="{h}"/>')
        o.append(T(cx, by + 4.5, name, 11.5 if narrow else 14, 600, "ink", "middle"))
    # a few cells in the first lobe
    for dx, dy, r in [(-0.74, -0.2, 3.0), (-0.84, 0.25, 2.4), (-0.66, 0.5, 2.0), (0.8, -0.25, 2.4), (0.72, 0.4, 2.8)]:
        cx, rx = (X(0.4) + X(5.6)) / 2, (X(5.6) - X(0.4)) / 2
        o.append(f'<circle class="bf-rf-cell bf-rf-1" cx="{cx + dx * rx:.1f}" cy="{by + dy * h:.1f}" r="{r}"/>')
    o.append(f'<path class="bf-rf-head bf-rf-3" d="M{X(16) + 3:.1f} {by - 6} L{X(16) + 12:.1f} {by} L{X(16) + 3:.1f} {by + 6}"/>')
    # --- C: physical glider
    if narrow:
        o.append(lab(yC - 30, "C · a physical glider", "experiments on the workstation feed back"))
        cy0 = yC + 12
    else:
        o.append(lab(yC, "C · a physical glider", "experiments on the"))
        o.append(T(8, yC + 52, "workstation feed back", 12, 400, "muted"))
        cy0 = yC + 34
    g2 = 26 if narrow else 28
    cy = {"I": cy0, "II": cy0 + g2, "III": cy0 + 2 * g2, "G": cy0 + 3 * g2 + 18, "W": cy0 + 4 * g2 + 44}
    for k in ("I", "II", "III"):
        o.append(T(X(0) - 10, cy[k] + 4.5, k, 12, 600, "muted", "end"))
        o.append(bar(X(0), X(16), cy[k], LANE[k], arrow=True))
    o.append(T(X(0) - 10, cy["G"] + 4.5, "glider", 12, 600, "muted", "end"))
    o.append(T(X(0) - 10, cy["W"] + 4.5, "i9", 12, 600, "muted", "end"))
    o.append(dots(X(0), X(16), cy["G"]))
    o.append(dots(X(0), X(7.0) - 4, cy["W"]))
    o.append(dots(X(12.9) + 4, X(16), cy["W"]))
    # I's result -> glider builds a test
    o.append(bead(X(4.5), cy["I"], "vz-1"))
    o.append(curve(X(4.5), cy["I"] + 7, X(5.5), cy["G"] - 7, "vz-4", 2))
    o.append(bead(X(5.5), cy["G"], "vz-4", 5.5))
    # experiment capsule
    ex0, ex1 = X(7.0), X(12.9)
    o.append(curve(X(5.5) + 5, cy["G"] + 4, ex0, cy["W"], "vz-4", 1.6))
    o.append(f'<rect class="bf-rf-run bf-rf-4" x="{ex0:.1f}" y="{cy["W"] - 13}" width="{ex1 - ex0:.1f}" height="26" rx="13"/>')
    for i in range(5):
        hx = ex0 + 14 + i * 7
        hh = [6, 10, 8, 13, 11][i]
        o.append(f'<rect class="bf-rf-tick bf-rf-4" x="{hx:.1f}" y="{cy["W"] + 7 - hh:.1f}" width="4" height="{hh}"/>')
    o.append(T(ex0 + 52, cy["W"] + 4.5, "dependent vs batched" if not narrow else "A/B run", 12, 400, "ink", "start"))
    o.append(curve(ex1, cy["W"], X(13.2) - 5, cy["G"] + 4, "vz-4", 1.6))
    o.append(bead(X(13.2), cy["G"], "vz-4", 5.5))
    # finding -> III, with a small feedback branch
    o.append(curve(X(13.2), cy["G"] - 7, X(14), cy["III"] + 7, "vz-4", 2))
    o.append(bead(X(14), cy["III"], "vz-3"))
    # labels for C
    if narrow:
        o.append(T(X(4.5), cy["I"] - 12, "a result", 12, 400, "ink", "middle"))
        o.append(T(X(5.5) - 9, cy["G"] + 19, "builds a test", 12, 400, "ink", "end"))
        o.append(T(X(13.2) + 9, cy["G"] + 19, "reads it", 12, 400, "ink", "start"))
        o.append(T(X(14) - 10, cy["III"] - 12, "a new premise", 12, 400, "ink", "middle"))
    else:
        o.append(pill(X(4.5), cy["I"] - 16, "a result"))
        o.append(pill(X(5.5) + 58, cy["G"] + 0.5, "builds an A/B test"))
        o.append(pill(X(13.2) - 50, cy["G"] + 0.5, "reads the result"))
        o.append(pill(X(14), cy["III"] - 17, "a new premise", "vz-4"))
    # axis
    ya = cy["W"] + (34 if narrow else 36)
    o.append(f'<line x1="{X(0):.1f}" y1="{ya}" x2="{X(16) + 8:.1f}" y2="{ya}" style="stroke:var(--bf-vz-axis);stroke-width:1.2"/>')
    for t in range(0, 17, 4 if narrow else 2):
        o.append(f'<line x1="{X(t):.1f}" y1="{ya}" x2="{X(t):.1f}" y2="{ya + 5}" style="stroke:var(--bf-vz-axis);stroke-width:1.2"/>')
        o.append(T(X(t), ya + 18, str(t), 12, 400, "muted", "middle"))
    o.append(T(X(16) + 8, ya + 34, "illustrative time", 12, 400, "muted", "end", it=True))
    # key
    ky = ya + (58 if narrow else 62)
    items = [("bar", "work in progress"), ("bead", "publication"), ("dots", "waiting or idle"), ("barrier", "barrier"), ("exp", "experiment on the i9"), ("curve", "result passed on")]
    cols = 2 if narrow else 3
    cw = (W - 16) / cols
    for i, (kind, text) in enumerate(items):
        x = 8 + (i % cols) * cw
        y = ky + (i // cols) * 24
        if kind == "bar":
            o.append(bar(x + 4, x + 26, y, "vz-1"))
        elif kind == "bead":
            o.append(bead(x + 15, y, "vz-2", 6))
        elif kind == "dots":
            o.append(dots(x + 2, x + 28, y))
        elif kind == "barrier":
            o.append(f'<rect class="bf-rf-barrier" x="{x + 10:.1f}" y="{y - 10}" width="9" height="20" rx="4.5"/>')
        elif kind == "exp":
            o.append(f'<rect class="bf-rf-run bf-rf-4" x="{x + 1:.1f}" y="{y - 8}" width="28" height="16" rx="8"/>')
        else:
            o.append(f'<path class="bf-rf-pass bf-rf-4" d="M{x + 2:.1f} {y + 6} C{x + 14:.1f} {y + 6} {x + 14:.1f} {y - 6} {x + 28:.1f} {y - 6}"/>')
        o.append(T(x + 36, y + 4.5, text, 12, 400, "ink"))
    H = ky + (2 if narrow else 1) * 24 + 16 + (24 if narrow else 0)
    cls = "bf-narrow-only" if narrow else "bf-wide-only"
    aria = ("Graphical abstract with illustrative times. A: the three researchers in a relay; each publishes and then waits, dotted, "
            "until a round boundary where all must arrive. B: one researcher working through construction, proof and design in a single inquiry. "
            "C: the proposal; the three researchers work continuously, a physical glider takes one researcher's result, builds an A/B test, "
            "runs it on the i9 workstation, reads the result and passes a new premise to another researcher.")
    return f'<svg class="{cls}" viewBox="0 0 {W} {H}" role="img" aria-label="{aria}">' + "".join(o) + "</svg>"


if __name__ == "__main__":
    print(figure(False))
    print(figure(True))
