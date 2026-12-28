"""Experiment B. A lesson restricts a family of possible answers to future questions."""
from dataclasses import dataclass
from itertools import combinations
import json

from ground import Hop, film, require, show

TABLES = {name: film(name) for name in ("mini", "loop")}
QUESTIONS = tuple((name, x) for name, t in TABLES.items() for x in sorted(t.keep))
CHANNELS = ("length", "word", "future:9", "future:10", "entry")


def predictions(q):
    name, x = q
    t = TABLES[name]
    a = t.entry(x)
    path = t.walk(x, len(t.last))
    turn = path.index(x, 1)
    alt = next((i for i in range(1, turn) if path[i] in t.keep), None)

    def after(i):
        return Hop(x, t.spell(path[:i+1]), path[i])

    return {
        "first": a,
        "test before moving": after(0),
        "one ordinary step": after(1),
        "back to the start": after(turn),
        "different retained row": after(alt) if alt is not None else None,
        "include landing byte": Hop(x, a.word + t.spell(t.walk(a.end, 1)), a.end),
        "no one-byte words": after(len(a.word) + len(t.entry(a.end).word))
                             if len(a.word) == 1 else a,
        "reverse the word": Hop(x, a.word[::-1], a.end),
        "same bytes, stay put": Hop(x, a.word, x),
    }


def view(t, a, channel):
    if a is None:
        return None  # the proposed stopping rule never returns
    if channel == "length":
        return len(a.word)
    if channel == "word":
        return a.word
    if channel == "entry":
        return a.word, a.end
    require(channel.startswith("future:"), "unknown observation")
    n = int(channel.split(":")[1])
    return a.word, t.spell(t.walk(a.end, n))


@dataclass(frozen=True)
class Belief:
    # A conjunction of observations. Domains are scoped by (table, emitted bytes).
    rivals: frozenset
    domains: tuple = ()

    def observe(self, q, channel):
        require(q in QUESTIONS, "unknown question")
        t = TABLES[q[0]]
        proposed = predictions(q)
        a = proposed["first"]
        obs = view(t, a, channel)
        remaining = frozenset(r for r in self.rivals if view(t, proposed[r], channel) == obs)
        # A whole class of alternatives gets the bytes right, then predicts f(table, word).
        # The allowed destinations for each key must satisfy ALL its observations.
        key = (q[0], a.word)
        domains = dict(self.domains)
        allowed = frozenset(y for y in t.keep if view(t, Hop(a.start, a.word, y), channel) == obs)
        domains[key] = domains.get(key, t.keep) & allowed
        return Belief(remaining, tuple(sorted(domains.items())))

    @property
    def unresolved(self):
        names = self.rivals - {"first"}
        if all(domain for key, domain in self.domains):
            names = names | {"address from word"}
        return sorted(names)

    def record(self):
        return dict(unresolved=self.unresolved,
                    possible_addresses=[dict(scope=n, word=list(w), rows=sorted(d))
                                        for (n, w), d in self.domains])


START = Belief(frozenset(predictions(QUESTIONS[0])))


def teach(qs, channel):
    state = START
    for q in qs:
        state = state.observe(q, channel)
    return state


def minimum(channel):
    """Exhaust all subsets by cardinality. No greedy tie-break or uniqueness assumption."""
    residual = teach(QUESTIONS, channel).unresolved
    if residual:
        return dict(channel=channel, unresolved=residual, shortest=None, lessons=[])
    for k in range(1, len(QUESTIONS) + 1):
        solutions = [s for s in combinations(QUESTIONS, k) if not teach(s, channel).unresolved]
        if solutions:
            return dict(channel=channel, unresolved=[], shortest=k, lessons=solutions)


def trail(qs, channel):
    state = START
    result = []
    for q in qs:
        updated = state.observe(q, channel)
        result.append(dict(question=q, channel=channel,
                           ruled_out=sorted(set(state.unresolved) - set(updated.unresolved)),
                           **updated.record()))
        state = updated
    return result


def worksheet(qs):
    """An entry-channel teaching set. Use the same questions to test the other channels."""
    prompts, key = [], []
    for scope, x in qs:
        t = TABLES[scope]
        p = t.walk(x, len(t.last))
        first = p.index(x, 1)
        prompts.append(f"{scope}, retain {sorted(t.keep)}. Start at {x}.\n"
                       f"  One circuit  {' → '.join(map(str, p[:first+1]))}\n"
                       f"  Departure bytes  {show(t.spell(p[:first+1]))}\n"
                       "  What is the first-return word? Where do you resume?")
        a = t.entry(x)
        key.append(f"{scope} from {x} writes {show(a.word)}, then resumes at {a.end}.")
    return "\n\n".join(prompts), "\n".join(key)


if __name__ == "__main__":
    print(json.dumps([minimum(c) for c in CHANNELS], indent=2))
