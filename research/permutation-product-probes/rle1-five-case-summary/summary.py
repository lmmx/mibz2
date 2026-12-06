"""Exact RLE1 state/length actions. No payload is retained in summaries."""
from dataclasses import dataclass

IDLE = (-1, 0)


def valid_state(state):
    if not (isinstance(state, tuple) and len(state) == 2):
        raise ValueError("state must be (previous byte, count)")
    prev, count = state
    if type(prev) is not int or type(count) is not int:
        raise ValueError("state fields must be integers")
    if state != IDLE and not (0 <= prev <= 255 and 1 <= count <= 4):
        raise ValueError("invalid state")


def step(state, byte):
    prev, count = state
    if count == 4:
        return IDLE, byte
    return (byte, count + 1 if prev == byte else 1), 1


def measure(word, state=IDLE):
    """Scan without constructing decoded output."""
    valid_state(state)
    if not isinstance(word, bytes):
        raise ValueError("word must be bytes")
    total = 0
    for byte in word:
        state, length = step(state, byte)
        total += length
    return state, total


def emit(word, state=IDLE):
    """Streaming reference; unfinished count is allowed at a chunk boundary."""
    valid_state(state)
    if not isinstance(word, bytes):
        raise ValueError("word must be bytes")
    out = bytearray()
    for byte in word:
        prev, count = state
        state, length = step(state, byte)
        out.extend(bytes([prev if count == 4 else byte]) * length)
    return state, bytes(out)


def finished(state):
    valid_state(state)
    return state[1] != 4


def representatives(first):
    return (IDLE, (first, 1), (first, 2), (first, 3), (0, 4))


@dataclass(frozen=True)
class Summary:
    # first=None is the empty-word identity, with no case records.
    first: int | None
    cases: tuple

    def apply(self, state=IDLE):
        valid_state(state)
        if self.first is None:
            return state, 0
        prev, count = state
        case = 4 if count == 4 else count if prev == self.first else 0
        return self.cases[case]


def summarize(word):
    if not isinstance(word, bytes):
        raise ValueError("word must be bytes")
    if not word:
        return Summary(None, ())
    return Summary(word[0], tuple(measure(word, s) for s in representatives(word[0])))


def compose(left, right):
    """Action of left word followed by right word; neither payload is needed."""
    if left.first is None:
        return right
    if right.first is None:
        return left
    cases = []
    for state in representatives(left.first):
        middle, a = left.apply(state)
        end, b = right.apply(middle)
        cases.append((end, a + b))
    return Summary(left.first, tuple(cases))


def chunk_seeds(summaries, state=IDLE):
    """Return (incoming state, decoded offset) per chunk and final state/length."""
    valid_state(state)
    offset = 0
    seeds = []
    for summary in summaries:
        seeds.append((state, offset))
        state, length = summary.apply(state)
        offset += length
    return seeds, state, offset


def power(summary, repetitions):
    """Action of a repeated encoded word, in logarithmically many compositions."""
    if type(repetitions) is not int or repetitions < 0:
        raise ValueError("repetitions must be a nonnegative integer")
    result = Summary(None, ())
    while repetitions:
        if repetitions & 1:
            result = compose(result, summary)
        repetitions >>= 1
        if repetitions:
            summary = compose(summary, summary)
    return result
