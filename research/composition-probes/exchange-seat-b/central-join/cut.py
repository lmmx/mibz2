"""Finite raw-order signature of a cut before the two 11 index pairs on the lifted centre."""

from collections import Counter
from random import Random
from check import Coefficients, Family, actual_words, family_maps, from_words, inverse, private


def switch_words(b, code):
    rows, shift = {},0
    for r in range(b):
        for a in range(1 << r):
            node = []
            for _ in range(1 << (b-r-1)):
                flip = (code >> shift) & 1
                node.extend((flip, 1-flip))
                shift += 1
            rows[r,a] = node
    return rows


def signature(b, lists, late):
    """Low two actual coordinates are the preserved virtual lane of the index."""
    bits = []
    for rows in lists:
        for (r,a),word in rows.items():
            sides = {((4*a+s) >> r) == 3 for s in range(4)}
            if late in sides:
                bits.extend(word)
    return bytes(bits)


def survey(b, exhaustive):
    bits = b*(1 << (b-1))
    rng = Random(14113+b)
    codes = range(1 << bits) if exhaustive else [rng.getrandbits(bits) for _ in range(600)]
    late_words, early_words = Counter(), Counter()
    both = 0
    for code in codes:
        fwd = switch_words(b,code)
        p = from_words(b,fwd)
        rev = actual_words(inverse(p))
        both += all(all(x != y for x,y in zip(word[::2],word[1::2])) for word in rev.values())
        late_words[signature(b,(fwd,rev),True)] += 1
        early_words[signature(b,(fwd,rev),False)] += 1
    print(f"butterfly M={1<<b} {'exhaustive' if exhaustive else 'sample'}, "
          f"worlds={sum(late_words.values())}, paired also in inverse={both}, "
          f"distinct early/late={len(early_words)}/{len(late_words)}, "
          f"largest common early/late={max(early_words.values())}/{max(late_words.values())}")


def physical_cut():
    b = 2
    f, model = Family(4 << b,2), Coefficients(b+2,2)
    cut = 0
    threshold = bytes((2,1,2,1))
    for h,offset,group,_ in f.groups:
        name = f.names[h][group[0][0]]
        key = name if not offset else name[offset:]+f.prefix[(h+1) % f.s]
        if key >= threshold:
            break
        cut += len(group)
    seen = ({}, {})
    inverse_seen = ({}, {})
    for code in range(16):
        fwd = switch_words(b,code)
        p = from_words(b,fwd)
        rev = actual_words(inverse(p))
        maps = family_maps(model,p,0,0)
        tape = f.owned("A",private(maps,"A"),{})
        for side,part in enumerate((tape[:cut], tape[cut:])):
            iso = signature(b,(fwd,rev),bool(side))
            assert seen[side].setdefault(iso,part) == part
            assert inverse_seen[side].setdefault(part,iso) == iso
    print(f"raw Alice tape M=4 cut={cut}/{len(tape)}, worlds=16, "
          f"physical early/late classes={len(seen[0])}/{len(seen[1])}")


if __name__ == "__main__":
    physical_cut()
    survey(2,True)
    survey(3,True)
    survey(5,False)
