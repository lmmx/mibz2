"""Exact reference for independent rank-labelled MTF chunks; no speed claim."""
from dataclasses import dataclass

MAX_RUN_WEIGHT = 2 * 1024 * 1024


@dataclass(frozen=True)
class Chunk:
    events: tuple[tuple[int, int], ...]
    permutation: tuple[int, ...]
    error: str | None
    input_symbols: int


def scalar(symbols, alphabet, maximum):
    """Mirror src/mtf.rs's scalar successful output and error ordering."""
    order = list(alphabet)
    out = bytearray()
    counts = [0] * 256
    run, weight = 0, 1
    eob = len(alphabet) + 1
    for symbol in symbols:
        if symbol <= 1:
            if weight >= MAX_RUN_WEIGHT:
                return None, None, "RunTooLong"
            run += (symbol + 1) * weight
            weight <<= 1
            continue
        if run:
            if len(out) + run > maximum:
                return None, None, "BlockTooLong"
            out.extend([order[0]] * run)
            counts[order[0]] += run
            run, weight = 0, 1
        if symbol == eob:
            break
        if len(out) >= maximum:
            return None, None, "BlockTooLong"
        value = order.pop(symbol - 1)
        order.insert(0, value)
        out.append(value)
        counts[value] += 1
    return bytes(out), tuple(counts), None


def partition(symbols, q, target):
    """Cut AFTER a literal/EOB, never inside or immediately after a run."""
    if target < 1:
        raise ValueError("target must be positive")
    eob = q + 1
    stop = next((i + 1 for i, s in enumerate(symbols) if s == eob), len(symbols))
    parts = []
    start = 0
    while start < stop:
        end = min(start + target, stop)
        while end < stop and symbols[end - 1] <= 1:
            end += 1
        parts.append(symbols[start:end])
        start = end
    return parts


def summarize(symbols, q):
    """Evaluate with rank labels, retaining atomic output events and final order.

    No block-cap test here: the global incoming output length is unknown. Run
    weight errors stay ordered after the successfully recorded output events.
    A trailing run with no terminating literal/EOB is discarded, as in scalar.
    """
    order = list(range(q))
    events = []
    run, weight = 0, 1
    error = None
    read = 0
    for symbol in symbols:
        read += 1
        if symbol <= 1:
            if weight >= MAX_RUN_WEIGHT:
                error = "RunTooLong"
                break
            run += (symbol + 1) * weight
            weight <<= 1
            continue
        if run:
            events.append((order[0], run))
            run, weight = 0, 1
        if symbol == q + 1:
            break
        value = order.pop(symbol - 1)
        order.insert(0, value)
        events.append((value, 1))
    return Chunk(tuple(events), tuple(order), error, read)


def prefix_permutations(chunks, q):
    """Incoming label maps; compose as incoming[chunk.permutation[i]]."""
    incoming = tuple(range(q))
    prefixes = []
    for chunk in chunks:
        prefixes.append(incoming)
        incoming = tuple(incoming[i] for i in chunk.permutation)
    return prefixes, incoming


def consume(chunks, alphabet, maximum):
    prefixes, final = prefix_permutations(chunks, len(alphabet))
    out = bytearray()
    counts = [0] * 256
    for chunk, incoming in zip(chunks, prefixes):
        mapping = tuple(alphabet[i] for i in incoming)
        for label, width in chunk.events:
            if len(out) + width > maximum:
                return None, None, "BlockTooLong"
            value = mapping[label]
            out.extend([value] * width)
            counts[value] += width
        if chunk.error:
            return None, None, chunk.error
    return bytes(out), tuple(counts), None


def decode(symbols, alphabet, maximum, target):
    q = len(alphabet)
    if not 1 <= q <= 256 or len(set(alphabet)) != q:
        raise ValueError("alphabet must contain 1..256 distinct bytes")
    if maximum < 0 or any(not 0 <= s <= q + 1 for s in symbols):
        raise ValueError("expected scanner-valid symbols and nonnegative cap")
    chunks = [summarize(part, q) for part in partition(symbols, q, target)]
    return consume(chunks, alphabet, maximum)


def recover_permutation(events, q):
    """Reconstruct final MTF order from output events alone.

    Most recently used distinct labels come first; untouched labels retain
    identity order. Run events only repeat the front and therefore are harmless.
    This adapter can reuse a native identity-alphabet decoder without exposing
    its private SIMD list. A byte-output adapter obeys the same law but can scan
    O(n) bytes, rather than O(events), in the worst case.
    """
    seen = set()
    recent = []
    for label, _width in reversed(events):
        if label not in seen:
            seen.add(label)
            recent.append(label)
    return tuple(recent + [i for i in range(q) if i not in seen])


@dataclass(frozen=True)
class StateChunk:
    permutation: tuple[int, ...]
    length: int
    error: str | None


def summarize_state(symbols, q):
    """No emitted-event or expanded-byte storage; checked native lengths need u64."""
    order = list(range(q))
    length = 0
    run, weight = 0, 1
    error = None
    for symbol in symbols:
        if symbol <= 1:
            if weight >= MAX_RUN_WEIGHT:
                error = "RunTooLong"
                break
            run += (symbol + 1) * weight
            weight <<= 1
            continue
        length += run
        run, weight = 0, 1
        if symbol == q + 1:
            break
        value = order.pop(symbol - 1)
        order.insert(0, value)
        length += 1
    return StateChunk(tuple(order), length, error)


def decode_twopass(symbols, alphabet, maximum, target):
    """State-only construction, ordered length validation, then direct replay."""
    q = len(alphabet)
    parts = partition(symbols, q, target)
    states = [summarize_state(part, q) for part in parts]
    total = 0
    for state in states:
        total += state.length
        if total > maximum:
            return None, None, "BlockTooLong"
        if state.error:
            return None, None, state.error
    incoming = tuple(alphabet)
    output = []
    histogram = [0] * 256
    for part, state in zip(parts, states):
        decoded, counts, error = scalar(part, incoming, state.length)
        assert error is None and len(decoded) == state.length
        output.append(decoded)
        histogram = [a + b for a, b in zip(histogram, counts)]
        incoming = tuple(incoming[i] for i in state.permutation)
    return b"".join(output), tuple(histogram), None
