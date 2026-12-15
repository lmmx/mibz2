"""Untimed check of the actual pool on both inputs, including errors at the end."""

import hashlib
import io
import json
from pathlib import Path
import sys

import _lent
import measure
import mibz2


def observe(data, force):
    """Observe a real stream through EOF or its first failure, without retaining the output."""
    stream = (
        _lent.forced_pool(data, 10, 9) if force else mibz2.BZ2Reader(io.BytesIO(data), threads=10)
    )
    chunks, error = [], None
    digest = hashlib.sha256()
    with stream:
        try:
            for block in stream if force else iter(lambda: stream.read(sys.maxsize), b""):
                chunks.append(len(block))
                digest.update(block)
        except mibz2.DecodeError as exc:
            error = str(exc)
        if stream.verified != (error is None):
            raise ValueError("verification flag out of sync")
    return chunks, digest.hexdigest(), error


def whole_error(decode):
    """Observe the first terminal error of a whole-result call."""
    try:
        decode()
    except mibz2.DecodeError as exc:
        return str(exc)
    raise ValueError("whole decoder accepted malformed input")


def check():
    """Cross-check nine workers and late fallback against file and whole controls."""
    root = Path(__file__).resolve().parent
    oracle = {
        row["corpus"]: row["output_sha256"] for row in measure.records(root / "vm/verified.jsonl")
    }
    for name in measure.INPUTS:
        data, size = measure.source(name)
        changed = data[:-3] + bytes([data[-3] ^ 1]) + data[-2:]
        for kind, encoded in (("clean", data), ("stream-crc", changed), ("truncated", data[:-3])):
            expected = observe(encoded, False)
            got = observe(encoded, True)
            if got != expected:
                raise ValueError(f"{name} {kind}: blocks, digest or first exception differ")
            chunks, digest, error = got
            if kind == "clean":
                if digest != oracle[name] or sum(chunks) != size or error is not None:
                    raise ValueError(f"{name}: invalid delivered output")
            else:
                whole = whole_error(lambda: mibz2.decompress(encoded, 10))
                exact = whole_error(lambda: _lent.decompress_exact(encoded, size - 1, 10))
                if error is None or error != whole or error != exact:
                    raise ValueError(f"{name} {kind}: different error ordering")
            print(
                json.dumps(
                    dict(
                        corpus=name,
                        case=kind,
                        chunks=len(chunks),
                        output_bytes=sum(chunks),
                        output_sha256=digest,
                        error=error,
                    ),
                    sort_keys=True,
                ),
                flush=True,
            )


if __name__ == "__main__":
    check()
