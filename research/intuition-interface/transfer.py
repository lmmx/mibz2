"""A new probe generated from sorted rotations, outside the teaching search."""
from ground import Table, backwards, require


def probe():
    word = b"abracadabra"
    rows = sorted(word[i:] + word[:i] for i in range(len(word)))
    t = Table(bytes(row[-1] for row in rows), rows.index(word), 2)
    # Choose both occurrences by the first two bytes of their rotations.
    starts = [i for i, row in enumerate(rows) if row.startswith(b"ab")]
    a, b = [t.entry(x) for x in starts]
    require(a.end != b.end and a.word == b.word and len(a.word) == 2, "need a collision")
    require([backwards(t)[x] for x in starts] == [a, b], "reference")
    reduced = t.keep - {a.end}
    after = [t.entry(x, reduced) for x in starts]
    path = [t.walk(x, 4) for x in starts]
    require(max(len(h.word) for h in after) < 4, "not enough clues")
    require(after[1] == b and after[0].word == a.word + t.entry(a.end).word
            and after[0].end == t.entry(a.end).end, "locality")
    return dict(text=word.decode(), retained=sorted(t.keep), removed=a.end,
                clues=[dict(rows=p, bytes=t.spell(p).decode()) for p in path],
                actual=[h.record() for h in (a, b)], edited=[h.record() for h in after])


def puzzle(d):
    rows = "\n".join(" → ".join(map(str, p["rows"])) + "    " + p["bytes"] for p in d["clues"])
    return (f"Take the sorted rotations of “{d['text']}”. Retain rows {d['retained']}. "
            "Here are two short walks, each with the four bytes written on departure.\n\n"
            f"{rows}\n\nGive the first word and the landing in each case. "
            f"If only the stop at {d['removed']} disappears, which answer changes? "
            "What stays the same?")


def solution(d):
    return "\n".join(f"From {a['start']}, write “{bytes(a['word']).decode()}” and land at {a['end']}. "
                     + ("This answer stays the same." if a == b else
                        f"After the edit, write “{bytes(b['word']).decode()}” and land at {b['end']}.")
                     for a, b in zip(d["actual"], d["edited"]))
