"""F31. Competing ways to certify one replacement. No decoder changes."""

from __future__ import annotations

from collections import Counter
from dataclasses import dataclass


@dataclass(frozen=True)
class Rule:
    key: str
    strategy: str
    proof: str
    note: str
    gate: str = "all"
    size: int = 0

    @property
    def physical(self):
        return self.strategy != "seed"

    @property
    def skip(self):
        return self.strategy not in ("seed", "buffer")


def rules():
    options = [
        Rule(
            "Next",
            "following",
            "one",
            "After finishing a singleton, consume matching singleton commands",
        ),
        Rule(
            "NextZero",
            "following",
            "zero",
            "Use the computed length change to match a zero-count letter",
        ),
        Rule(
            "NextTape", "following", "zero", "Start a singleton run only for appended LONGs", "tape"
        ),
        Rule(
            "NextSeed",
            "following",
            "one",
            "Start a singleton run only when seed generation will revisit the result",
            "seed",
        ),
        Rule(
            "NextLocal",
            "following",
            "place",
            "Require a single interior count with the same position",
            "inside",
        ),
        Rule(
            "NextEmpty",
            "following",
            "zero",
            "Only coalesce deletions of count-only one-byte sources",
            "empty",
        ),
        Rule(
            "Prior",
            "previous",
            "one",
            "Hold the preceding singleton position, letter, old ID and length change",
        ),
        Rule("PriorZero", "previous", "zero", "Compare the incoming letter only for nonzero count"),
        Rule("PriorShort", "previous", "zero", "Save only previous short source keys", "inline"),
        Rule("PriorLong", "previous", "one", "Save only previous LONG source keys", "long"),
        Rule(
            "PriorBand",
            "previous",
            "one",
            "Require consecutive row numbers as well as matching operations",
            "row",
        ),
        Rule(
            "PriorDelete",
            "previous",
            "zero",
            "Carry only a key for edits which delete one count",
            "delete",
        ),
        Rule(
            "Ordered",
            "sequence",
            "list",
            "Compare the full earlier list including the next command boundary",
        ),
        Rule(
            "OrderedZero",
            "sequence",
            "normal",
            "Ignore each letter only after testing its corresponding source count",
        ),
        Rule(
            "OrderedWide", "sequence", "list", "Compare lists only on a prior large result", "seed"
        ),
        Rule(
            "OrderedLocal",
            "sequence",
            "positions",
            "Prove each interior position on the same original",
            "inside",
        ),
        Rule(
            "OrderedLong",
            "sequence",
            "normal",
            "Compare normalized lists only on a prior LONG result",
            "tape",
        ),
        Rule("Pairs", "sequence", "list", "Allow exactly one or two positions per list", "two"),
        Rule(
            "OneElseFull",
            "hybrid",
            "hybrid",
            "Try a singleton zero test, then exact ordered multi-hit comparison",
        ),
        Rule(
            "InteriorElseZero",
            "hybrid",
            "split",
            "Use ordered interior positions or an incoming singleton zero test",
        ),
        Rule(
            "SeedElseOne",
            "hybrid",
            "typed",
            "Try complete lists for large edits, exact singleton for smaller edits",
        ),
        Rule(
            "LongElseOne",
            "hybrid",
            "wide",
            "Use complete lists after a LONG and a zero test for shorter replacements",
        ),
        Rule(
            "TagNext", "marks", "one", "Store an equality flag for the next singleton in a prepass"
        ),
        Rule("TagRun", "marks", "normal", "Precompute a normalized run length for each leader"),
        Rule(
            "TagInner",
            "marks",
            "positions",
            "Mark equal position runs for interior commands",
            "inside",
        ),
        Rule("TagZero", "marks", "zero", "Precompute normalized singleton command ranges"),
        Rule(
            "EqualBytes",
            "buffer",
            "bytes",
            "Compare the previous output to edit_buf before the slot append",
        ),
        Rule(
            "EqualTape",
            "buffer",
            "bytes",
            "Limit exact buffered equality to previous LONGs",
            "tape",
        ),
        Rule(
            "EqualWide",
            "buffer",
            "bytes",
            "Compare buffered replacements that need CRC seeds",
            "seed",
        ),
        Rule(
            "EqualSmall",
            "buffer",
            "bytes",
            "Compare only fixed short slots, masking unused bytes",
            "short",
        ),
        Rule(
            "EqualSource", "buffer", "source", "Require the same source in addition to actual bytes"
        ),
        Rule(
            "SeedSame",
            "seed",
            "bytes",
            "Test adjacent wide payloads in preparation, copy the previous seed",
            "seed",
        ),
        Rule(
            "SeedSource",
            "seed",
            "source",
            "Carry a source tag to preparation, still check payload",
            "seed",
        ),
        Rule(
            "SeedLatest",
            "seed",
            "bytes",
            "Remember just the last seedable edit across intervening commands",
            "seed",
            1,
        ),
        Rule("ById", "directory", "one", "Keep the latest singleton and result per actual raw ID"),
        Rule("ByIdZero", "directory", "zero", "Keep the latest singleton and its zero flag per ID"),
        Rule(
            "ByPosition",
            "directory",
            "one",
            "Cache the last four singleton positions and verify ID and letter",
            size=4,
        ),
        Rule(
            "ByLetter",
            "directory",
            "one",
            "Use the incoming byte as a direct cache key, confirm ID and position",
            size=256,
        ),
        Rule(
            "ByFirst",
            "directory",
            "normal",
            "Index an ordered-list cache by its first position, check every step",
            size=32,
        ),
        Rule(
            "LastTwo",
            "recent",
            "zero",
            "Keep the last two proven singleton transformations",
            size=2,
        ),
        Rule(
            "LastFour", "recent", "one", "Check four recent singleton instructions in order", size=4
        ),
        Rule(
            "LastWide",
            "recent",
            "list",
            "Retain the latest complete list only on a large result",
            "seed",
            1,
        ),
    ]
    assert len({v.key for v in options}) == len(options)
    return options


