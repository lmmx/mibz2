"""Whole outputs larger than the hand-over window (8 MiB, `src/tail.rs`): `decompress()`,
`Reader.readall()` (`BZ2Reader.read()`, `open().read()`) and large `read_full()` results are
made uninitialised and filled from the decoded output's tail, so every offset and window
boundary must come back exact, and errors must still return nothing."""

import bz2
import io

import pytest

import mibz2
from mibz2._mibz2 import Reader

WINDOW = 8 << 20


def big(n: int) -> bytes:
    # every 8-byte record names its own offset, so a window written to the wrong place,
    # twice or not at all shows up as a mismatch (and a zero-filled one as well)
    out = b"".join(b"%07x\n" % i for i in range((n + 7) // 8))
    return out[:n]


# just over two windows plus a partial one, and a size exactly on a window boundary
BIG = big(2 * WINDOW + 12_345)
BIG_C = bz2.compress(BIG, compresslevel=9)
EXACT = big(2 * WINDOW)
EXACT_C = bz2.compress(EXACT, compresslevel=9)


@pytest.mark.parametrize("threads", [1, 4, None])
@pytest.mark.parametrize(("data", "comp"), [(BIG, BIG_C), (EXACT, EXACT_C)])
def test_decompress_big(threads, data, comp):
    out = mibz2.decompress(comp, threads=threads)
    assert type(out) is bytes
    assert out == data


def test_decompress_just_over_and_at_the_window():
    for n in (WINDOW, WINDOW + 1):
        data = big(n)
        assert mibz2.decompress(bz2.compress(data, compresslevel=1)) == data


@pytest.mark.parametrize("threads", [1, 4])
def test_decompress_big_multistream_and_corrupt(threads):
    tail = bz2.compress(b"second-stream-tail")
    assert mibz2.decompress(BIG_C + tail, threads=threads) == BIG + b"second-stream-tail"
    bad = bytearray(BIG_C)
    bad[len(bad) * 3 // 4] ^= 0x10
    with pytest.raises(mibz2.DecodeError):
        mibz2.decompress(bytes(bad), threads=threads)
    with pytest.raises(mibz2.DecodeError):
        mibz2.decompress(BIG_C[:-10], threads=threads)


@pytest.mark.parametrize("threads", [1, 4])
def test_reader_readall_big_every_entry(threads, tmp_path):
    path = tmp_path / "big.bz2"
    path.write_bytes(BIG_C)
    for call in (
        lambda r: r.readall(),
        lambda r: r.read(),
        lambda r: r.read(-1),
        lambda r: r.read(None),
    ):
        with mibz2.BZ2Reader(path, threads=threads) as r:
            assert not r.verified
            out = call(r)
            assert type(out) is bytes
            assert out == BIG
            assert r.verified
            assert r.readall() == b""
    with mibz2.open(path, threads=threads) as f:
        assert f.read() == BIG
        assert f.raw.verified
    raw = Reader(str(path), threads)
    assert raw.readall() == BIG
    assert raw.verified
    assert raw.readall() == b""
    raw.close()
    with pytest.raises(ValueError, match="closed"):
        raw.readall()


@pytest.mark.parametrize("threads", [1, 4])
def test_partial_then_readall_and_large_read_full(threads):
    with mibz2.open(io.BytesIO(BIG_C), threads=threads) as f:
        head = f.read(1_000_003)
        assert head == BIG[:1_000_003]
        # a large sized read: read_full gathers past the window, then the rest by readall
        mid = f.read(WINDOW + 5)
        assert mid == BIG[1_000_003 : 1_000_003 + WINDOW + 5]
        rest = f.read()
        assert head + mid + rest == BIG
        assert f.raw.verified
    with mibz2.BZ2Reader(io.BytesIO(BIG_C), threads=threads) as r:
        line = r.readline()
        assert line == BIG[:8]
        assert line + r.read() == BIG


@pytest.mark.parametrize("threads", [1, 4])
def test_readall_big_corrupt_and_source_errors(threads):
    bad = bytearray(BIG_C)
    bad[len(bad) * 3 // 4] ^= 0x10
    with mibz2.BZ2Reader(io.BytesIO(bytes(bad)), threads=threads) as r:
        with pytest.raises(mibz2.DecodeError):
            r.read()
        assert not r.verified
    with mibz2.open(io.BytesIO(BIG_C[:-10]), threads=threads) as f:
        with pytest.raises(mibz2.DecodeError):
            f.read()
        assert not f.raw.verified

    class BreaksLate(io.RawIOBase):
        def __init__(self, payload: bytes) -> None:
            self.src = io.BytesIO(payload)

        def readable(self):
            return True

        def read(self, n=-1):
            if self.src.tell() > len(BIG_C) // 2:
                raise RuntimeError("the source broke")
            return self.src.read(n)

    with mibz2.open(BreaksLate(BIG_C), threads=threads) as f:
        with pytest.raises(RuntimeError, match="the source broke"):
            f.read()


@pytest.mark.parametrize("threads", [1, 4])
def test_readall_big_nonblocking_source(threads):
    class NonBlocking:
        def __init__(self, payload: bytes) -> None:
            self.payload = payload
            self.pos = 0
            self.calls = 0

        def read(self, size: int) -> bytes | None:
            self.calls += 1
            if self.calls % 3 == 1 and self.pos < len(self.payload):
                return None
            chunk = self.payload[self.pos : self.pos + min(size, 1 << 16)]
            self.pos += len(chunk)
            return chunk

    r = Reader(NonBlocking(BIG_C), threads)
    assert r.readall() == BIG
    assert r.verified
    r.close()
