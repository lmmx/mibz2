"""The registered grid of bench-frame-pool-i9: one definition, read by the runner and the scorer, so
that a cell the protocol promises cannot be left out of either (REGISTRATION.md)."""

BASE_PIN = "b1ae85b5fc506e857441ca9871f6a59bf9b482ae"  # master with #4111's strip constructor (H81)
ARMS = ("base", "lazy-pages", "frames")
LAYOUTS = ("default", "jcc32")
THREADS = 10
PRESPIN_MS = 100

# file: (decoded bytes, ab's 64-bit hash of them, timed rounds in each layout)
FILES = {
    "x4": (838_800_784, "0bb184f44d120804", 129),
    "x1": (209_700_196, "a8830caee5c511a6", 48),
    "h06": (122_400_000, "8016454411cca984", 48),
    "text": (7_937_675, "fc777964fd9417b8", 24),
    "random": (2_000_000, "bb2c86aa2b3fdab2", 24),
    "records": (2_400_000, "077c6c54f38afda7", 24),
    "runs": (2_500_444, "2327458fba6bc7db", 24),
    "pattern": (4_900_000, "ef99ff17b498f7af", 24),
    "onebyte": (5_000_000, "1aa4610b00f53f56", 24),
}
WIKIDATA_GUARDS = ("x1", "h06")
OTHER_GUARDS = ("text", "random", "records", "runs", "pattern", "onebyte")
ROUNDS = FILES["x4"][2]
WARM_ROUNDS = 1

# The gate: x4, default layout, memory controller and page faults, before anything is timed.
GATE_ROUNDS = 12
GATE_SETTLE_S = 2.0
GATE_READS_MB = -90.0
GATE_FAULTS = -3300.0

# The forecast, copied from PROPOSAL.md: (point, low, high) of an arm less base, on x4 but for x1's.
FORECAST = {
    "x4 reads MB": {"frames": (-250,-330,-160), "lazy-pages": (70,20,130)},
    "x4 writes MB": {"frames": (-350,-460,-230)},
    "x4 faults": {"frames": (-5000,-5600,-4100), "lazy-pages": (-4700,-5300,-3800)},
    "x4 ms": {"frames": (-9,-12,-5), "lazy-pages": (-2.7,-4,-1)},
    "x1 ms": {"frames": (-3.2,-5,-1)},
    "records ms": {"frames": (0.15,-0.15,0.45)},
    "onebyte ms": {"frames": (0.06,-0.05,0.17)},
}


def order(arms, i):
    """The six orders of three arms. Each three in a row put every arm in every place once."""
    k = i % len(arms)
    a = [*arms[k:], *arms[:k]]
    return a[::-1] if (i // len(arms)) % 2 else a


def layouts(i):
    """The layout that goes first changes after each six visits, so it is not tied to an order."""
    return LAYOUTS[::-1] if (i // 6) % 2 else LAYOUTS


def visits():
    """The time phase in run order: (round, file, layout, arm). A file with fewer rounds than x4
    has them spread evenly over the phase, and its orders follow its own visits, not the round."""
    seen = dict.fromkeys(FILES, 0)
    for r in range(ROUNDS):
        for i, (f, (_, _, n)) in enumerate(FILES.items()):
            if (r + 1) * n // ROUNDS == r * n // ROUNDS:
                continue
            k = seen[f] + i
            for layout in layouts(k):
                for arm in order(ARMS, k):
                    yield seen[f], f, layout, arm
            seen[f] += 1


def checks():
    """Every (layout, arm, file) decoded and hashed, on both entry points, before the gate."""
    return [(x, a, f) for x in LAYOUTS for a in ARMS for f in FILES]
