"""Count added occupied payload from F13, without using allocators or clocks."""

import json
from statistics import median

import assemble  # noqa: F401  Adds the overlay parent to the module path.
from control import rows
from direct import check_name
from group_work import table
from lab import HOME, digest

SLOTS = 17 * 512
CELL = 4
INLINE = 16
HEAD = 128
PAD = HEAD - 17
PACKED = SLOTS * CELL + INLINE
ACTIONS = ((32768 - 1) // 129 + 256) * 8
STOP = 65535
FRONT = HEAD + 2
PLANS = 40
WORKERS = 10
BUFFERS = PLANS + WORKERS


def per_program(a, r):
    assert a["open"] == r["open"] and a["crc"] == r["crc"]
    if not a["open"]:
        return None
    sparse = a["direct_seal"] and not (a.get("late_dense") or a.get("retry"))
    growth = (SLOTS - 256 - a["direct_short"]) if sparse else 0
    suffix = a["made_heads"] + a["unused_heads"]
    if a["emit"]:
        assert sparse and a["certified"]
        # The suffix contains old LONGs and all appended edit entries.
        assert SLOTS + suffix == a["raw_words"] + growth + r["edit_words"]
        assert a["unused_heads"] == a["returned"]
        assert a["edited"] == r["edit_words"]
    assert 0 <= growth <= SLOTS - 256 and 0 <= suffix <= STOP - SLOTS
    d = growth * (INLINE + 1)
    p = a["direct_seal"] * PACKED
    h = suffix * FRONT
    pad = a["emit"] * PAD
    return dict(
        i=a["i"],
        number=a["open"],
        eligible=a["emit"],
        extra_dictionary=d,
        packed=p,
        heads=h,
        pad=pad,
        program=d + p + h + pad,
    )


def summary(arm):
    path = HOME / check_name(arm, "aot", "D") / "wikidata.tsv"
    ref = rows()
    actual = table(path)
    assert len(actual) == len(ref)
    data = [v for a, r in zip(actual, ref) if (v := per_program(a, r))]
    active = [v for v in data if v["eligible"]]
    peak = {
        k: max(r[k] for r in data)
        for k in ("program", "packed", "heads", "extra_dictionary", "pad")
    }
    # Head vectors only belong to programs. Slots and packed views can
    # also be kept by each planning decoder. Maxima may never coincide.
    program = peak["extra_dictionary"] + peak["packed"] + peak["heads"] + peak["pad"]
    scratch = peak["extra_dictionary"] + peak["packed"] + peak["pad"]
    pool = BUFFERS * program + WORKERS * (scratch + ACTIONS)
    d = (SLOTS - 256) * (INLINE + 1)
    heads = (STOP - SLOTS) * FRONT
    unshared = (INLINE + 1 + 2 + 2) * STOP
    return dict(
        trial=arm,
        digest=digest(path),
        blocks=len(actual),
        programs=len(data),
        active=len(active),
        median_active=median(r["program"] for r in active),
        peak=peak,
        peak_program=max(active, key=lambda r: r["program"]),
        max_queue=PLANS,
        finish=WORKERS,
        decoders=WORKERS,
        marks_per_finish=ACTIONS,
        sum_of_independent_peaks=program,
        bounded_pool_payload=pool,
        worst_requested_extra_program=d + PACKED + PAD + heads,
        worst_requested_cold_per_decoder=unshared,
        worst_requested_heads=heads,
        worst_requested_prefix=d,
        retained_capacity_included=False,
    )


if __name__ == "__main__":
    print(json.dumps(summary("FIUW8"), indent=2, sort_keys=True))
