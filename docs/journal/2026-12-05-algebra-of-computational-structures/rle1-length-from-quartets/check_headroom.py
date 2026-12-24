"""Finite checks of the unordered headroom bound and a guarded forward RLE1 writer.

The bound concerns exact token stores after fully reading the current token.
A SIMD implementation with speculative wide stores would need a separate proof.
Use Python 3.10+ without -O. No dependencies, external data or timings.
"""

from itertools import combinations_with_replacement, permutations, product
import json


def summary(changes):
    total = peak = 0
    for change in changes:
        total += change
        peak = max(peak, total)
    return total, peak


def unordered_bound(components):
    positive = 0
    extra = 0
    for total, peak in components:
        positive += max(0, total)
        extra = max(extra, peak - max(0, total))
    return positive + extra


def check_minimax():
    # Corrections -1, 0 and 2 are counts 0, 1 and 3. Mixed-sign components
    # include positive interior peaks followed by negative corrections.
    patterns = [()]
    for length in (1, 2):
        patterns.extend(product((-1, 0, 2), repeat=length))
    groups = orders = mixed_groups = 0
    for size in range(5):
        for group in combinations_with_replacement(patterns, size):
            groups += 1
            mixed_groups += any(min(p, default=0) < 0 < max(p, default=0) for p in group)
            bound = unordered_bound(map(summary, group))
            maximum = 0
            for order in set(permutations(group)):
                orders += 1
                peak = summary(change for component in order for change in component)[1]
                assert peak <= bound
                maximum = max(maximum, peak)
            assert maximum == bound, (group, bound, maximum)
    return dict(multisets=groups, distinct_orders=orders, mixed_sign_multisets=mixed_groups)


def reference(data):
    """Scalar group parser returns the successful prefix even on a missing count."""
    out = bytearray()
    i = 0
    changes = []
    while i < len(data):
        c = data[i : i + 1]
        if data.startswith(c * 4, i):
            if i + 4 == len(data):
                return bytes(out), "RunUnfinished", changes
            x = data[i + 4]
            changes.append(x - 1)
            out.extend(c * (4 + x))
            i += 5
        else:
            out.extend(c)
            i += 1
    return bytes(out), None, changes


def guarded(data, hint, layout_limit=(1 << 32) - 1):
    """Materialise ordered output once, detaching only the still-unread suffix.

    source_end is fixed until a detach. Only a consumed run's (byte, count) or
    a consumed literal is buffered before the collision check. The assertion
    after each token verifies that *all* source bytes still needed equal input.
    Python integer arithmetic is exact. A native implementation must check
    hint+n, source/destination end arithmetic, byte extents and allocation
    against addressable limits before accessing any memory. An invalid hint
    declines the shared layout. It must not change the decoder's error result.
    """
    canary = 0xA5
    fallback = None
    copied = 0
    if hint == (1 << 32) - 1 or not 0 <= hint <= layout_limit - len(data):
        # Decline before arranging input. Ordinary separate-buffer decode.
        arena = bytearray()
        source = data
        pos = 0
        fallback = "invalid_hint"
    else:
        arena = bytearray([canary]) * hint + data
        source = arena
        pos = hint
    source_end = pos + len(data)
    dst = 0
    used = 0
    while pos < source_end:
        c = source[pos]
        is_run = (
            source_end - pos >= 4
            and source[pos + 1] == c
            and source[pos + 2] == c
            and source[pos + 3] == c
        )
        if is_run:
            if source_end - pos == 4:
                return bytes(arena[:dst]), "RunUnfinished", fallback, copied
            width = 4 + source[pos + 4]
            consumed = 5
        else:
            width = consumed = 1
        pos += consumed
        used += consumed
        end = dst + width

        # Current token is in registers. Nothing at [pos, source_end) has
        # been written yet. A prospective overlap triggers before any store.
        if source is arena and pos < source_end and end > pos:
            assert fallback is None and source[pos:source_end] == data[used:]
            source = bytes(arena[pos:source_end])
            copied = len(source)
            pos, source_end = 0, copied
            fallback = "unread_suffix"

        if end > len(arena):
            arena.extend(bytes([canary]) * (end - len(arena)))
        before = bytes(arena)
        arena[dst:end] = bytes([c]) * width
        assert arena[:dst] == before[:dst] and arena[end:] == before[end:]
        assert source[pos:source_end] == data[used:]
        dst = end
    return bytes(arena[:dst]), None, fallback, copied


