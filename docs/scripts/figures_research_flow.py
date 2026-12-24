"""Research-flow figures for the blog: who works, who waits and how a result passes on.

The forms are drawn as glass, after the artworks made for the physical research glider post:
a lane of work is a glass tube with a highlight along its top, a publication is a glass bead,
a barrier is a glass capsule with a knuckle where each lane meets it, an experiment on
hardware is a violet capsule, a result passed on is a tube that bends between lanes, and a
feedback sprig ends in bulbs. Colours come from the bf-rf-* classes in
docs/site/assets/stylesheets/blog.css (bf-rf-1 to bf-rf-4 follow the vz palette), so the
figures follow the light and dark schemes; each SVG carries its own gradients, named with a
prefix so two figures on one page do not collide.

figure() draws the graphical abstract of "A physical research glider for three long-horizon
researchers", in a wide and a phone version; run this file to print both SVGs.
"""

FONT_SCALE = 1.0
LANE = {"I": 1, "II": 2, "III": 3, "G": 4}


class Glass:
    """Primitives for one SVG; `p` prefixes its gradient ids."""

    def __init__(self, p):
        self.p = p

    def defs(self):
        p = self.p
        g = ["<defs>"]
        for n in (1, 2, 3, 4):
            g.append(
                f'<linearGradient id="{p}-tube{n}" x1="0" y1="0" x2="0" y2="1">'
                f'<stop offset="0" class="bf-rf-stop bf-rf-{n}" stop-opacity="0.35"/>'
                f'<stop offset="0.45" class="bf-rf-stop bf-rf-{n}" stop-opacity="0.95"/>'
                f'<stop offset="1" class="bf-rf-stop bf-rf-{n}" stop-opacity="0.6"/></linearGradient>'
                f'<radialGradient id="{p}-sph{n}" cx="0.36" cy="0.3" r="0.75">'
                f'<stop offset="0" class="bf-rf-stop-hl" stop-opacity="0.95"/>'
                f'<stop offset="0.45" class="bf-rf-stop bf-rf-{n}" stop-opacity="0.35"/>'
                f'<stop offset="1" class="bf-rf-stop bf-rf-{n}" stop-opacity="0.95"/></radialGradient>'
                f'<radialGradient id="{p}-lobe{n}" cx="0.5" cy="0.45" r="0.6">'
                f'<stop offset="0" class="bf-rf-stop-hl" stop-opacity="0.25"/>'
                f'<stop offset="0.7" class="bf-rf-stop bf-rf-{n}" stop-opacity="0.12"/>'
                f'<stop offset="1" class="bf-rf-stop bf-rf-{n}" stop-opacity="0.4"/></radialGradient>'
            )
        g.append(
            f'<linearGradient id="{p}-glass" x1="0" y1="0" x2="1" y2="0">'
            f'<stop offset="0" class="bf-rf-stop-hl" stop-opacity="0.9"/>'
            f'<stop offset="0.5" class="bf-rf-stop-ink" stop-opacity="0.08"/>'
            f'<stop offset="1" class="bf-rf-stop-hl" stop-opacity="0.7"/></linearGradient>'
            f'<linearGradient id="{p}-chip" x1="0" y1="0" x2="0" y2="1">'
            f'<stop offset="0" class="bf-rf-stop-hl" stop-opacity="0.95"/>'
            f'<stop offset="1" class="bf-rf-stop-ink" stop-opacity="0.06"/></linearGradient>'
        )
        g.append("</defs>")
        return "".join(g)

    def tube(self, x0, x1, y, n, arrow=False, h=9):
        s = (
            f'<rect class="bf-rf-lane bf-rf-{n}" x="{x0 - h / 2:.1f}" y="{y - h / 2:.1f}" width="{x1 - x0 + h:.1f}" '
            f'height="{h}" rx="{h / 2}" fill="url(#{self.p}-tube{n})"/>'
            f'<rect class="bf-rf-sheen" x="{x0:.1f}" y="{y - h / 2 + 1.6:.1f}" width="{x1 - x0:.1f}" height="1.6" rx="0.8"/>'
        )
        if arrow:
            s += f'<path class="bf-rf-head bf-rf-{n}" d="M{x1 + 5:.1f} {y - 7} L{x1 + 14:.1f} {y} L{x1 + 5:.1f} {y + 7}"/>'
        return s

    def bead(self, x, y, n, r=7):
        return (
            f'<circle class="bf-rf-bead bf-rf-{n}" cx="{x:.1f}" cy="{y:.1f}" r="{r}" fill="url(#{self.p}-sph{n})"/>'
            f'<ellipse class="bf-rf-glint" cx="{x - r * 0.32:.1f}" cy="{y - r * 0.38:.1f}" rx="{r * 0.32:.1f}" ry="{r * 0.2:.1f}"/>'
        )

    def wait(self, x0, x1, y):
        return f'<line class="bf-rf-wait" x1="{x0:.1f}" y1="{y}" x2="{x1:.1f}" y2="{y}"/>'

    def bend(self, xa, ya, xb, yb, n):
        my = (ya + yb) / 2
        d = f"M{xa:.1f} {ya:.1f} C{xa:.1f} {my:.1f} {xb:.1f} {my:.1f} {xb:.1f} {yb:.1f}"
        return (
            f'<path class="bf-rf-pass bf-rf-{n}" d="{d}"/><path class="bf-rf-pass-sheen" d="{d}"/>'
        )

    def barrier(self, x, y0, y1, lanes):
        s = f'<rect class="bf-rf-barrier" x="{x - 6:.1f}" y="{y0:.1f}" width="12" height="{y1 - y0:.1f}" rx="6" fill="url(#{self.p}-glass)"/>'
        for y in lanes:
            s += f'<ellipse class="bf-rf-barrier" cx="{x:.1f}" cy="{y:.1f}" rx="9" ry="5.5" fill="url(#{self.p}-glass)"/>'
        s += f'<line class="bf-rf-sheen-line" x1="{x - 2.5:.1f}" y1="{y0 + 5:.1f}" x2="{x - 2.5:.1f}" y2="{y1 - 5:.1f}"/>'
        return s

    def run(self, x0, x1, y, h=26):
        s = (
            f'<rect class="bf-rf-run bf-rf-4" x="{x0:.1f}" y="{y - h / 2:.1f}" width="{x1 - x0:.1f}" height="{h}" rx="{h / 2}" fill="url(#{self.p}-lobe4)"/>'
            f'<rect class="bf-rf-sheen" x="{x0 + h / 2:.1f}" y="{y - h / 2 + 3:.1f}" width="{x1 - x0 - h:.1f}" height="2" rx="1"/>'
        )
        return s

    def chip(self, x, y, text, sz=12, n=None):
        wdt = len(text) * sz * 0.53 * FONT_SCALE + 18
        k = "bf-rf-chip" + (f" bf-rf-chip-hi bf-rf-{n}" if n else "")
        base = f'<rect class="bf-rf-chip-base" x="{x - wdt / 2:.1f}" y="{y - sz:.1f}" width="{wdt:.1f}" height="{sz + 9}" rx="{(sz + 9) / 2:.1f}"/>'
        return base + (
            f'<rect class="{k}" x="{x - wdt / 2:.1f}" y="{y - sz:.1f}" width="{wdt:.1f}" height="{sz + 9}" rx="{(sz + 9) / 2:.1f}" fill="url(#{self.p}-chip)"/>'
            + T(x, y + 2.5, text, sz, 400, "ink", "middle")
        )

    def lobe(self, x0, x1, y, h, n):
        cx, rx = (x0 + x1) / 2, (x1 - x0) / 2
        return (
            f'<ellipse class="bf-rf-lobe bf-rf-{n}" cx="{cx:.1f}" cy="{y:.1f}" rx="{rx:.1f}" ry="{h}" fill="url(#{self.p}-lobe{n})"/>'
            f'<path class="bf-rf-sheen-line" d="M{cx - rx * 0.62:.1f} {y - h * 0.62:.1f} Q{cx:.1f} {y - h * 1.02:.1f} {cx + rx * 0.62:.1f} {y - h * 0.62:.1f}"/>'
        )

    def sprig(self, x, y0, y1, n=2, r=4.2):
        """A feedback sprig rising from (x, y0) to y1, branching into bulbs."""
        mid = (y0 + y1) / 2
        s = f'<path class="bf-rf-sprig bf-rf-{n}" d="M{x:.1f} {y0:.1f} C{x + 6:.1f} {mid:.1f} {x - 6:.1f} {mid:.1f} {x:.1f} {y1 + 10:.1f}"/>'
        tips = [(-11, -6), (0, -12), (10, -4), (-5, 6)]
        for dx, dy in tips:
            s += f'<path class="bf-rf-sprig bf-rf-{n}" d="M{x:.1f} {y1 + 10:.1f} Q{x + dx * 0.3:.1f} {y1 + 4:.1f} {x + dx:.1f} {y1 + dy:.1f}"/>'
        for dx, dy in tips:
            s += self.bead(x + dx, y1 + dy - r * 0.6, n, r)
        return s


