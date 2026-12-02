#!/usr/bin/env python3
"""Executable RLE1 boundary-transfer specification; no production dependency."""
from __future__ import annotations

import hashlib
import itertools
import json
from pathlib import Path
import random
import sys
from dataclasses import dataclass


@dataclass(frozen=True)
class State:
    byte: int = 0
    pending: int = 0


EMPTY = State()


def step(state: State, byte: int) -> tuple[State, int, int]:
    """Return next state, flushed byte, and flushed count; defer up to four literals."""
    if state.pending == 4:
        return EMPTY, state.byte, 4 + byte
    if state.pending == 0 or state.byte == byte:
        return State(byte, state.pending + 1), 0, 0
    return State(byte, 1), state.byte, state.pending


def advance(data: bytes, state: State = EMPTY) -> tuple[State, bytes]:
    out = bytearray()
    for byte in data:
        state, value, count = step(state, byte)
        out.extend(bytes([value]) * count)
    return state, bytes(out)


@dataclass(frozen=True)
class Summary:
    first: int | None
    rows: tuple[tuple[State, int], ...]

    def apply(self, state: State) -> tuple[State, int]:
        if self.first is None:
            return state, 0
        if state.pending == 4 or state.byte == self.first:
            return self.rows[state.pending]
        end, length = self.rows[0]
        return end, length + state.pending


def summarize(data: bytes) -> tuple[Summary, int, int | None]:
    """Five cases until equal states; share the remaining suffix and length increment.

    Work is number of state transitions, not elapsed-time or hardware cost.
    """
    if not data:
        return Summary(None, ()), 0, 0
    states = [EMPTY] + [State(data[0], k) for k in range(1, 5)]
    lengths = [0] * 5
    work = 0
    for i, byte in enumerate(data):
        for k in range(5):
            states[k], _, count = step(states[k], byte)
            lengths[k] += count
        work += 5
        if all(state == states[0] for state in states[1:]):
            common = states[0]
            extra = 0
            for rest in data[i + 1:]:
                common, _, count = step(common, rest)
                extra += count
                work += 1
            return Summary(data[0], tuple((common, n + extra) for n in lengths)), work, i + 1
    return Summary(data[0], tuple(zip(states, lengths))), work, None


def compose(left: Summary, right: Summary) -> Summary:
    """Summary of concatenation, using ten transfer lookups and no input bytes."""
    if left.first is None:
        return right
    if right.first is None:
        return left
    rows = []
    for k in range(5):
        start = EMPTY if k == 0 else State(left.first, k)
        middle, a = left.apply(start)
        end, b = right.apply(middle)
        rows.append((end, a + b))
    return Summary(left.first, tuple(rows))


def summarize_run(byte: int, length: int) -> Summary:
    """Closed form for a supplied homogeneous run, including count-byte positions."""
    assert 0 <= byte <= 255 and length >= 0
    if length == 0:
        return Summary(None, ())
    rows = []
    for k in range(5):
        groups, pending = divmod(k + length, 5)
        rows.append((State(byte, pending) if pending else EMPTY, groups * (4 + byte)))
    return Summary(byte, tuple(rows))


def summarize_runs(data: bytes) -> tuple[Summary, int]:
    """Charge an input scan when run descriptors are not already provided."""
    result = Summary(None, ())
    runs = 0
    for byte, group in itertools.groupby(data):
        length = sum(1 for _ in group)
        result = compose(result, summarize_run(byte, length))
        runs += 1
    return result, runs


def scalar(data: bytes) -> tuple[bytes, str | None]:
    """Direct transcription of src/rle.rs::unrle_scalar's byte rule."""
    out = bytearray()
    i = 0
    while i < len(data):
        byte = data[i]
        if i + 3 < len(data) and data[i:i + 4] == bytes([byte]) * 4:
            if i + 4 == len(data):
                return bytes(out), 'RunUnfinished'
            out.extend(bytes([byte]) * (4 + data[i + 4]))
            i += 5
        else:
            out.append(byte)
            i += 1
    return bytes(out), None


def chunked(chunks: list[bytes]) -> tuple[bytes, str | None]:
    """Paid summary construction, serial O(chunks) prefix, and expansion to exact slices.

    Expansion order is reversed deliberately: no chunk relies on another's writes.
    This checks independence, not parallel speedup; no threads are spawned.
    """
    plans = []
    state = EMPTY
    total = 0
    for data in chunks:
        summary, _, _ = summarize(data)
        end, count = summary.apply(state)
        plans.append((data, state, total, count, end))
        total += count
        state = end
    error = 'RunUnfinished' if state.pending == 4 else None
    tail = 0 if error else state.pending
    out = bytearray(total + tail)
    for data, start, offset, count, expected_end in reversed(plans):
        cursor = offset
        end = start
        for byte in data:
            end, value, n = step(end, byte)
            assert cursor + n <= offset + count
            out[cursor:cursor + n] = bytes([value]) * n
            cursor += n
        assert cursor == offset + count and end == expected_end
    if tail:
        out[total:] = bytes([state.byte]) * tail
    return bytes(out), error


