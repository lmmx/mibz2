#!/usr/bin/env python3
"""Exact CRC-carrying RLE1 transfer reference; no production dependency."""
from __future__ import annotations

from dataclasses import dataclass
from functools import lru_cache
import hashlib
import importlib.util
import itertools
import json
from pathlib import Path
import random
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
ORACLE_PATH = HERE.parent / 'rle1-boundary-summary' / 'probe.py'
spec = importlib.util.spec_from_file_location('rle_boundary_reference', ORACLE_PATH)
ref = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = ref
spec.loader.exec_module(ref)
State, EMPTY = ref.State, ref.EMPTY
MASK = 0xffffffff
POLY = 0x04c11db7


def bitwise(data: bytes, seed: int = 0) -> int:
    """Independent bit-at-a-time oracle, including arbitrary initial register."""
    crc = seed
    for byte in data:
        crc ^= byte << 24
        for _ in range(8):
            crc = ((crc << 1) ^ (POLY if crc & 0x80000000 else 0)) & MASK
    return crc


TABLE = tuple(bitwise(bytes([byte])) for byte in range(256))


def crc_update(crc: int, data: bytes) -> int:
    for byte in data:
        crc = ((crc << 8) & MASK) ^ TABLE[(crc >> 24) ^ byte]
    return crc


def matrix_apply(columns: tuple[int, ...], value: int) -> int:
    result = 0
    while value:
        bit = value & -value
        result ^= columns[bit.bit_length() - 1]
        value ^= bit
    return result


@lru_cache(maxsize=64)
def zero_power(exponent: int) -> tuple[int, ...]:
    """Columns of the operator that appends 2**exponent zero bytes."""
    if exponent == 0:
        return tuple(crc_update(1 << i, b'\0') for i in range(32))
    previous = zero_power(exponent - 1)
    return tuple(matrix_apply(previous, column) for column in previous)


def shift(crc: int, byte_count: int) -> int:
    assert byte_count >= 0
    exponent = 0
    while byte_count:
        if byte_count & 1:
            crc = matrix_apply(zero_power(exponent), crc)
        byte_count >>= 1
        exponent += 1
    return crc


@dataclass(frozen=True)
class Action:
    length: int = 0
    remainder: int = 0

    def then(self, following: Action) -> Action:
        return Action(self.length + following.length,
                      shift(self.remainder, following.length) ^ following.remainder)

    def apply(self, seed: int) -> int:
        return shift(seed, self.length) ^ self.remainder

    def final_crc(self) -> int:
        return self.apply(MASK) ^ MASK


def action(data: bytes) -> Action:
    return Action(len(data), crc_update(0, data))


def repeat(byte: int, length: int) -> Action:
    """CRC action of a supplied constant run, without materialising its output."""
    assert 0 <= byte < 256 and length >= 0
    result = Action()
    power = Action(1, TABLE[byte])
    while length:
        if length & 1:
            result = result.then(power)
        length >>= 1
        if length:
            power = power.then(power)
    return result


@dataclass(frozen=True)
class Summary:
    first: int | None
    rows: tuple[tuple[State, Action], ...]

    def apply(self, state: State) -> tuple[State, Action]:
        if self.first is None:
            return state, Action()
        if state.pending == 4:
            end, normalized = self.rows[4]
            count = 4 + self.first
            # Replace only the initial count flush; the remaining emission is fixed.
            correction = (repeat(state.byte, count).remainder
                          ^ repeat(self.first, count).remainder)
            return end, Action(normalized.length,
                               normalized.remainder
                               ^ shift(correction, normalized.length - count))
        if state.pending == 0 or state.byte == self.first:
            return self.rows[state.pending]
        end, normalized = self.rows[0]
        return end, repeat(state.byte, state.pending).then(normalized)


def summarize(data: bytes) -> Summary:
    """Reference constructor: charge five scans plus all five emitted streams."""
    if not data:
        return Summary(None, ())
    rows = []
    for k in range(5):
        start = EMPTY if k == 0 else State(data[0], k)
        end, emitted = ref.advance(data, start)
        rows.append((end, action(emitted)))
    return Summary(data[0], tuple(rows))


def compose(left: Summary, right: Summary) -> Summary:
    if left.first is None:
        return right
    if right.first is None:
        return left
    rows = []
    for k in range(5):
        start = EMPTY if k == 0 else State(left.first, k)
        middle, a = left.apply(start)
        end, b = right.apply(middle)
        rows.append((end, a.then(b)))
    return Summary(left.first, tuple(rows))


def summarize_run(byte: int, length: int) -> Summary:
    assert 0 <= byte < 256 and length >= 0
    if length == 0:
        return Summary(None, ())
    rows = []
    for k in range(5):
        groups, pending = divmod(k + length, 5)
        end = State(byte, pending) if pending else EMPTY
        rows.append((end, repeat(byte, groups * (4 + byte))))
    return Summary(byte, tuple(rows))


def finish(summary: Summary) -> tuple[Action, str | None]:
    state, result = summary.apply(EMPTY)
    if state.pending == 4:
        return result, 'RunUnfinished'
    return result.then(repeat(state.byte, state.pending)), None