def T(x, y, s, sz=13, w=400, c="ink", a="start", it=False):
    cls = (
        "bf-ts"
        if w == 600 and sz >= 14
        else "bf-t-strong"
        if w == 600
        else "bf-tm"
        if c == "muted"
        else "bf-t"
    )
    st = f"font-size:{sz * FONT_SCALE:.1f}px" + (";font-style:italic" if it else "")
    return f'<text class="{cls}" style="{st}" x="{x:.1f}" y="{y:.1f}" text-anchor="{a}">{s}</text>'


def cells(g, cx, cy, rx, ry, n, spots):
    """Glass cells inside a lobe, at fractional offsets (dx, dy, r)."""
    return "".join(g.bead(cx + dx * rx, cy + dy * ry, n, r) for dx, dy, r in spots)


def veins(cx, cy, rx, ry, n):
    """A branching vein pattern, as in the artwork's proof lobe, kept clear of the label."""
    o = []
    for side in (-1, 1):
        x0 = cx + side * rx * 0.95
        for k, dy in enumerate((-0.45, 0.0, 0.42)):
            x1, y1 = cx + side * rx * 0.48, cy + dy * ry
            o.append(
                f'<path class="bf-rf-vein bf-rf-1" d="M{x0:.1f} {cy:.1f} Q{(x0 + x1) / 2:.1f} {cy + dy * ry * 0.3:.1f} {x1:.1f} {y1:.1f}"/>'
            )
            o.append(
                f'<path class="bf-rf-vein bf-rf-1" d="M{(x0 + x1) / 2:.1f} {cy + dy * ry * 0.2:.1f} l{-side * rx * 0.12:.1f} {(-1 if dy <= 0 else 1) * ry * 0.35:.1f}"/>'
            )
    return "".join(o)