def exercise(data, stats):
    expected, error, changes = reference(data)
    _, peak = summary(changes)
    # Singleton components are an order-free sufficient bound even if their
    # real grouping would allow a sharper one. Include too-low and surplus hints.
    bound = unordered_bound((v, max(0, v)) for v in changes)
    assert 0 <= peak <= bound
    stats["words"] += 1
    stats["unfinished_words"] += error is not None
    for hint in sorted({0, 1, max(0, peak - 1), peak, bound, bound + 1}):
        output, failure, fallback, copied = guarded(data, hint)
        assert (output, failure) == (expected, error), (data.hex(), hint)
        if hint >= peak:
            assert fallback is None and copied == 0
        if fallback is not None:
            assert fallback == "unread_suffix" and copied > 0 and hint < peak
            stats["underhint_detaches"] += 1
            if error:
                stats["detaches_before_error"] += 1
        stats["hint_trials"] += 1


def witnesses():
    word = b"AAAA\x00BBBB\x02"
    swap = word[5:] + word[:5]

    def bwt(data):
        starts = sorted(range(len(data)), key=lambda i: data[i:] + data[:i])
        return bytes(data[i - 1] for i in starts), starts.index(0)

    column, mark = bwt(word)
    other_column, other_mark = bwt(swap)
    assert column == other_column and mark != other_mark

    entries = []
    for data in (word, swap):
        out, err, corrections = reference(data)
        assert err is None
        _, peak = summary(corrections)
        bound = unordered_bound((d, max(0, d)) for d in corrections)
        assert guarded(data, bound) == (out, None, None, 0)
        entries.append(dict(length=len(out), corrections=corrections, H=peak, U=bound))
    assert [(e["length"], e["H"], e["U"]) for e in entries] == [(10, 0, 1), (10, 1, 1)]

    # The zero hint would clobber the first unread 'a'. Even in the malformed
    # case that follows the detach, the parser must return its scalar prefix.
    adversary = b"ZZZZ\xffabcqqqq"
    out, err, fallback, copied = guarded(adversary, 0)
    assert (out, err) == reference(adversary)[:2] == (b"Z" * 259 + b"abc", "RunUnfinished")
    assert fallback == "unread_suffix" and copied == 7
    # No unread byte remains on this final large token; the writer can grow.
    assert guarded(b"ZZZZ\xff", 0) == (b"Z" * 259, None, None, 0)
    invalid = (-1, (1 << 32) - 1, (1 << 32), 12)
    for hint in invalid:
        # Tiny layout limit exercises checked hint+n admission without allocating
        # a large arena. The ordinary fallback can still deliver larger output.
        assert guarded(adversary, hint, layout_limit=20) == (out, err, "invalid_hint", 0)
    return dict(
        column=column.hex(),
        marks=[mark, other_mark],
        rotations=entries,
        damaged_suffix_copy_bytes=copied,
        invalid_hint_trials=len(invalid),
    )


def compact_at_late_origin(slot, pad):
    """Model a run finder, then choose an output view of the original owned slot.

    Returns (status, view bounds, moved literal bytes). On decline or malformed
    input no byte in the slot has been modified. Only a successful block has a
    publishable view; a real worker still has to verify its computed block CRC.
    """
    runs = []
    src = pad
    growth = peak = 0
    while src < len(slot):
        byte = slot[src]
        if src + 3 < len(slot) and all(slot[src + k] == byte for k in (1, 2, 3)):
            if src + 4 == len(slot):
                return "RunUnfinished", None, 0
            count = slot[src + 4]
            runs.append((src, byte, count))
            growth += count - 1
            peak = max(peak, growth)
            src += 5
        else:
            src += 1
    if peak > pad:
        return "decline", None, 0

    start = dst = pad - peak
    src = pad
    moved = 0
    run = 0
    while src < len(slot):
        if run < len(runs) and runs[run][0] == src:
            _, byte, count = runs[run]
            run += 1
            src += 5
            end = dst + 4 + count
            assert end <= src <= len(slot)
            slot[dst:end] = bytes([byte]) * (4 + count)
            dst = end
        else:
            assert dst <= src
            if dst != src:
                slot[dst] = slot[src]
                moved += 1
            src += 1
            dst += 1
    assert dst - start == len(slot) - pad + growth
    return "ok", (start, dst), moved


