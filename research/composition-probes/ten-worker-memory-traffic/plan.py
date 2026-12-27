"""The registered grid of bench-ten-worker-memory-traffic-i9: one definition, read by the runner and
the scorer, so that a cell the protocol promises cannot be left out of either.

A cell is (phase, group, build, corpus, threads). `rounds` is how many paired rounds it gets, `every`
how often: a cell with every=2 runs in each second round of the interleaved time phase.
"""

BASE_PIN = "a60552acc7deef25c68515f50932acc87cb3634f"  # master after the 0.5.38 release, with #4027
RELEASE_PIN = "d89d109f5d5f2458df3f8b4fb45db764ed0a9d83"  # the tag v0.5.38 itself
PAIR = ("base", "A2")
SETTLE_S = 2.0
PRESPIN_MS = 100
TIME_ROUNDS = 96
WARM_ROUNDS = 1

# corpus: (decoded bytes, the 64-bit checksum of them that tm_probe.rs takes)
CORPORA = {
    "x4": (838_800_784, "d5cc8377f4962d85"),
    "x1": (209_700_196, "38e3c98a3b10adaa"),
    "distinct": (2_671_200_000, "2a10661524dd5a48"),
    "text": (55_563_809, "63173e79debcba04"),
    "random": (32_000_000, "65c84b44c938296c"),
    "records": (38_400_000, "a741fede072f0b1e"),
    "runs": (40_000_041, "a327f45b255193ca"),
    "pattern": (78_400_000, "2e0da7c4ee9eb525"),
}
WIKIDATA = ("x4", "x1", "distinct")

# The time phase: one interleaved loop, uninstrumented.
#        build      corpus     threads arms    every
TIME = [
    ("default", "x4", 10, PAIR, 1),
    ("jcc32", "x4", 10, PAIR, 1),
    ("default", "text", 10, PAIR, 1),
    ("default", "x1", 10, PAIR, 2),
    ("default", "random", 10, PAIR, 2),
    ("default", "records", 10, PAIR, 2),
    ("default", "runs", 10, PAIR, 2),
    ("default", "pattern", 10, PAIR, 2),
    ("default", "distinct", 10, PAIR, 4),
    ("default", "x4", 8, ("base",), 8),  # diagnostic
]

# The memory-controller phase, machine-wide. The third arm is the release tag.
IMC_ARMS = ("base", "A2", "v0.5.38")
IMC_ROUNDS = 24
IMC_8T_ROUNDS = 6  # base alone, diagnostic
COUNT_ROUNDS = 6  # each core-counter group, diagnostic
COUNT_GROUPS = ("priv", "rfo", "llc", "stall")


def time_rounds(every):
    return len(range(0, TIME_ROUNDS, every))


def order(arms, i):
    """Alternates a pair; rotates, then reverses, three arms."""
    a = list(arms)
    k = i % len(a)
    a = a[k:] + a[:k]
    return a[::-1] if len(a) > 2 and (i // len(a)) % 2 else a


def grid():
    """{(phase, group, build, corpus, threads): (arms, registered rounds)}, warm-up left out."""
    g = {("time", None, b, c, t): (arms, time_rounds(ev)) for b, c, t, arms, ev in TIME}
    g[("imc", None, "default", "x4", 10)] = (IMC_ARMS, IMC_ROUNDS)
    g[("imc", None, "default", "x4", 8)] = (("base",), IMC_8T_ROUNDS)
    for name in COUNT_GROUPS:
        g[("count", name, "default", "x4", 10)] = (PAIR, COUNT_ROUNDS)
    return g


def verifications():
    """Every (build, arm, corpus) whose whole output must be hashed before anything is timed."""
    v = {(b, a, c) for b, c, _, arms, _ in TIME for a in arms}
    return sorted(v | {("default", a, "x4") for a in IMC_ARMS})
