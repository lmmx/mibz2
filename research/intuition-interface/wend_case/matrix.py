"""Wordless still. Rows are left producers. Columns are right producers."""
from .subject import CELLS


def token(x, y, word):
    if word == "red":
        return f'<circle cx="{x}" cy="{y}" r="10" fill="#c54e30"/>'
    if word == "blue":
        return f'<path d="M{x} {y-12}l12 12-12 12-12-12Z" fill="#195d96"/>'
    raise ValueError("this palette has two named tokens")


def still(q):
    parts = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 360 286">']
    left, right = q.inventories
    for x, y, word in (
        [(55, 109 + 108 * i, w) for i, w in enumerate(left)] +
        [(168 + 120 * i, 30, w) for i, w in enumerate(right)]
    ):
        a, b = word.split("-")
        parts.append(f'<g transform="translate({x} {y})">{token(-17, 0, a)}'
                     f'<path d="M-3 0H3" stroke="#647579" stroke-width="2"/>{token(17, 0, b)}</g>')
    for i, j in CELLS:
        x, y = 168 + j * 120, 109 + i * 108
        legal, equal = (i, j) in q.legal, (i, j) in q.equal
        fill = "#beecdf" if legal and equal else "#edf4f3" if legal else "#f1ece6"
        parts.append(f'<g transform="translate({x} {y})">'
                     f'<rect x="-55" y="-49" width="110" height="98" rx="12" fill="{fill}"/>')
        if equal:
            parts.append('<circle r="23" fill="none" stroke="#006759" stroke-width="4"/>')
        if legal:
            parts.append('<circle r="5" fill="#164940"/>')
        else:
            parts.append('<path d="M-39 35L39 -35" stroke="#9b7659" stroke-width="4"/>')
        parts.append('</g>')
    return "".join(parts) + "</svg>"
