"""A wordless score. One time step is one disclosure, never a duration of code."""
from pathlib import Path

from cuts import score
from ground import require

INK = "#153b43"
TEAL = "#006e6e"
HOT = "#c44125"
PAPER = "#fffdf7"
MARKS = {
    97: f'<circle r="16" fill="{TEAL}"/>',
    32: '<rect x="-14" y="-14" width="28" height="28" rx="5" fill="none" stroke="#366d85" stroke-width="3"/>',
    98: '<path d="M-16 15V0a16 16 0 0 1 32 0V15Z" fill="#cb6535"/>',
    110: '<path d="M0 -18L18 15H-18Z" fill="#514da4"/>',
    44: '<path d="M-7 -13H8V3L-4 16H-12L-7 2Z" fill="#9b3856"/>',
    33: '<path d="M-15 -6H-6V-15H6V-6H15V6H6V15H-6V6H-15Z" fill="#9b3856"/>',
    2: '<path d="M0 -16L16 0L0 16L-16 0Z" fill="#363d4f"/>',
}


def frames(s):
    """The first bottom group is held for a prediction, then its boundary vanishes."""
    n, k = len(s["tokens"]), s["split"]
    return ([dict(phase="walk", top=i, bottom=0, joined=False, ticks=2)
             for i in range(k)] +
            [dict(phase="first stop", top=k, bottom=0, joined=False, ticks=8)] +
            [dict(phase="next hop", top=i, bottom=0, joined=False, ticks=3)
             for i in range(k+1, n+1)] +
            [dict(phase="compare", top=n, bottom=k, joined=False, ticks=8),
             dict(phase="remove", top=n, bottom=k, joined=True, ticks=6),
             dict(phase="replay", top=n, bottom=n, joined=True, ticks=16)])


def track(s, y, emitted, joined):
    n, k = len(s["tokens"]), s["split"]
    pitch = 1000 / n
    require(pitch >= 41, "plate needs fewer bytes")
    groups = [(0, n)] if joined else [(0, k), (k, n)]
    marks = [f'<g transform="translate(60 {y})" data-emitted="{emitted}">']
    for left, right in groups:
        x, width = left * pitch, (right-left)*pitch
        marks.append(f'<rect x="{x+6:.3f}" y="39" width="{width-12:.3f}" height="70" '
                     f'rx="13" fill="{"#f9e8db" if joined else "#e5f0ee"}"/>')
        if emitted >= right:
            marks.append(f'<path d="M{x+10:.3f} 120v4q0 5 5 5h{width-30:.3f}q5 0 5 -5v-4" '
                         f'stroke="{HOT if joined else TEAL}" stroke-width="3" fill="none"/>')
    marks.append(f'<path d="M0 0H1000" stroke="{INK}" stroke-width="2"/>')
    for i, row in enumerate(s["rows"]):
        at = pitch * i
        marks.append(f'<g data-row="{row}" transform="translate({at:.3f} 0)">')
        if i == k and joined:
            marks.append(f'<circle r="15" stroke="{HOT}" stroke-dasharray="3 5" '
                         f'fill="none" stroke-width="2"/>')
        if i in (0, n) or (i == k and not joined):
            fill = HOT if i == k else INK
            marks.append(f'<circle r="12" fill="{PAPER}" stroke="{fill}" stroke-width="5"/>')
            marks.append(f'<path d="M0 14V109" stroke="{fill}" stroke-width="2"/>')
        else:
            marks.append(f'<circle r="4" fill="{INK}"/>')
        if i == emitted and emitted:
            marks.append(f'<path d="M-8 -33H8L0 -21Z" fill="{HOT}"/>')
        marks.append("</g>")
        if i < n:
            byte = s["tokens"][i]
            marks.append(f'<g transform="translate({at+pitch/2:.3f} 0)">'
                         f'<path d="M-4 -5L3 0L-4 5" stroke="{INK}" fill="none" stroke-width="2"/>')
            if i < emitted:
                marks.append(f'<g data-byte="{byte}" data-from="{row}" transform="translate(0 74)">'
                             + MARKS[byte] + '</g>')
            marks.append('</g>')
    return ''.join(marks) + '</g>'


def draw(s, state):
    return (track(s, 47, state["top"], False)
            + track(s, 241, state["bottom"], state["joined"]))


def svg(s, moving=False, at=-1):
    opening = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1120 400" '
               'width="1120" height="400">'
               f'<rect width="1120" height="400" rx="18" fill="{PAPER}"/>')
    plan = frames(s)
    if not moving:
        return opening + draw(s, plan[at]) + '</svg>'
    pieces, tick = [], 0
    for i, state in enumerate(plan):
        # A discrete score with 1/5 second ticks. The last frame stays in place.
        end = tick + state["ticks"]
        duration = 'indefinite' if i == len(plan)-1 else f'{(end-tick)*200}ms'
        pieces.append(f'<g visibility="hidden"><set attributeName="visibility" to="visible" '
                      f'begin="{tick*200}ms" dur="{duration}"/>{draw(s, state)}</g>')
        tick = end
    return opening + ''.join(pieces) + '</svg>'


if __name__ == "__main__":
    d = Path("build")
    d.mkdir(exist_ok=True)
    for motion, name in [(False, "plate.svg"), (True, "replay.svg")]:
        (d / name).write_text(svg(score(), motion))
