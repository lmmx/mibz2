"""Right-end orbit-grammar census for clipped context union.

Requires grammar_prefix_price.py and NumPy. Run with raw input paths;
each file is sampled at its first 200,000 raw bytes.
"""

import argparse
import numpy as np
from grammar_prefix_price import BandList, rle1, cyclic_sa


def build(last):
    starts = np.r_[0, np.nonzero(last[1:] != last[:-1])[0] + 1]
    widths = np.diff(np.r_[starts, len(last)]).tolist()
    labels = last[starts].tolist()
    r = len(labels)
    bottom = BandList(list(range(r)))
    top = BandList(sorted(range(r), key=labels.__getitem__))
    word = list(range(r))
    rules = [None] * r
    sizes = [1] * r
    while top.last != bottom.last:
        a, z = top.last, bottom.last
        rule = len(rules)
        children = (word[z], word[a])
        sizes.append(sum(sizes[i] for i in children))
        rules.append(children)
        if widths[a] > widths[z]:
            widths[a] -= widths[z]
            word[z] = rule
            bottom.remove(z)
            bottom.insert_after(z, a)
        elif widths[a] < widths[z]:
            widths[z] -= widths[a]
            word[a] = rule
            top.remove(a)
            top.insert_after(a, z)
        else:
            top.remove(a)
            bottom.remove(z)
            bottom.replace(a, z)
            word[z] = rule
    root = word[top.last]
    assert sizes[root] == len(last)
    return rules, sizes, root, labels, starts


def expand(roots, labels, rules):
    data = bytearray()
    stack = list(reversed(roots))
    while stack:
        v = stack.pop()
        if rules[v] is None:
            data.append(labels[v])
        else:
            a, b = rules[v]
            stack.extend([b, a])
    return bytes(data)


def price(path):
    with open(path, "rb") as f:
        text = rle1(f.read(200_000))
    price_text(text, str(path))


def price_text(text, label):
    sa = cyclic_sa(text)
    n = len(text)
    last = np.frombuffer(text, np.uint8)[(sa - 1) % n]
    rules, sizes, root, labels, starts = build(last)
    root_text = expand([root], labels, rules)
    physical_start = (text + text).find(root_text)
    assert physical_start >= 0 and root_text == (text + text)[physical_start : physical_start + n]
    anchor = (-physical_start) % n
    marks = set()
    previous = {}
    for c, lo, hi in zip(labels, starts, np.r_[starts[1:], n]):
        if c in previous:
            marks.update((int(sa[previous[c]]), int(sa[lo])))
        previous[c] = hi - 1
    starts = np.array(sorted(marks))
    for budget in (15, 63):
        gaps = np.diff(np.r_[starts, starts[0] + n])
        holes = np.array(gaps > budget)
        physical_mask = np.zeros(n, dtype=bool)
        for p in starts:
            end = p + budget
            physical_mask[p : min(n, end)] = True
            physical_mask[: max(0, end - n)] = True
        root_mask = np.roll(physical_mask, -physical_start)
        sums = np.r_[0, np.cumsum(root_mask)]
        covered = []
        opened = 0
        stack = [(root, 0)]
        while stack:
            v, lo = stack.pop()
            end = lo + sizes[v]
            count = sums[end] - sums[lo]
            if count == 0:
                continue
            if count == sizes[v] and not lo < anchor < end:
                covered.append(((lo + physical_start) % n, v))
                continue
            opened += 1
            a, b = rules[v]
            stack.extend([(b, lo + sizes[a]), (a, lo)])
        cover_roots = [v for p, v in sorted(covered)]
        assert len(cover_roots) <= opened + 1
        assert (
            expand(cover_roots, labels, rules)
            == np.frombuffer(text, np.uint8)[physical_mask].tobytes()
        )
        seen = set()
        stack = list(cover_roots)
        while stack:
            v = stack.pop()
            if v in seen or rules[v] is None:
                continue
            seen.add(v)
            stack.extend(rules[v])
        print(
            label,
            budget,
            "holes",
            int(holes.sum()),
            "open",
            opened,
            "kept",
            len(covered),
            "distinct kept binary",
            len(seen),
            "g",
            len(rules) - len(labels),
            "U",
            sums[-1],
        )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("paths", nargs="+")
    for p in parser.parse_args().paths:
        price(p)
