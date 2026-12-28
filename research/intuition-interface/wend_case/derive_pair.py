"""A. Give the old Term interpreter a sibling with different evidence rules."""
from dataclasses import replace
import json

from derive import Term, prose
from ground import require
from .subject import CELLS, Question, reading


def script(route="join"):
    return [
        ("problem", Term("goal")),
        ("names", Term("render")),
        ("one", Term("shared")),
        ("two", Term("independent")),
        ("together", Term(route, ("names", "one"))),
        ("apart", Term(route, ("names", "two"))),
        ("no", Term("exclude", ("together",))),
        ("yes", Term("exhibit", ("apart",))),
        ("reason", Term("require distinction", ("problem", "no", "yes"))),
        ("quick", Term("default", ("one",))),
        ("deep", Term("thorough", ("one",))),
        ("compare", Term("compare reports", ("quick", "deep", "no"))),
    ]


def cover(names, legal, route):
    left, right = names
    if route == "join":
        # Invert both inventories, keeping *all* producers of a spelling.
        def index(words):
            return {w: [i for i, word in enumerate(words) if word == w] for w in words}
        a, b = index(left), index(right)
        candidates = {(i, j) for w in a.keys() & b.keys() for i in a[w] for j in b[w]}
        hits = candidates & legal
        evidence = {"producers": [a, b], "candidates": sorted(candidates)}
    elif route == "substitute":
        checked = [(i, j, left[i], right[j]) for i, j in sorted(legal)]
        hits = {(i, j) for i, j, u, v in checked if u == v}
        evidence = {"substitutions": checked}
    else:
        raise ValueError("unknown producer")
    return sorted(hits), evidence


def run(terms, focus=Question()):
    # One immutable pair of expressions per script. A scope carries the pairing policy.
    done, steps = {}, []
    records = reading()
    for label, term in terms:
        require(type(label) is str and label.isidentifier() and label not in done, "binder")
        require(term.row is None and all(x in done for x in term.inputs), "prerequisite")
        inputs = [done[x] for x in term.inputs]
        signature = tuple(x["kind"] for x in inputs)
        rule = term.rule
        q, proof = None, {}
        match rule, signature:
            case "goal", ():
                kind, value = "goal", "decide possible equality"
                line = "Can both templates give the same name in one permitted comparison?"
            case "render", ():
                kind, value = "inventories", focus.inventories
                line = (f"For {', '.join(focus.values)}, the left gives {', '.join(value[0])}. "
                        f"The right gives {', '.join(value[1])}.")
            case ("shared" | "independent"), ():
                q = replace(focus, shared=rule == "shared")
                kind, value = "policy", sorted(q.legal)
                reason = ("the two slots share the name x" if len(value) == 2 else
                          "the names differ" if q.shared else "the bindings are independent")
                line = f"With shared={q.shared}, {reason}. We may compare {len(value)} pairs."
            case ("join" | "substitute"), ("inventories", "policy"):
                names, policy = inputs
                q = policy["scope"]
                hits, proof = cover(names["answer"], set(policy["answer"]), rule)
                kind, value = "cover", hits
                if rule == "join":
                    c = proof["candidates"]
                    pairs = ", ".join(f"({q.values[i]}, {q.values[j]})" for i, j in c) or "none"
                    line = (f"Pairing producers of identical names gives {pairs}. "
                            f"With shared={q.shared}, {len(hits)} of these pairs are allowed.")
                else:
                    pairs = ", ".join(f"{u} versus {v}" for _, _, u, v in proof["substitutions"])
                    line = f"With shared={q.shared}, compare {pairs}. We get {len(hits)} matches."
            case "miss", ("cover",):
                q = inputs[0]["scope"]
                misses = sorted(q.legal.difference(inputs[0]["answer"]))
                require(misses, "every permitted pair matches")
                i, j = misses[0]
                left, right = q.inventories
                kind, value = "miss", (i, j)
                line = (f"With shared={q.shared}, {q.values[i]} on the left and "
                        f"{q.values[j]} on the right give {left[i]} and {right[j]}.")
            case "exclude", ("cover",):
                q = inputs[0]["scope"]
                require(not inputs[0]["answer"], "a legal witness survives")
                kind, value = "absence", False
                line = f"This covers every allowed pair. With shared={q.shared}, none match."
            case "exhibit", ("cover",):
                q = inputs[0]["scope"]
                hits = inputs[0]["answer"]
                require(hits, "no compatible pair")
                i, j = hits[0]
                kind, value = "witness", (i, j)
                line = (f"With shared={q.shared}, choose {q.values[i]} on the left and "
                        f"{q.values[j]} on the right. Both give {q.inventories[0][i]}.")
            case "require distinction", ("goal", "absence", "witness"):
                a, b = (x["scope"] for x in inputs[1:])
                require(a.shared and replace(a, shared=False) == b, "must change sharing alone")
                kind, value = "conditional", [a.key, b.key]
                line = ("The two lists stayed fixed and the answer changed. To decide this "
                        "question across both settings we need a distinction the lists omit.")
            case ("default" | "thorough"), ("policy",):
                q = inputs[0]["scope"]
                kind, value = "report", records[q.key][rule]
                line = f"Wend ({rule}, shared={q.shared}) reports {value['same']}."
            case "compare reports", ("report", "report", "absence"):
                a, b, exclusion = inputs
                q = exclusion["scope"]
                require(q == a["scope"] == b["scope"] and
                        (a["rule"], b["rule"]) == ("default", "thorough"), "report scopes")
                kind, value = "contrast", a["answer"]["same"] != b["answer"]["same"]
                line = ("Only the report changed." if value else "The report stayed the same.")
                line += " The exclusion here follows from checking the permitted pairs."
            case _:
                raise ValueError(f"unlicensed rule or premise kinds {rule} {signature}")
        done[label] = dict(kind=kind, scope=q, rule=rule, answer=value)
        steps.append(dict(done[label], id=label, scope=q.key if q else None,
                          uses=term.inputs, witness=proof, prose=line))
    return dict(form=focus.form, link=focus.link, values=focus.values, steps=steps)


if __name__ == "__main__":
    import argparse
    p = argparse.ArgumentParser()
    p.add_argument("--route", choices=("join", "substitute"), default="join")
    p.add_argument("--short", action="store_true")
    p.add_argument("--trace", action="store_true")
    args = p.parse_args()
    log = run(script(args.route), Question("short" if args.short else "cross"))
    print(json.dumps(log, indent=2) if args.trace else prose(log))
