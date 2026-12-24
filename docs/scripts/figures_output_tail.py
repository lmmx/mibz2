"""Figures for "Using a block's unwritten output as its own scratch space" (blog, December 2026).

    python3 docs/scripts/figures_output_tail.py --inject POST.md

`--inject` replaces the line after each `<!-- fig:NAME -->` marker with that figure's <svg>.

Sources:
- moments: conceptual; the rule is `spell_out_u16_v2` in src/open/out_tail_tour.rs at v0.5.25
  (`d + cnt * INLINE <= safe_top`), with 2-code pages, 1-byte codes and 4-byte slots.
- workers: paired ratios, geometric mean and 95% t-interval, recomputed from the raw samples of
  the adoption panel (origin/evidence 990723b5), the release check (bde03884) and
  bench/release-scaling/2026-12-14-...-0.5.25/runs.jsonl. Worker counts and kernels are
  `trimmed` / `Plan::lazy` in src/parallel.rs at v0.5.25.
"""

import re
import sys


def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def svg(h, body, aria):
    return (
        f'<svg viewBox="0 0 720 {h}" role="img" aria-label="{esc(aria)}">'
        + "".join(body)
        + "</svg>"
    )


def text(o, x, y, s, size=13.0, cls="bf-tm", anchor="start", weight=None, extra=""):
    st = f"font-size:{size}px" + (f";font-weight:{weight}" if weight else "") + extra
    o.append(
        f'<text class="{cls}" x="{x:.1f}" y="{y:.1f}" text-anchor="{anchor}" style="{st}">{esc(s)}</text>'
    )


def rect(o, x, y, w, h, fill, stroke="var(--bf-frame)", rx=0, dash=None, title=None):
    st = f"fill:{fill};stroke:{stroke};stroke-width:1" + (
        f";stroke-dasharray:{dash}" if dash else ""
    )
    t = f"<title>{esc(title)}</title>" if title else ""
    o.append(
        f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" rx="{rx}" style="{st}">{t}</rect>'
    )


