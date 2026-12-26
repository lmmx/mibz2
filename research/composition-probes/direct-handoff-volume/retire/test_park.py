#!/usr/bin/env python3
"""Synthetic parker pairs and negative checks without a decoder or trace file."""

from dataclasses import replace

from park import JOIN, PARKED, WAIT, WAKE, classify, match
from reader import Event


def main():
    """Test positive and raced returns, address reuse, contradictions, and unrelated futexes."""
    passed = []

    def reject(label, fn, *args):
        try:
            fn(*args)
        except AssertionError:
            passed.append(label)
        else:
            raise ValueError(label)

    w = Event(1, 10, 2, "futex", f"0xa, {WAIT}, {PARKED}, NULL, FUTEX_BITSET_MATCH_ANY", "0")
    k = Event(6, 7, 1, "futex", f"0xa, {WAKE}, 1", "1")
    a = Event(3, 4, 1, "mmap", "", "0x20")
    b = Event(23, 24, 1, "mremap", "", "0x20")
    z = replace(k, result="0")
    race = replace(w, result="-1 EAGAIN (Resource temporarily unavailable)")
    assert match([w, k]) == ([(w, k)], [], [])
    assert match([race, z]) == ([], [race], [z])
    ok = replace(w, first=12, last=14)
    more = replace(k, first=13, last=13)
    assert match([w, k, ok, more]) == ([(w, k), (ok, more)], [], [])
    another = replace(w, args=w.args.replace(PARKED, "2"))
    assert match([another, z]) == ([], [], [])
    reject("missing", match, [w])
    reject("zero", match, [w, z])
    reject("positive_without_wait", match, [race, k])
    reject("twice", match, [w, k, k])
    reject("two_waiters", match, [w, replace(w, tid=3), k])
    reject("unrelated", match, [w, replace(k, args=k.args.replace("0xa", "0xb"))])
    reject("self", match, [w, replace(k, tid=2)])
    reject("too_early", match, [w, replace(k, first=0, last=0)])
    reject("too_late", match, [w, more])
    reject("reused_address", match, [w, k, another])
    reject("interrupted", match, [replace(w, result="-1 EINTR"), k])
    reject("unknown_wake", match, [w, replace(k, args=k.args.replace(", 1", ", 2"))])

    def distinguish(*evs):
        return classify([*evs, a, b], 1, {2}, {2}, a, b)

    join = replace(w, tid=1, last=2, args=f"0x1, {JOIN}, 2, NULL, FUTEX_BITSET_MATCH_ANY")
    assert distinguish(join)["joined"] == 1
    assert distinguish(w, k)["begun_before"] == 1
    assert distinguish(ok, more)["begun_after"] == 1
    assert distinguish(replace(w, first=3), k)["begun_during"] == 1
    report = replace(w, tid=1, last=2)
    tell = replace(k, tid=2, first=1, last=2)
    assert distinguish(report, tell)["reports"] == 1
    reporting = distinguish(replace(report, result=race.result), replace(tell, result="0"))
    assert reporting["report_race"] == reporting["same_phase_zero"] == 1
    replying = distinguish(replace(ok, result=race.result), replace(more, result="0"))
    assert replying["worker_race"] == replying["same_phase_zero"] == 1
    assert distinguish(race, z)["worker_race"] == 1 and distinguish(race, z)["same_phase_zero"] == 0
    assert distinguish(replace(race, tid=1))["ambiguous_race"] == 1
    assert distinguish(replace(race, tid=1, first=8))["completion_race"] == 1
    assert distinguish(replace(ok, tid=1), replace(more, tid=2))["completion"] == 1
    reject("unknown_caller", distinguish, w, replace(k, tid=3))
    reject("unknown_worker", distinguish, replace(w, tid=3), k)
    reject("before_mapping", distinguish, w, replace(k, first=2, last=2))
    reject("after_shrink", distinguish, replace(w, last=25), k)
    reject("twice_delivered", distinguish, w, k, ok, more)
    reject("late_join", distinguish, replace(join, first=6, last=7))
    reject("wrong_join", distinguish, replace(join, args=join.args.replace(", 2,", ", 3,")))
    reject("spans_reservation", distinguish, replace(w, tid=1), replace(k, tid=2))
    print("rejected", len(passed), *passed)
    print("verified enrolled race repeated unrelated join before after during report completion")


if __name__ == "__main__":
    assert __debug__
    main()