def check_late_origin():
    pad = 256
    stats = dict(
        trials=0, valid_views=0, malformed=0, prewrite_declines=0, exact_cap=0, borrow_at_pad=0
    )

    def check(data):
        stats["trials"] += 1
        slot = bytearray([165]) * pad + data
        unchanged = bytes(slot)
        out, error, corrections = reference(data)
        _, peak = summary(corrections)
        status, bounds, moved = compact_at_late_origin(slot, pad)
        if error:
            assert (status, bounds, moved) == (error, None, 0)
            assert slot == unchanged
            stats["malformed"] += 1
            return
        if peak > pad:
            assert (status, bounds, moved) == ("decline", None, 0)
            assert slot == unchanged
            # The separate-buffer finish receives exactly the original bytes.
            assert guarded(bytes(slot[pad:]), (1 << 32) - 1)[:2] == (out, None)
            stats["prewrite_declines"] += 1
            return

        assert status == "ok" and bounds == (pad - peak, pad - peak + len(out))
        start, end = bounds
        assert bytes(memoryview(slot)[start:end]) == out
        assert slot[:start] == unchanged[:start] and slot[end:] == unchanged[end:]

        # A translation of the entire memory layout puts the source at H and
        # the result at 0. Equal-address literals remain equal-address literals.
        eager = bytearray(peak) + data
        assert compact_at_late_origin(eager, peak) == ("ok", (0, len(out)), moved)
        assert eager[: len(out)] == out
        stats["valid_views"] += 1
        stats["exact_cap"] += peak == pad
        stats["borrow_at_pad"] += peak == 0

    for size in range(10):
        for word in product((0, 255), repeat=size):
            check(bytes(word))
    for counts in product((0, 1, 2, 3, 255), repeat=3):
        body = b"".join(
            bytes([letter]) * 4 + bytes([count]) for letter, count in zip(b"ABC", counts)
        )
        for prefix, suffix in ((b"xy", b"z"), (b"", b""), (b"a", b"zqqqq")):
            check(prefix + body + suffix)
    # Peak 254+2=256 exercises a view starting at byte 0. Two maxima exceed P.
    check(b"AAAA\xffBBBB\x03")
    check(b"AAAA\xffBBBB\xff")
    assert stats["exact_cap"] and stats["prewrite_declines"] and stats["malformed"]
    return stats


def main():
    if not __debug__:
        raise RuntimeError("Run without -O so the differential checks execute.")
    stats = dict(
        words=0, hint_trials=0, unfinished_words=0, underhint_detaches=0, detaches_before_error=0
    )
    for alphabet, max_size in (((0, 255), 10), ((0, 2, 255), 7)):
        for size in range(max_size + 1):
            for word in product(alphabet, repeat=size):
                exercise(bytes(word), stats)
    # Force multiple positive/negative corrections with dependent source hazards.
    for counts in product((0, 1, 2, 255), repeat=3):
        word = b"".join(
            bytes([letter]) * 4 + bytes([count]) for letter, count in zip(b"ABC", counts)
        )
        for suffix in (b"", b"q", b"xyzzzz"):
            exercise(word + suffix, stats)
    assert stats["detaches_before_error"] > 0
    print(
        json.dumps(
            dict(
                minimax=check_minimax(),
                writer=stats,
                witnesses=witnesses(),
                late_origin=check_late_origin(),
            ),
            sort_keys=True,
            indent=2,
        )
    )


if __name__ == "__main__":
    main()
