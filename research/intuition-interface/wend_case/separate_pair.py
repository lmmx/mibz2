"""B. Exact teaching sets for policies that predict which bindings may coexist."""
from itertools import product
import json

from factor import factor
from .subject import ALL, DIAGONAL, LINKS, MIRRORS, POOL

SETTINGS = tuple(product(LINKS, (True, False)))
CHANNELS = ("inventories", "possible", "matches", "permissions")


def tied(link, shared):
    return shared and link != "renamed"


def policy(test):
    return tuple(DIAGONAL if test(k, s) else ALL for k, s in SETTINGS)


NAMED = {
    "name in shared mode": policy(tied),
    "always independent": policy(lambda k, s: False),
    "always tied": policy(lambda k, s: True),
    "only the same object": policy(lambda k, s: s and k == "reuse"),
    "name in either mode": policy(lambda k, s: k != "renamed"),
    "tie even after renaming": policy(lambda k, s: s),
    "independent means unequal": tuple(
        DIAGONAL if tied(k, s) else ALL - DIAGONAL for k, s in SETTINGS),
}
# Six contexts, each with two independent permission bits. Equal values stay legal.
MASKS = (DIAGONAL, DIAGONAL | {(1, 0)}, DIAGONAL | {(0, 1)}, ALL)
TABLES = tuple(product(MASKS, repeat=len(SETTINGS)))


def view(q, allowed, channel):
    if channel == "inventories":
        return q.inventories
    if channel == "possible":
        return bool(q.equal & allowed)
    if channel == "matches":
        return q.equal & allowed
    if channel == "permissions":
        return allowed
    raise ValueError(channel)


def survivors(questions, channel, policies):
    """One bit per policy. An observation intersects the current version space."""
    wanted = tuple(view(q, q.legal, channel) for q in questions)
    by_setting = {}
    for q, answer in zip(questions, wanted):
        i = SETTINGS.index((q.link, q.shared))
        masks = frozenset(p[i] for p in policies)
        allowed = frozenset(m for m in masks if view(q, m, channel) == answer)
        key = i, allowed
        if key not in by_setting:
            by_setting[key] = sum(1 << j for j, p in enumerate(policies) if p[i] in allowed)
        yield by_setting[key]


def search(questions, channel, family):
    policies = tuple(NAMED.values()) if family == "named" else TABLES
    masks = tuple(survivors(questions, channel, policies))
    final = (1 << len(policies)) - 1
    for mask in masks:
        final &= mask
    result = dict(survivors=final.bit_count(), minimum=None, lesson=None)
    if family == "named":
        result["remaining"] = [n for j, n in enumerate(NAMED) if final & (1 << j)]
    if final.bit_count() != 1:
        return result
    # Shortest prefix for each reachable set dominates longer prefixes with
    # that same set. Keep one minimum, including when many orders tie.
    best = {(1 << len(policies)) - 1: ()}
    for q, mask in zip(questions, masks):
        for prior, prefix in list(best.items()):
            now = prior & mask
            if now not in best or len(prefix) + 1 < len(best[now]):
                best[now] = prefix + (q.key,)
    result.update(minimum=len(best[final]), lesson=best[final])
    return result


def report():
    results = {}
    for trial, questions in (("original", POOL), ("reflected added", POOL + MIRRORS)):
        results[trial] = {family: {c: search(questions, c, family) for c in CHANNELS}
                          for family in ("named", "tables")}
    _, pair = factor(POOL, lambda q: q.inventories, lambda q: bool(q.hits))
    results["no inventory-only decision"] = [q.key for q in pair]
    return results


if __name__ == "__main__":
    print(json.dumps(report(), indent=2))