def line(o, x1, y1, x2, y2, stroke="var(--bf-vz-grid)", sw=1.0, dash=None):
    st = f"stroke:{stroke};stroke-width:{sw}" + (f";stroke-dasharray:{dash}" if dash else "")
    o.append(f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" style="{st}"/>')


def arrow(o, x1, y1, x2, y2):
    """A vertical arrow, ink-coloured."""
    line(o, x1, y1, x2, y2, "var(--bf-ink)", 1.5)
    s = 5 if y2 > y1 else -5
    o.append(
        f'<path d="M {x2 - 4} {y2 - s} L {x2} {y2} L {x2 + 4} {y2 - s}" '
        'style="fill:none;stroke:var(--bf-ink);stroke-width:1.5"/>'
    )


BLOCK = "the cat sat on the mat and ran!!"
WORDS = {
    "a": "the ",
    "b": "cat ",
    "c": "sat ",
    "d": "on ",
    "e": "mat",
    "f": " and",
    "g": " ran",
    "h": "!",
}
PAGES = ["ab", "cd", "ae", "fg", "hh"]  # in text order
AT = [
    30,
    26,
    28,
    24,
    22,
]  # where each page sits: pages are handed out from the top as walkers fill them
assert "".join(WORDS[c] for p in PAGES for c in p) == BLOCK and len(BLOCK) == 32


def moments():
    o = []
    x0, c, h = 40, 20, 28

    def cells(y, upto, live, gone=()):
        for i in range(32):
            rect(
                o, x0 + i * c, y, c, h, "var(--bf-green-tint)" if i < upto else "var(--bf-surface)"
            )
            if i < upto:
                ch = BLOCK[i]
                text(o, x0 + i * c + c / 2, y + 19, "·" if ch == " " else ch, 15, "bf-ts", "middle")
        for n in range(5):
            if n in live:
                rect(o, x0 + AT[n] * c, y, 2 * c, h, "var(--bf-amber-tint)", "var(--bf-amber)")
                for j, ch in enumerate(PAGES[n]):
                    text(o, x0 + (AT[n] + j) * c + c / 2, y + 19, ch, 15, "bf-ts", "middle")
            elif n in gone:
                rect(o, x0 + AT[n] * c, y, 2 * c, h, "none", "var(--bf-amber)", dash="3 3")

    y = 22
    text(o, x0, y, "1  Building the words", 15, "bf-ts")
    y += 12
    rect(o, x0, y, 170, h, "var(--bf-steel-tint)", "var(--bf-steel)")
    text(o, x0 + 85, y + 19, "lists still needed", 13, "bf-t", "middle")
    rect(o, x0 + 170, y, 300, h, "var(--bf-amber-tint)", "var(--bf-amber)")
    text(o, x0 + 320, y + 19, "words, as they are spelled →", 13, "bf-t", "middle")
    rect(o, x0 + 470, y, 170, h, "var(--bf-surface)")
    text(o, x0 + 555, y + 19, "not used yet", 13, "bf-tm", "middle")
    y += h + 19
    text(
        o,
        x0,
        y,
        "If the tail is too short, or the words overflow it: start again, building them in",
        13,
        "bf-t",
    )
    text(o, x0, y + 17, "the decoder’s own memory, as the previous release did.", 13, "bf-t")

    y += 54
    text(o, x0, y, "2  The tour has written its codes, one per word", 15, "bf-ts")
    y += 12
    cells(y, 0, range(5))
    for n in range(5):
        text(o, x0 + (AT[n] + 1) * c, y + h + 15, f"p{n + 1}", 12, "bf-tm", "middle")
    text(o, x0, y + h + 15, "byte 0", 12)
    text(o, x0 + 21.6 * c, y + h + 15, "lowest code: byte 22", 12, "bf-tm", "end")

    y += h + 52
    text(
        o, x0, y, "3  Partway: two pages spelled, and the third could reach the codes", 15, "bf-ts"
    )
    y += 12
    cells(y, 15, {2, 3, 4}, {0, 1})
    yb = y + h + 30
    for n in (4, 3, 2):
        arrow(o, x0 + (AT[n] + 1) * c, y + h + 3, x0 + (AT[n] + 1) * c, yb - 3)
    rect(o, x0 + 21 * c, yb, 11 * c, h, "var(--bf-surface)", "var(--bf-steel)", dash="5 4")
    for j, ch in enumerate("aefghh"):
        rect(o, x0 + (21.6 + j) * c, yb + 3, c, h - 6, "var(--bf-amber-tint)", "var(--bf-amber)")
        text(o, x0 + (22.1 + j) * c, yb + 19, ch, 15, "bf-ts", "middle")
    text(
        o, x0 + 20.6 * c, yb + 12, "the codes left move, in reading order, into", 13, "bf-t", "end"
    )
    text(o, x0 + 20.6 * c, yb + 28, "the table the tour has finished reading", 13, "bf-t", "end")

    y = yb + h + 36
    text(o, x0, y, "4  The block is complete", 15, "bf-ts")
    y += 12
    cells(y, 32, ())
    y += h + 26
    for x, f, s, lab in (
        (x0, "var(--bf-green-tint)", "var(--bf-frame)", "finished text"),
        (x0 + 150, "var(--bf-amber-tint)", "var(--bf-amber)", "temporary data"),
        (x0 + 310, "var(--bf-surface)", "var(--bf-frame)", "free, or already read"),
    ):
        rect(o, x, y - 11, 14, 14, f, s)
        text(o, x + 21, y + 1, lab, 13, "bf-t")
    return svg(
        int(y + 14),
        o,
        (
            "A 32-byte output buffer at four moments. First, lists still needed fill the front and the words being "
            "spelled fill part of the tail. Second, ten one-byte codes in five pages fill bytes 22 to 31. Third, "
            "fifteen bytes of text fill the front, two pages have been read, and the six remaining codes move to a "
            "table outside the buffer. Fourth, all 32 bytes are text."
        ),
    )


# (harness, threads asked, wall (mean, lo, hi), cpu (mean, lo, hi))
A, R, P = 0, 1, 2
GROUPS = [
    (
        "not used",
        [
            (A, 1, (1.0118, 0.9846, 1.0397), (1.0135, 0.9885, 1.0392)),
            (R, 1, (1.0097, 0.9833, 1.0367), (1.0096, 0.9835, 1.0365)),
            (R, 2, (1.0059, 0.9843, 1.0279), (1.0066, 0.9913, 1.0222)),
            (R, 4, (0.9849, 0.9615, 1.0088), (0.9854, 0.9660, 1.0053)),
            (P, 1, (1.0102, 0.9764, 1.0452), (1.0102, 0.9764, 1.0452)),
            (P, 2, (1.0105, 0.9898, 1.0316), (1.0029, 0.9866, 1.0195)),
            (P, 4, (1.0001, 0.9737, 1.0272), (1.0002, 0.9812, 1.0195)),
        ],
    ),
    ("4", [(A, 4, (0.8536, 0.8440, 0.8634), (0.8809, 0.8702, 0.8917))]),
    (
        "6",
        [
            (R, 8, (0.8776, 0.8684, 0.8870), (0.8717, 0.8669, 0.8766)),
            (P, 8, (0.8792, 0.8626, 0.8961), (0.8682, 0.8589, 0.8776)),
        ],
    ),
    (
        "7",
        [
            (R, 10, (0.9103, 0.8911, 0.9298), (0.8699, 0.8589, 0.8810)),
            (P, 10, (0.9186, 0.9112, 0.9260), (0.8765, 0.8719, 0.8812)),
        ],
    ),
    (
        "8",
        [
            (A, 8, (0.9631, 0.9383, 0.9887), (0.8969, 0.8749, 0.9195)),
            (A, 10, (0.9689, 0.9418, 0.9968), (0.8833, 0.8619, 0.9053)),
            (A, 12, (0.9660, 0.9385, 0.9944), (0.8893, 0.8676, 0.9115)),
            (R, 12, (0.9428, 0.9175, 0.9687), (0.8715, 0.8518, 0.8915)),
            (R, 16, (0.9799, 0.9311, 1.0312), (0.8840, 0.8568, 0.9120)),
            (R, 20, (0.9884, 0.9414, 1.0378), (0.8733, 0.8501, 0.8970)),
            (P, 12, (0.9545, 0.9284, 0.9813), (0.8583, 0.8267, 0.8912)),
            (P, 16, (0.9918, 0.9350, 1.0519), (0.8834, 0.8354, 0.9342)),
            (P, 20, (0.9732, 0.9392, 1.0083), (0.8897, 0.8589, 0.9217)),
        ],
    ),
]
NAMES = ["adoption test", "release check", "after release"]
COL = ["var(--bf-vz-1)", "var(--bf-vz-2)", "var(--bf-vz-3)"]


def mark(o, k, x, y, title):
    st = f"fill:{COL[k]};stroke:var(--md-default-bg-color);stroke-width:1.5"
    t = f"<title>{esc(title)}</title>"
    if k == 0:
        o.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="6" style="{st}">{t}</circle>')
    elif k == 1:
        o.append(
            f'<rect x="{x - 5.5:.1f}" y="{y - 5.5:.1f}" width="11" height="11" style="{st}">{t}</rect>'
        )
    else:
        o.append(
            f'<path d="M {x:.1f} {y - 7.5:.1f} l 7.5 7.5 l -7.5 7.5 l -7.5 -7.5 z" style="{st}">{t}</path>'
        )


def workers():
    o = []
    left, step, gap = 64, 24, 27
    xs, x = [], left + 20
    for _, pts in GROUPS:
        xs.append([x + i * step for i in range(len(pts))])
        x = xs[-1][-1] + step + gap
    right = xs[-1][-1] + 20
    for k in range(3):
        mark(o, k, 74 + k * 140, 14, NAMES[k])
        text(o, 88 + k * 140, 19, NAMES[k], 14, "bf-t")
    lo, hi, H = 0.82, 1.06, 200
    for p, (top, title) in enumerate(
        ((62, "wall time, 0.5.25 ÷ 0.5.24"), (330, "processor time, 0.5.25 ÷ 0.5.24"))
    ):

        def Y(v, top=top):
            return top + (hi - v) / (hi - lo) * H

        text(
            o, 14, top - 10, title + (" (below 1: 0.5.25 uses less)" if not p else ""), 14, "bf-ts"
        )
        for v in (0.85, 0.90, 0.95, 1.00, 1.05):
            line(
                o,
                left,
                Y(v),
                right,
                Y(v),
                "var(--bf-vz-axis)" if v == 1 else "var(--bf-vz-grid)",
                1.5 if v == 1 else 1,
            )
            text(o, left - 8, Y(v) + 4.5, f"{v:.2f}", 13, "bf-tm", "end")
        for g, (_, pts) in enumerate(GROUPS):
            if g:
                xm = (xs[g - 1][-1] + xs[g][0]) / 2
                line(o, xm, top, xm, top + H, "var(--bf-vz-grid)", 1)
            for i, (k, t, w, c) in enumerate(pts):
                m, a, b = (w, c)[p]
                line(o, xs[g][i], Y(b), xs[g][i], Y(a), COL[k], 2)
                mark(
                    o,
                    k,
                    xs[g][i],
                    Y(m),
                    f"{NAMES[k]}, {t} threads asked: {m:.3f} [{a:.3f}, {b:.3f}]",
                )
                text(o, xs[g][i], top + H + 16, str(t), 12, "bf-tm", "middle")
        text(o, 14, top + H + 16, "threads", 12)
    y = 330 + H + 38
    for g, (lab, _) in enumerate(GROUPS):
        text(o, (xs[g][0] + xs[g][-1]) / 2, y, lab, 15, "bf-ts", "middle")
    text(o, 14, y, "workers", 12)
    text(
        o, (xs[0][0] + right) / 2, y + 22, "workers running the changed code", 14, "bf-t", "middle"
    )
    return svg(
        int(y + 34),
        o,
        (
            "Two dot plots of 0.5.25 over 0.5.24 on Wikidata, grouped by how many workers ran the changed code. "
            "Wall time: about 1 where it is not used, 0.854 at 4 workers, 0.878 and 0.879 at 6, 0.910 and "
            "0.919 at 7, and 0.943 to 0.992 at 8. Processor time: about 1 where not used, and 0.858 to 0.897 "
            "everywhere it runs."
        ),
    )


FIGS = {"moments": moments, "workers": workers}

if __name__ == "__main__":
    if sys.argv[1] == "--inject":
        s = open(sys.argv[2], encoding="utf-8").read()
        for n, f in FIGS.items():
            s, k = re.subn(rf"(<!-- fig:{n} -->\n)[^\n]*", lambda m, f=f: m.group(1) + f(), s)
            assert k == 1, n
        open(sys.argv[2], "w", encoding="utf-8").write(s)
    else:
        print(FIGS[sys.argv[1]]())