def rays(cx, cy, rx, ry, n):
    """Rays from a focal point low in the design lobe, as in the artwork."""
    import math

    fx, fy = cx, cy + ry * 0.55
    o = [f'<circle class="bf-rf-glow bf-rf-{n}" cx="{fx:.1f}" cy="{fy:.1f}" r="{ry * 0.35:.1f}"/>']
    for k in range(13):
        a = math.pi * (1.05 + 0.9 * k / 12)
        L = rx * (0.55 if k % 2 else 0.8)
        o.append(
            f'<line class="bf-rf-ray bf-rf-{n}" x1="{fx:.1f}" y1="{fy:.1f}" x2="{fx + math.cos(a) * L:.1f}" y2="{fy + math.sin(a) * L * ry / rx * 1.4:.1f}"/>'
        )
    return "".join(o)


def figure(narrow=False):
    global FONT_SCALE
    FONT_SCALE = 1.15 if narrow else 1.0
    g = Glass("rfn" if narrow else "rfw")
    if narrow:
        W, X0, S = 360, 46, 17.4
        yA, yB, yC = 52, 196, 300
        lab = lambda y, a, b: T(8, y, a, 14, 600) + T(8, y + 16, b, 12, 400, "muted")
    else:
        W, X0, S = 720, 196, 29.4
        yA, yB, yC = 30, 146, 222
        lab = lambda y, a, b: T(8, y + 18, a, 14, 600) + T(8, y + 36, b, 12, 400, "muted")
    X = lambda t: X0 + S * t
    o = [g.defs()]
    gap = 22 if narrow else 24
    # --- A: relay under a barrier
    la = [("I", 6), ("II", 8), ("III", 10)]
    ay = [yA + gap + i * gap for i in range(3)] if narrow else [yA + 10 + i * gap for i in range(3)]
    if narrow:
        o.append(
            lab(
                yA - 30,
                "A · the three, behind a barrier",
                "each publishes, then waits for the round",
            )
        )
    else:
        o.append(lab(yA, "A · a relay of the three", "each publishes, then waits"))
    for (k, tp), y in zip(la, ay):
        n = LANE[k]
        o.append(T(X(0) - 12, y + 4.5, k, 12, 600, "muted", "end"))
        o.append(g.tube(X(0), X(tp), y, n))
        o.append(g.wait(X(tp) + 9, X(12) - 10, y))
        o.append(g.tube(X(12) + 12, X(16), y, n, arrow=True))
        o.append(g.bead(X(tp), y, n))
    bx = X(12)
    o.append(g.barrier(bx, ay[0] - 14, ay[2] + 14, ay))
    o.append(T(bx, ay[0] - 21, "round boundary: all wait", 12, 400, "ink", "middle"))
    # --- B: one researcher
    if narrow:
        o.append(lab(yB - 30, "B · one researcher", "one inquiry from construction to design"))
        by = yB + 12
    else:
        o.append(lab(yB, "B · one researcher", "one inquiry, end to end"))
        by = yB + 26
    h = 17 if narrow else 21
    stages = [("construct", 0.3, 5.6, 3), ("prove", 5.4, 10.8, 1), ("design", 10.6, 16, 2)]
    for name, a, b, n in stages:
        o.append(g.lobe(X(a), X(b), by, h, n))
    c0, r0 = (X(0.3) + X(5.6)) / 2, (X(5.6) - X(0.3)) / 2
    o.append(
        cells(
            g,
            c0,
            by,
            r0,
            h,
            3,
            [
                (-0.8, -0.15, 3.2),
                (-0.7, 0.4, 2.6),
                (-0.6, -0.45, 2.2),
                (-0.86, 0.32, 1.8),
                (0.74, -0.3, 2.6),
                (0.82, 0.25, 2.2),
                (0.64, 0.45, 1.8),
            ],
        )
    )
    c1, r1 = (X(5.4) + X(10.8)) / 2, (X(10.8) - X(5.4)) / 2
    o.append(veins(c1, by, r1, h, 1))
    c2, r2 = (X(10.6) + X(16)) / 2, (X(16) - X(10.6)) / 2
    o.append(rays(c2, by, r2, h, 2))
    for name, a, b, n in stages:
        o.append(
            T(
                (X(a) + X(b)) / 2, by + 4.5, name, 12 if narrow else 14, 600, "ink", "middle"
            ).replace('class="bf-ts"', 'class="bf-ts bf-rf-halo"', 1)
        )
    o.append(
        f'<path class="bf-rf-head bf-rf-2" d="M{X(16) + 5:.1f} {by - 7} L{X(16) + 14:.1f} {by} L{X(16) + 5:.1f} {by + 7}"/>'
    )
    # --- C: physical glider
    if narrow:
        o.append(lab(yC - 30, "C · a physical glider", "experiments on the workstation feed back"))
        cy0 = yC + 14
    else:
        o.append(lab(yC, "C · a physical glider", "experiments on the"))
        o.append(T(8, yC + 52, "workstation feed back", 12, 400, "muted"))
        cy0 = yC + 34
    g2 = 26 if narrow else 28
    cy = {
        "I": cy0,
        "II": cy0 + g2,
        "III": cy0 + 2 * g2,
        "G": cy0 + 3 * g2 + 18,
        "W": cy0 + 4 * g2 + 44,
    }
    o.append(T(X(0) - 12, cy["G"] + 4.5, "glider", 12, 600, "muted", "end"))
    o.append(T(X(0) - 12, cy["W"] + 4.5, "i9", 12, 600, "muted", "end"))
    o.append(g.wait(X(0), X(15.2), cy["G"]))
    ex0, ex1 = X(7.0), X(12.9)
    o.append(g.wait(X(0), ex0 - 5, cy["W"]))
    o.append(g.wait(ex1 + 5, X(15.2), cy["W"]))
    # the bends sit under the lanes they leave and enter
    o.append(g.bend(X(4.5), cy["I"] + 6, X(5.5), cy["G"] - 7, 4))
    o.append(g.bend(X(5.5) + 6, cy["G"] + 3, ex0 + 4, cy["W"] - 8, 4))
    o.append(g.bend(ex1 - 4, cy["W"] - 8, X(13.2) - 6, cy["G"] + 3, 4))
    o.append(g.bend(X(13.2), cy["G"] - 7, X(14), cy["III"] + 6, 4))
    for k in ("I", "II", "III"):
        n = LANE[k]
        o.append(T(X(0) - 12, cy[k] + 4.5, k, 12, 600, "muted", "end"))
        o.append(g.tube(X(0), X(15.6), cy[k], n, arrow=True))
    o.append(g.bead(X(4.5), cy["I"], 1))
    o.append(g.bead(X(5.5), cy["G"], 4, 6))
    o.append(g.run(ex0, ex1, cy["W"]))
    for i in range(5):
        hx = ex0 + 16 + i * 7
        hh = [6, 10, 8, 13, 11][i]
        o.append(
            f'<rect class="bf-rf-tick bf-rf-4" x="{hx:.1f}" y="{cy["W"] + 7 - hh:.1f}" width="4" height="{hh}" rx="1"/>'
        )
    o.append(
        T(
            ex0 + 54,
            cy["W"] + 4.5,
            "dependent vs batched" if not narrow else "A/B run",
            12,
            400,
            "ink",
            "start",
        )
    )
    o.append(g.bead(X(13.2), cy["G"], 4, 6))
    o.append(g.bead(X(14), cy["III"], 3))
    # a feedback sprig: the inquiry changed by what the machine showed
    o.append(g.sprig(X(16.35) + (2 if narrow else 4), cy["W"], cy["I"] - (6 if narrow else 4)))
    if narrow:
        o.append(T(X(4.5), cy["I"] - 13, "a result", 12, 400, "ink", "middle"))
        o.append(T(X(5.5) - 10, cy["G"] + 20, "builds a test", 12, 400, "ink", "end"))
        o.append(T(X(13.2) + 10, cy["G"] + 20, "reads it", 12, 400, "ink", "start"))
        o.append(T(X(13.4), cy["III"] - 13, "a new premise", 12, 400, "ink", "middle"))
    else:
        o.append(g.chip(X(4.5), cy["I"] - 16, "a result"))
        o.append(g.chip(X(5.5) - 82, cy["G"] + 0.5, "builds an A/B test"))
        o.append(g.chip(X(13.2) - 72, cy["G"] + 0.5, "reads the result"))
        o.append(g.chip(X(13.6), cy["III"] - 17, "a new premise", n=4))
    # axis
    ya = cy["W"] + (34 if narrow else 36)
    o.append(f'<line class="bf-rf-axis" x1="{X(0):.1f}" y1="{ya}" x2="{X(16) + 8:.1f}" y2="{ya}"/>')
    for t in range(0, 17, 4 if narrow else 2):
        o.append(
            f'<line class="bf-rf-axis" x1="{X(t):.1f}" y1="{ya}" x2="{X(t):.1f}" y2="{ya + 5}"/>'
        )
        o.append(T(X(t), ya + 18, str(t), 12, 400, "muted", "middle"))
    o.append(T(X(16) + 8, ya + 34, "illustrative time", 12, 400, "muted", "end", it=True))
    # key
    ky = ya + (58 if narrow else 62)
    items = [
        ("tube", "work in progress"),
        ("bead", "publication"),
        ("wait", "waiting or idle"),
        ("barrier", "barrier: all must arrive"),
        ("run", "experiment on the i9"),
        ("bend", "result passed on"),
        ("sprig", "feedback that changes an inquiry"),
    ]
    cols = 2 if narrow else 3
    cw = (W - 16) / cols
    for i, (kind, text) in enumerate(items):
        x = 8 + (i % cols) * cw
        y = ky + (i // cols) * 26
        if kind == "tube":
            o.append(g.tube(x + 6, x + 26, y, 1))
        elif kind == "bead":
            o.append(g.bead(x + 16, y, 2, 7))
        elif kind == "wait":
            o.append(g.wait(x + 2, x + 30, y))
        elif kind == "barrier":
            o.append(g.barrier(x + 16, y - 11, y + 11, [y]))
        elif kind == "run":
            o.append(g.run(x + 2, x + 30, y, 16))
        elif kind == "bend":
            o.append(g.bend(x + 4, y + 6, x + 28, y - 6, 4))
        else:
            o.append(
                f'<path class="bf-rf-sprig bf-rf-2" d="M{x + 16:.1f} {y + 10:.1f} L{x + 16:.1f} {y - 1:.1f} M{x + 16:.1f} {y + 2:.1f} Q{x + 12:.1f} {y - 1:.1f} {x + 8:.1f} {y - 3:.1f} M{x + 16:.1f} {y + 2:.1f} Q{x + 20:.1f} {y:.1f} {x + 24:.1f} {y - 2:.1f}"/>'
            )
            o.append(
                g.bead(x + 8, y - 5, 2, 3.4)
                + g.bead(x + 16, y - 4, 2, 3.4)
                + g.bead(x + 24, y - 4, 2, 3.4)
            )
        o.append(T(x + 38, y + 4.5, text, 12, 400, "ink"))
    rows = (len(items) + cols - 1) // cols
    H = ky + (rows - 1) * 26 + 18
    cls = "bf-narrow-only" if narrow else "bf-wide-only"
    aria = (
        "Graphical abstract with illustrative times, drawn as glass. A: the three researchers in a relay; each publishes and then waits, dotted, "
        "until a round boundary where all must arrive. B: one researcher working through construction, proof and design in a single inquiry. "
        "C: the proposal; the three researchers work continuously, a physical glider takes one researcher's result, builds an A/B test, "
        "runs it on the i9 workstation, reads the result and passes a new premise to another researcher; a feedback sprig marks the inquiry it changes."
    )
    return (
        f'<svg class="{cls}" viewBox="0 0 {W} {H}" role="img" aria-label="{aria}">'
        + "".join(o)
        + "</svg>"
    )


if __name__ == "__main__":
    print(figure(False))
    print(figure(True))
