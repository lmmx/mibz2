"""Experiment A. Interpret a finite derivation. No free text enters the narrator."""
from dataclasses import dataclass
import json

from ground import Hop, backwards, film, require, show


@dataclass(frozen=True)
class Term:
    rule: str
    inputs: tuple[str, ...] = ()
    row: int | None = None


def account(x=14, rival=13, route="forward"):
    # Names bind results. The same intermediate answer feeds two different questions.
    t = film()
    y = t.entry(x).end
    return [
        ("problem", Term("resume")),
        ("stops", Term("select", ("problem",))),
        ("one", Term(route, ("stops",), x)),
        ("next", Term("forward", ("stops",), y)),
        ("other", Term(route, ("stops",), rival)),
        ("address", Term("distinguish", ("problem", "one", "other"))),
        ("change", Term("remove", ("one", "next"))),
        ("saving", Term("compare", ("problem", "one"))),
    ]


def run(script, name="mini"):
    """A judgement is available only after its rule succeeds in this one table."""
    t = film(name)
    done, log = {}, []
    for label, term in script:
        require(type(label) is str and label.isidentifier() and label not in done, "binder")
        require(all(ref in done for ref in term.inputs), f"missing prerequisite for {label}")
        values = [done[ref][1] for ref in term.inputs]
        signature = tuple(done[ref][0] for ref in term.inputs)
        x = term.row
        require((type(x) is int if term.rule in ("forward", "inverse") else x is None),
                "unexpected or missing row")
        proof = {}
        match term.rule, signature:
            case "resume", ():
                kind, result = "goal", "same bytes and resumption row"
                line = ("Can we skip lookups in a row-by-row walk and still write the same "
                        "bytes and resume at the right row?")
            case "select", ("goal",):
                kind, result = "set", sorted(t.keep)
                line = (f"In this {len(t.last)}-row example, give a lookup entry to the starting "
                        f"row {t.primary} and each row in a run of at most {t.limit} equal bytes "
                        f"in the last column. That leaves {result}. Call these rows retained. "
                        "Write the first byte of the current row, then move. Stop on the first "
                        "arrival at any retained row, even the one you left.")
            case ("forward" | "inverse"), ("set",):
                require(x in values[0], "start has no entry")
                if term.rule == "forward":
                    path = t.path(x)
                    result = Hop(x, t.spell(path), path[-1])
                    lead = "Follow " + " → ".join(map(str, path)) + "."
                else:
                    result = backwards(t)[x]
                    path = t.walk(x, len(result.word))
                    lead = ("Work back from each retained destination to the first retained "
                            "predecessor, reading the last column. Reverse the bytes. "
                            f"The path back to {x} is " + " → ".join(map(str, reversed(path))) + ".")
                # Discharge the interface for either producer.
                require(path[0] == x and len(path) > 1 and path[-1] in values[0]
                        and not set(path[1:-1]).intersection(values[0])
                        and result == Hop(x, t.spell(path), path[-1]), "first return")
                kind = "entry"
                proof = dict(path=list(path), departures=list(path[:-1]), landing=path[-1])
                line = (f"{lead} The entry at {x} writes {show(result.word)} "
                        f"and resumes at {result.end}.")
            case "distinguish", ("goal", "entry", "entry"):
                _, a, b = values
                require(a.word == b.word and a.end != b.end, "need a word collision")
                left, right = [t.spell(t.walk(z, len(t.last))) for z in (a.end, b.end)]
                k = next((i for i, pair in enumerate(zip(left, right)) if pair[0] != pair[1]), None)
                kind, result = "refutation", "word alone cannot determine the landing"
                proof = dict(landings=[a.end, b.end], common=list(left[:k]), difference=k)
                line = (f"Could we recover the address from the word alone? {show(a.word)} "
                        f"would have to give both {a.end} and {b.end}.")
                if k is not None:
                    proof["alternatives"] = [left[k], right[k]]
                    line += (f" Even the next {k} bytes agree. The following byte is "
                             f"{show(left[k:k+1])} from {a.end} and {show(right[k:k+1])} "
                             f"from {b.end}.")
            case "remove", ("entry", "entry"):
                a, b = values
                require(a.end == b.start and a.start != b.start and b.start != b.end,
                        "need consecutive entries and a surviving start and landing")
                reduced = t.keep - {b.start}
                merged = Hop(a.start, a.word + b.word, b.end)
                require(merged == t.entry(a.start, reduced), "splice disagrees with replay")
                kind, result = "intervention", merged
                proof = dict(held_fixed=["last", "psi", "start"], removed=b.start,
                             stops=sorted(reduced), replay=list(t.path(a.start, reduced)))
                line = (f"What if we remove only the stop at {b.start}? Keep the ordinary "
                        f"walk fixed. The hop from {a.start} now includes {show(b.word)} "
                        f"and writes {show(merged.word)} before stopping at {b.end}.")
            case "compare", ("goal", "entry"):
                _, a = values
                k = len(a.word)
                require(k > 1, "no lookup reduction for this entry")
                kind, result = "conditional", k - 1
                proof = dict(unit="logical table reads", ordinary=k, replacement=1,
                             excludes=["construction", "spelling", "wall time"])
                line = (f"One precomputed entry at {a.start} can replace {k} ordinary lookups. "
                        f"It gives us both {show(a.word)} and the address {a.end} where we resume. "
                        "This counts table lookups only.")
            case _:
                raise ValueError(f"unlicensed rule or premise kinds {term.rule!r} {signature}")
        done[label] = kind, result
        log.append(dict(id=label, rule=term.rule, uses=list(term.inputs), kind=kind,
                        answer=result.record() if isinstance(result, Hop) else result,
                        witness=proof, prose=line))
    return dict(scope=dict(fixture=name, limit=t.limit, primary=t.primary,
                           units="original rows, bytes before RLE1 expansion"), steps=log)


def prose(log):
    return "\n\n".join(step["prose"] for step in log["steps"])


if __name__ == "__main__":
    import argparse
    p = argparse.ArgumentParser()
    p.add_argument("--inverse", action="store_true")
    p.add_argument("--trace", action="store_true")
    args = p.parse_args()
    log = run(account(route="inverse" if args.inverse else "forward"))
    print(json.dumps(log, indent=2) if args.trace else prose(log))
