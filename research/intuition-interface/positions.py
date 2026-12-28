"""Test what survives a change of medium, ignoring all inspection attributes."""
from xml.etree import ElementTree as ET

from cuts import score
from ground import film, require
from plate import HOT, INK, MARKS, PAPER, frames, svg


def visible(tree):
    """A syntactic equality test of the drawing instructions, not a perception metric."""
    root = ET.fromstring(tree)
    for item in root.iter():
        for name in list(item.attrib):
            if name.startswith("data-"):
                del item.attrib[name]
    return ET.tostring(root)


def slots(kept, selected, dx):
    items = [f'<g transform="translate({dx} 0)">']
    for i, row in enumerate(kept):
        pos = 35 * i
        if row == selected:
            items.append(f'<circle cx="{pos}" r="13" fill="{HOT}"/>')
            items.append(f'<circle cx="{pos}" r="5" fill="{PAPER}"/>')
        else:
            items.append(f'<circle cx="{pos}" r="5" fill="{INK}"/>')
    return "".join(items) + "</g>"


def address_plate(starts):
    t = film()
    kept = sorted(t.keep)
    pieces = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1120 272" width="1120" height="272">'
              f'<rect width="1120" height="272" rx="18" fill="{PAPER}"/>']
    for i, start in enumerate(starts):
        a = t.entry(start)
        require(len(a.word) == 9 and i < 2, "pair of nine-byte words required")
        pieces.append(f'<g transform="translate(0 {77+i*118})">')
        pieces.append(slots(kept, a.start, 44))
        pieces.append('<rect x="304" y="-39" width="512" height="78" rx="13" fill="#e5f0ee"/>')
        for j, c in enumerate(a.word):
            pieces.append(f'<g transform="translate({344+54*j} 0)">{MARKS[c]}</g>')
        for x in (249, 840):
            pieces.append(f'<path d="M{x} 0h30m-9 -8l9 8l-9 8" fill="none" '
                          f'stroke="{INK}" stroke-width="3"/>')
        pieces.append(slots(kept, a.end, 901))
        pieces.append("</g>")
    return "".join(pieces) + "</svg>"


def recover(doc):
    """Decode highlighted slots from geometry alone, with the public six-slot key."""
    kept = sorted(film().keep)
    pairs = []
    for row in ET.fromstring(visible(doc))[1:]:
        slots = []
        for side in [row[0], row[-1]]:
            dots = [int(m.get("cx")) for m in side if m.get("r") == "13"]
            require(len(dots) == 1 and dots[0] % 35 == 0, "missing place")
            slots.append(kept[dots[0] // 35])
        pairs.append(slots)
    return pairs


def compare(starts):
    a, b = map(score, starts)
    require(len(frames(a)) == len(frames(b)), "different durations")
    equal = [visible(svg(a, at=i)) == visible(svg(b, at=i)) for i in range(len(frames(a)))]
    receipt = recover(address_plate(starts))
    require(receipt == [[x, film().entry(x).end] for x in starts], "address loss")
    return dict(same_drawing_at_each_cut_frame=equal, place_readback=receipt,
                external_key=sorted(film().keep))
