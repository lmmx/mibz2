"""A fourth test, across representations. Can an observation feed a later question?"""
from itertools import product
import json

from ground import Table, film, require

OBSERVERS = ("length", "word", "word+9", "word+10", "landing", "entry")
TASKS = ("spell", "next byte", "resume", "merged word", "merged landing")


def observations(t, x):
    a = t.entry(x)
    prefix = t.spell(t.walk(a.end, 10))
    return {"length": len(a.word), "word": a.word, "word+9": (a.word, prefix[:9]),
            "word+10": (a.word, prefix), "landing": a.end, "entry": (a.word, a.end)}


def questions(t, x):
    a = t.entry(x)
    require(a.start != a.end, "no second stop to remove")
    b = t.entry(x, t.keep - {a.end})
    return {"spell": a.word, "next byte": t.last[t.psi[a.end]], "resume": a.end,
            "merged word": b.word, "merged landing": b.end}


def factor(rows, observe, answer):
    """Return a real decoder on the finite image, or two reasons one cannot exist."""
    lookup = {}
    origins = {}
    for x in rows:
        key, value = observe(x), answer(x)
        if key in lookup and lookup[key] != value:
            return None, (origins[key], x)
        lookup[key], origins[key] = value, x
    return lookup, None


def connect(t, channel, task):
    rows = sorted(t.keep)
    return factor(rows, lambda x: observations(t, x)[channel], lambda x: questions(t, x)[task])


def inspect(t):
    result = {}
    for channel in OBSERVERS:
        result[channel] = {}
        for task in TASKS:
            lookup, pair = connect(t, channel, task)
            if pair:
                x, y = pair
                record = dict(conflict=pair, identical=repr(observations(t, x)[channel]),
                              answers=[repr(questions(t, z)[task]) for z in pair])
            else:
                record = dict(on_image=[[repr(k), repr(v)] for k, v in lookup.items()])
            result[channel][task] = record
    return result


def first_accident():
    # Search valid distinct rotations, a repeated symbol, and no RLE1 shortening.
    for n in range(2, 9):
        for letters in product(b"ab", repeat=n):
            word = bytes(letters)
            if b"aaaa" in word or b"bbbb" in word:
                continue
            rotations = sorted(word[i:] + word[:i] for i in range(n))
            if len(set(rotations)) < n:
                continue
            t = Table(bytes(r[-1] for r in rotations), rotations.index(word), 2)
            if len(t.keep) < 2:
                continue
            _, pair = connect(t, "word", "next byte")
            if pair:
                return dict(block=word.decode(), last=t.last.decode(),
                            retained=sorted(t.keep), collision=pair,
                            words=[t.entry(i).word.decode() for i in pair],
                            next_bytes=[questions(t, i)["next byte"] for i in pair])
    raise ValueError("no separating block within bound")


def matrix(results):
    lines = ["| Available | " + " | ".join(TASKS) + " |",
             "|---" * (1 + len(TASKS)) + "|"]
    for c in OBSERVERS:
        cells = []
        for task in TASKS:
            record = results[c][task]
            if "conflict" in record:
                cells.append("≠ " + "/".join(map(str, record["conflict"])))
            else:
                cells.append("yes")
        lines.append("| " + c + " | " + " | ".join(cells) + " |")
    return "\n".join(lines)


if __name__ == "__main__":
    print(matrix(inspect(film())))
    print(json.dumps(first_accident()))