def allowed(rule, x):
    g = rule.gate
    if g in ("all", "row"):
        return True
    if g == "long":
        return x["w"] > 16
    if g == "inline":
        return x["w"] <= 16
    if g == "tape":
        return x["n"] > 16
    if g == "seed":
        return x["n"] > 128
    if g == "short":
        return x["n"] <= 16
    if g == "inside":
        return x["j"] >= 4
    if g == "empty":
        return x["n"] == 0
    if g == "delete":
        return x["n"] + 1 == x["w"]
    if g == "two":
        return x["grouped"] <= 2
    raise ValueError(g)


def proof(rule, x):
    f = rule.proof
    if f == "hybrid":
        return "zero" if x["grouped"] == 1 else "list"
    if f == "split":
        return "positions" if x["j"] >= 4 else "zero"
    if f == "typed":
        return "list" if x["n"] > 128 else "one"
    if f == "wide":
        return "list" if x["n"] > 16 else "zero"
    return f


SINGLE = ("one", "zero", "place")


def leader(rule, x):
    return allowed(rule, x) and (proof(rule, x) not in SINGLE or x["grouped"] == 1)


def equal(rule, x, y, q):
    """Compare actual observable keys. No candidate may consult final equality as an oracle."""
    q["tries"] += 1
    p = proof(rule, x)
    if p == "source" and x["old"] != y["old"]:
        return False
    if p in ("bytes", "source"):
        if x["n"] != y["n"]:
            return False
        q["compared"] += y["n"]
        q["memcmp"] += int(y["n"] != 0)
        return x["value"] == y["value"]
    if p in SINGLE:
        q["simple"] += 1
    else:
        q["lists"] += 1
    if x["old"] != y["old"]:
        return False
    if rule.gate == "row" and x["row"] + 1 != y["row"]:
        return False
    if p in SINGLE:
        assert x["grouped"] == 1
        if x["j"] != y["j"]:
            return False
        q["letter"] += 1
        if p == "one" and x["letter"] != y["letter"]:
            return False
        if p == "zero":
            q["zero_checks"] += 1
            if x["letter"] != y["letter"] and x["v"]:
                return False
        if p == "place":
            assert x["j"] >= 4 and x["letter"] == y["letter"]
        q["end_check"] += 1
        return y["grouped"] == 1
    assert p in ("normal", "positions", "list")
    for a, b in zip(x["operations"], y["operations"]):
        q["compares"] += 1
        if a[0] != b[0]:
            return False
        assert a[2] == b[2]
        if p == "positions":
            assert x["j"] >= 4 and a[1] == b[1]
        elif p == "normal":
            q["norm"] += 1
            if a[1] != b[1] and a[2] != 0:
                return False
        elif a[1] != b[1]:
            return False
    q["end_check"] += 1
    return x["grouped"] == y["grouped"]


def index(rule, x):
    if not rule.size:
        return x["old"]
    if rule.key == "ByLetter":
        return x["letter"]
    return x["j"] % rule.size


def assign(rule, t):
    """Return the physical origin per row in edit order and all tests and misses."""
    a = t["edits"]
    q = Counter()
    records = []
    table = {}
    recent = []
    sizes = rule.strategy
    last = None
    run = 0
    if sizes == "seed" and not t["active"]:
        return list(range(len(a))), q
    for i, y in enumerate(a):
        selected = None
        if sizes == "directory":
            idx = index(rule, y)
            candidates = [table[idx]] if idx in table else []
            q["table_read"] += 1
        elif sizes == "recent" or (sizes == "seed" and rule.size):
            candidates = recent
        elif i and leader(rule, a[i - 1]):
            candidates = [i - 1]
        else:
            candidates = []
        for j in candidates:
            x = a[j]
            assert leader(rule, x)
            if equal(rule, x, y, q):
                # Equality of output is an assertion, never the proof
                # for a speculative shortcut before the edit is applied.
                assert x["value"] == y["value"]
                if rule.skip:
                    assert y["old"] == x["old"] and y["adjusted"] == x["adjusted"]
                selected = records[j]
                break
        yes = selected is not None
        q["taken"] += int(yes)
        q["transitions"] += int(last is not None and last != yes)
        q["run_start"] += int(yes and not last)
        run = run + 1 if yes else 0
        q["run_advance"] += int(yes and run > 1)
        last = yes
        records.append(selected if yes else i)
        if leader(rule, y):
            q["leaders"] += 1
            if sizes == "directory":
                table[idx] = i
                q["table_write"] += 1
            if sizes == "recent" or (sizes == "seed" and rule.size):
                recent = [i, *recent[: rule.size - 1]]
                q["remember"] += 1
    assert all(v <= i and records[v] == v for i, v in enumerate(records))
    assert q["run_start"] + q["run_advance"] == q["taken"]
    q["fail"] += q["tries"] - q["taken"]
    q["minority"] += min(q["taken"], len(a) - q["taken"])
    q["test_misses"] += min(q["taken"], q["fail"])
    q["activity"] += min(q["leaders"], len(a) - q["leaders"])
    q["out_of_line"] += sum(e["grouped"] > 1 for e in a)
    return records, q
