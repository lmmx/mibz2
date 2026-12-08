#!/usr/bin/env python3
"""Exact reference operation; Python costs are not a decoder performance price."""

from dataclasses import dataclass

MAX_RUN_WEIGHT = 1 << 21


class DecodeError(Exception):
    pass


def validate(symbols, alphabet, max_len):
    """Require the scanner boundary: one final EOB and only in-range symbols."""
    if not 1 <= len(alphabet) <= 256 or len(set(alphabet)) != len(alphabet):
        raise ValueError("alphabet must have 1..256 distinct bytes")
    if any(not 0 <= c <= 255 for c in alphabet) or max_len < 0:
        raise ValueError("invalid alphabet byte or block bound")
    eob = len(alphabet) + 1
    if not symbols or symbols[-1] != eob:
        raise ValueError("scanner must supply final EOB")
    if any(not 0 <= s < eob for s in symbols[:-1]):
        raise ValueError("symbol outside scanner contract")


def scalar(symbols, alphabet, max_len):
    """Independent direct analogue of src/mtf.rs::mtf_scalar_with_syms."""
    validate(symbols, alphabet, max_len)
    mtf = list(alphabet)
    out = bytearray()
    counts = [0] * 256
    run, weight = 0, 1
    eob = len(alphabet) + 1
    for symbol in symbols:
        if symbol <= 1:
            if weight >= MAX_RUN_WEIGHT:
                raise DecodeError("RunTooLong")
            run += (symbol + 1) * weight
            weight <<= 1
            continue
        if run:
            if len(out) + run > max_len:
                raise DecodeError("BlockTooLong")
            out.extend(bytes([mtf[0]]) * run)
            counts[mtf[0]] += run
            run, weight = 0, 1
        if symbol == eob:
            break
        if len(out) >= max_len:
            raise DecodeError("BlockTooLong")
        value = mtf.pop(symbol - 1)
        mtf.insert(0, value)
        out.append(value)
        counts[value] += 1
    return bytes(out), tuple(counts)


def plan(symbols, eob, max_len):
    """Pay for ordered validation and atomic (rank, repetitions) packets.

    Runs are flushed at the same non-run symbol as the scalar implementation;
    this preserves RunTooLong-before-unflushed-BlockTooLong precedence.
    """
    packets = []
    length = 0
    cursor = 0
    while cursor < len(symbols):
        run, weight = 0, 1
        while symbols[cursor] < 2:
            if weight >= MAX_RUN_WEIGHT:
                raise DecodeError("RunTooLong")
            run += (symbols[cursor] + 1) * weight
            weight *= 2
            cursor += 1
        if run:
            length += run
            if length > max_len:
                raise DecodeError("BlockTooLong")
            packets.append((0, run))
        symbol = symbols[cursor]
        cursor += 1
        if symbol == eob:
            return packets, length
        length += 1
        if length > max_len:
            raise DecodeError("BlockTooLong")
        packets.append((symbol - 1, 1))
    raise AssertionError("validated EOB missing")


@dataclass
class Chunk:
    permutation: bytes
    output: object
    histogram: tuple


def summarize(packets, size, representation):
    """Decode once using symbolic labels 0..size-1; no incoming state needed."""
    state = list(range(size))
    hist = [0] * size
    dense = bytearray()
    spans = []
    for rank, repetitions in packets:
        token = state.pop(rank)
        state.insert(0, token)
        hist[token] += repetitions
        if representation == "dense":
            dense.extend(bytes([token]) * repetitions)
        else:
            spans.append((token, repetitions))
    output = bytes(dense) if representation == "dense" else spans
    return Chunk(bytes(state), output, tuple(hist))


def compose(first, second):
    """Final-position -> incoming-position maps: first after second indexing."""
    return bytes(first[index] for index in second)


def chunked(symbols, alphabet, max_len, chunk_packets=1024, representation="dense"):
    if chunk_packets < 1 or representation not in ("dense", "spans"):
        raise ValueError("invalid chunk shape")
    validate(symbols, alphabet, max_len)
    packets, length = plan(symbols, len(alphabet) + 1, max_len)
    chunks = [
        summarize(packets[start : start + chunk_packets], len(alphabet), representation)
        for start in range(0, len(packets), chunk_packets)
    ]
    # Sequential prefix is executable reference. The associative operation above
    # also permits a tree prefix. The algorithm does not claim Python parallelism.
    incoming = bytes(alphabet)
    out = bytearray()
    counts = [0] * 256
    for chunk in chunks:
        for token, count in enumerate(chunk.histogram):
            counts[incoming[token]] += count
        if representation == "dense":
            table = incoming + bytes(256 - len(incoming))
            out.extend(chunk.output.translate(table))
        else:
            for token, repetitions in chunk.output:
                out.extend(bytes([incoming[token]]) * repetitions)
        incoming = compose(incoming, chunk.permutation)
    assert len(out) == length
    return bytes(out), tuple(counts)


def encode_runs(values, alphabet):
    """Fixture encoder of bytes to scanner-boundary MTF/RLE2 symbols."""
    state = list(alphabet)
    symbols = []
    zeros = 0

    def flush():
        nonlocal zeros
        while zeros:
            zeros -= 1
            symbols.append(zeros & 1)
            zeros >>= 1

    for value in values:
        rank = state.index(value)
        state.insert(0, state.pop(rank))
        if rank == 0:
            zeros += 1
        else:
            flush()
            symbols.append(rank + 1)
    flush()
    symbols.append(len(alphabet) + 1)
    return symbols
