"""Use the original finite factor test unchanged on three quite different targets."""
from dataclasses import replace

from factor import factor
from .subject import MIRRORS, POOL, PROBES, reading


def probes():
    cases = POOL + MIRRORS + PROBES
    records = reading()
    views = {
        "inventories": lambda q: q.inventories,
        "permissions": lambda q: q.legal,
        "dots and rings": lambda q: (q.legal, q.equal),
        "dots, rings and right name": lambda q: (q.legal, q.equal, q.right),
        "default report": lambda q: records[q.key]["default"]["same"],
    }
    tasks = {
        "possible": lambda q: bool(q.hits),
        "after shared": lambda q: bool(replace(q, shared=True).hits),
        "thorough report": lambda q: records[q.key]["thorough"]["same"],
    }

    def serial(x):
        if isinstance(x, frozenset):
            return sorted(x)
        if isinstance(x, tuple):
            return list(map(serial, x))
        return x

    def test(view, task):
        decoder, pair = factor(cases, view, task)
        if pair:
            return dict(observed=serial(view(pair[0])),
                        conflict={q.key: task(q) for q in pair})
        return dict(decoder=[[serial(key), value] for key, value in decoder.items()])

    return {name: {t: test(v, f) for t, f in tasks.items()} for name, v in views.items()}