def aggregate(chunks: list[bytes]) -> tuple[Action, str | None]:
    summary = Summary(None, ())
    for chunk in chunks:
        summary = compose(summary, summarize(chunk))
    return finish(summary)


def verify_stream(data: bytes, chunks: list[bytes]) -> None:
    emitted, error = ref.scalar(data)
    got, got_error = aggregate(chunks)
    assert (got, got_error) == (action(emitted), error), (data.hex(), chunks)
    assert got.final_crc() == crc_update(MASK, emitted) ^ MASK
    # Existing operation checks exact expansion; CRC is a separate consequence.
    assert ref.chunked(chunks) == (emitted, error)


def checks() -> dict:
    counts = dict(crc_oracle=0, partitions=0, associations=0, arbitrary_states=0,
                  count_bytes=0, seeded=0, closed_form_runs=0)
    rng = random.Random(20261202)
    assert action(b'123456789').final_crc() == 0xfc891918
    for n in range(65):
        data = rng.randbytes(n)
        seed = rng.getrandbits(32)
        assert action(data).apply(seed) == bitwise(data, seed)
        assert shift(seed, n) == bitwise(bytes(n), seed)
        counts['crc_oracle'] += 1
    for n in range(8):
        for values in itertools.product((0, 255), repeat=n):
            data = bytes(values)
            for chunks in ref.partitions(data):
                verify_stream(data, chunks)
                counts['partitions'] += 1
            whole = summarize(data)
            for a in range(n + 1):
                for b in range(a, n + 1):
                    x, y, z = [summarize(part) for part in (data[:a], data[a:b], data[b:])]
                    assert compose(compose(x, y), z) == whole
                    assert compose(x, compose(y, z)) == whole
                    counts['associations'] += 1
    cases = [b'', b'\0', b'\xff', b'ab', b'a' * 4, b'a' * 5, b'a' * 9,
             b'a' * 4 + b'\0', b'a' * 4 + b'\xff', bytes(range(256))]
    cases += [bytes(values) for n in range(1, 5)
              for values in itertools.product((0, 255), repeat=n)]
    states = [EMPTY] + [State(byte, k) for byte in range(256) for k in range(1, 5)]
    for data in cases:
        summary = summarize(data)
        for state in states:
            end, emitted = ref.advance(data, state)
            got_end, got = summary.apply(state)
            assert (got_end, got) == (end, action(emitted)), (data.hex(), state)
            seed = rng.getrandbits(32)
            assert got.apply(seed) == crc_update(seed, emitted)
            counts['arbitrary_states'] += 1
    for byte in range(256):
        for count in range(256):
            # All possible count values and incoming pending byte substitutions.
            data = bytes([count, byte ^ 255])
            state = State(byte, 4)
            end, emitted = ref.advance(data, state)
            assert summarize(data).apply(state) == (end, action(emitted))
            counts['count_bytes'] += 1
        for length in (*range(17), 31, 64, 255):
            assert summarize_run(byte, length) == summarize(bytes([byte]) * length)
            counts['closed_form_runs'] += 1
    for i in range(500):
        if i % 2:
            data = rng.randbytes(rng.randrange(257))
        else:
            data = b''.join(bytes([rng.randrange(256)]) * rng.randrange(1, 16)
                            for _ in range(rng.randrange(33)))
        cuts = sorted([0, len(data)] + [rng.randrange(len(data) + 1) for _ in range(8)])
        verify_stream(data, [data[a:b] for a, b in zip(cuts, cuts[1:])])
        packed = ref.encode(data)
        verify_stream(packed, [packed[i:i + 13] for i in range(0, len(packed), 13)])
        counts['seeded'] += 1
    # A concrete falsifier for the naive normalized-row CRC lift.
    witness = b'\0z'
    incoming = State(65, 4)
    _, actual_bytes = ref.advance(witness, incoming)
    normalized = summarize(witness).rows[4][1]
    correct = summarize(witness).apply(incoming)[1]
    assert normalized.length == correct.length
    assert normalized.remainder != correct.remainder
    assert correct == action(actual_bytes)
    return dict(counts=counts, naive_lift_counterexample=dict(
        chunk=witness.hex(), pending_byte=incoming.byte, pending_count=4,
        emitted=actual_bytes.hex(), length=correct.length,
        naive_crc0=f'{normalized.remainder:08x}', correct_crc0=f'{correct.remainder:08x}'),
        uniform_large=dict(encoded_length=10**12,
                           action_length=finish(summarize_run(255, 10**12))[0].length,
                           final_crc=f'{finish(summarize_run(255, 10**12))[0].final_crc():08x}'))


if __name__ == '__main__':
    result = checks()
    result.update(python=sys.version.split()[0], seed=20261202,
                  sources={str(path.relative_to(ROOT)): hashlib.sha256(path.read_bytes()).hexdigest()
                           for path in (Path(__file__), ORACLE_PATH, ROOT / 'src/crc.rs')},
                  scope='Exact reference checks and structural costs; no native speed measurement')
    (HERE / 'results.json').write_text(json.dumps(result, indent=2) + '\n')
    print(json.dumps(result, indent=2))
