"""C. Can one edit permissions while preserving the source of an untied view?"""
from dataclasses import replace
from itertools import product
import json

from factor import factor
from .subject import ALL, DIAGONAL, Question, reading

STATES = (Question(), Question(shared=False), Question(link="renamed", shared=False),
          Question(link="renamed"))
VIEWS = DIAGONAL, ALL


def set_shared(q, value):
    return replace(q, shared=value)


def set_same_name(q, value):
    if type(value) is not bool or q.link == "reuse":
        raise ValueError("edit a fresh right parameter only")
    return replace(q, link="fresh" if value else "renamed")


def failure(get, put, views):
    """Return the first violated equation, with concrete inputs."""
    for s in STATES:
        if put(s, get(s)) != s:
            return "GetPut", s, get(s)
        for v in views:
            if get(put(s, v)) != v:
                return "PutGet", s, v
            for w in views:
                if put(put(s, v), w) != put(s, w):
                    return "PutPut", s, v, w
    return None


def possible_puts():
    # PutGet fixes the one output for diagonal and gives three choices
    # for each of the four full-view outputs. No further freedom remains.
    fibres = {v: [s for s in STATES if s.legal == v] for v in VIEWS}
    keys = tuple(product(STATES, VIEWS))
    for outputs in product(*(fibres[v] for _, v in keys)):
        yield dict(zip(keys, outputs))


def audit():
    counts = dict(PutGet=0, also_GetPut=0, also_PutPut=0)
    counterexamples = []
    for table in possible_puts():
        counts["PutGet"] += 1
        if any(table[s, s.legal] != s for s in STATES):
            continue
        counts["also_GetPut"] += 1
        bad = failure(lambda q: q.legal, lambda q, v: table[q, v], VIEWS)
        if bad is None:
            counts["also_PutPut"] += 1
        else:
            law, s, v, w = bad
            counterexamples.append(dict(law=law, start=s.key, write=[len(v), len(w)],
                                        via=table[table[s, v], w].key, direct=table[s, w].key))
    return dict(counts=counts, failures=counterexamples)


def observation(q):
    return q.inventories, q.equal, q.legal, q.hits


def contrast():
    data = reading()

    def observed(q):
        return observation(q), tuple(data[q.key][m]["same"] for m in ("default", "thorough"))

    def later(q):
        return bool(set_shared(q, True).hits)

    _, pair = factor(STATES, observed, later)
    decoder, _ = factor(STATES, lambda q: q.right, later)
    return dict(identical_now=[q.key for q in pair], after_shared=[later(q) for q in pair],
                decoded_with_name=[dict(right=key,
                                        possible_after_shared=v) for key, v in decoder.items()])


if __name__ == "__main__":
    print(json.dumps(dict(**audit(), **contrast()), indent=2))