def encode(data: bytes) -> bytes:
    out = bytearray()
    for byte, group in itertools.groupby(data):
        count = sum(1 for _ in group)
        while count:
            n = min(count, 259)
            out.extend(bytes([byte]) * min(n, 4))
            if n >= 4:
                out.append(n - 4)
            count -= n
    return bytes(out)


def partitions(data: bytes):
    if not data:
        yield [b'']
        return
    for mask in range(1 << (len(data) - 1)):
        cuts = [0] + [i for i in range(1, len(data)) if mask & (1 << (i - 1))] + [len(data)]
        yield [data[a:b] for a, b in zip(cuts, cuts[1:])]


def checks() -> dict:
    counts = dict(partitions=0, associative=0, arbitrary_states=0, random_cases=0, closed_form_runs=0, run_compositions=0)
    # Every binary byte string through length 8, including malformed final groups.
    for n in range(9):
        for values in itertools.product((0, 255), repeat=n):
            data = bytes(values)
            expected = scalar(data)
            for chunks in partitions(data):
                assert chunked(chunks) == expected, (data.hex(), chunks)
                counts['partitions'] += 1
            full = summarize(data)[0]
            for a in range(n + 1):
                for b in range(a, n + 1):
                    x, y, z = (summarize(part)[0] for part in (data[:a], data[a:b], data[b:]))
                    assert compose(compose(x, y), z) == full
                    assert compose(x, compose(y, z)) == full
                    counts['associative'] += 1
    cases = [b'', b'\0', b'\xff', b'a' * 4, b'a' * 5, b'a' * 9,
             b'a' * 4 + b'\0', b'a' * 4 + b'\xff', bytes(range(256))]
    cases += [bytes(values) for n in range(1, 6) for values in itertools.product((0, 255), repeat=n)]
    states = [EMPTY] + [State(byte, k) for byte in range(256) for k in range(1, 5)]
    for data in cases:
        summary = summarize(data)[0]
        for state in states:
            end, emitted = advance(data, state)
            assert summary.apply(state) == (end, len(emitted)), (data.hex(), state)
            counts['arbitrary_states'] += 1
    for byte in range(256):
        for length in (*range(33), 64, 255, 259, 260, 1025):
            assert summarize_run(byte, length) == summarize(bytes([byte]) * length)[0]
            counts['closed_form_runs'] += 1
    rng = random.Random(20261202)
    for i in range(1000):
        n = rng.randrange(513)
        if i % 2:
            data = bytes(rng.randrange(256) for _ in range(n))
        else:
            data = b''.join(bytes([rng.randrange(256)]) * rng.randrange(1, 15) for _ in range(n // 7))
        cuts = sorted([0, len(data)] + [rng.randrange(len(data) + 1) for _ in range(8)])
        chunks = [data[a:b] for a, b in zip(cuts, cuts[1:])]
        assert summarize_runs(data)[0] == summarize(data)[0]
        counts['run_compositions'] += 1
        assert chunked(chunks) == scalar(data)
        packed = encode(data)
        assert scalar(packed) == (data, None)
        assert chunked([packed[i:i + 17] for i in range(0, len(packed), 17)]) == (data, None)
        counts['random_cases'] += 1
    # Uniform bytes advance the five pending states as a 5-cycle forever.
    # Choosing byte=0 keeps output identity independent of artificial alphabet effects.
    cycles = []
    for length in (1, 4, 5, 9, 64, 4096, 65536):
        _, work, sync = summarize(b'\0' * length)
        assert sync is None and work == 5 * length
        cycles.append(dict(length=length, transitions=work, synchronized_at=sync))
    return dict(checks=counts, uniform_counterexamples=cycles)


def census(root: Path) -> list[dict]:
    paths = ['tests/fixtures/induction-prose.txt', 'src/rle.rs', 'src/open/lanes.rs']
    rows = []
    for name in paths:
        original = (root / name).read_bytes()
        data = encode(original)
        for size in (64, 256, 4096):
            chunks = [data[i:i + size] for i in range(0, len(data), size)]
            assert chunked(chunks) == (original, None)
            stats = [summarize(chunk) for chunk in chunks]
            run_counts = [summarize_runs(chunk)[1] for chunk in chunks]
            syncs = [at for _, _, at in stats if at is not None]
            rows.append(dict(input=name, sha256=hashlib.sha256(original).hexdigest(),
                             decoded_bytes=len(original), rle_bytes=len(data), chunk_bytes=size,
                             chunks=len(chunks), summary_transitions=sum(work for _, work, _ in stats),
                             unsynchronized=sum(at is None for _, _, at in stats),
                             max_sync_prefix=max(syncs, default=0),
                             expansion_transitions=len(data), run_descriptors=sum(run_counts),
                             run_discovery_bytes=len(data), exact=True))
    return rows


if __name__ == '__main__':
    root = Path(__file__).resolve().parents[3]
    result = checks()
    result['source_byte_census'] = census(root)
    result['python'] = sys.version.split()[0]
    print(json.dumps(result, indent=2))
