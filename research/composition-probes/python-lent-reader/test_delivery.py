"""Check the abi3 prototypes against the shipped reader, including error positions."""

import bz2
import io
import random
import sys

import pytest

import _lent
import mibz2


RAW = random.Random(701).randbytes(300_499)
Z = bz2.compress(RAW, compresslevel=1)
SUFFIX = bz2.compress(b"tail")
EMPTY = bz2.compress(b"")
THREADS = [1, 2, 4, 10, None]


def damaged(data, i):
    """Flip one bit without altering the original input."""
    value = bytearray(data)
    value[i] ^= 1
    return bytes(value)


def blocks(data, threads):
    """Exercise public dispatch and test the fallback from the real block pool."""
    yield _lent.Blocks(data, threads)
    if threads == 10:
        yield _lent.forced_pool(data, 10, 3)


@pytest.mark.parametrize("threads", THREADS)
@pytest.mark.parametrize(
    "data", [EMPTY, Z, EMPTY + Z + SUFFIX + EMPTY], ids=["empty", "one", "concat"]
)
def test_streams(data, threads):
    """Check exact output, fused exhaustion and both wrong-size directions."""
    expected = bz2.decompress(data)
    for it in blocks(data, threads):
        with it as reader:
            assert reader is it and iter(it) is it
            assert not it.verified
            chunks = list(it)
            assert all(type(chunk) is bytes and chunk for chunk in chunks)
            assert b"".join(chunks) == expected
            assert it.verified
            assert list(it) == []
        it.close()
        assert it.verified
        assert list(it) == []
    assert _lent.drain_lent(data, threads) == len(expected)
    assert _lent.decompress_exact(data, len(expected), threads) == expected
    for size in (len(expected) + 1, max(len(expected) - 1, 1)):
        with pytest.raises(ValueError, match="decoded size"):
            _lent.decompress_exact(data, size, threads)


@pytest.mark.parametrize("threads", THREADS)
def test_mutable_input_early_close(threads):
    """Check snapshot isolation and ownership past cancellation."""
    source = bytearray(Z)
    it = _lent.Blocks(source, threads)
    source.clear()
    assert b"".join(it) == RAW
    assert it.verified
    assert _lent.decompress_exact(bytearray(Z), len(RAW), threads) == RAW
    for it in blocks(Z, threads):
        with it:
            first = next(it)
            assert first and not it.verified
        assert RAW.startswith(first)
        assert not it.verified
        it.close()
        assert list(it) == []


def streaming(data, threads):
    """Observe the shipped reader’s validated prefix and exact exception text."""
    chunks = []
    with mibz2.BZ2Reader(io.BytesIO(data), threads) as reader:
        with pytest.raises(mibz2.DecodeError) as error:
            while chunk := reader.read(sys.maxsize):
                chunks.append(chunk)
        assert not reader.verified
    return b"".join(chunks), str(error.value)


@pytest.mark.parametrize("threads", THREADS)
@pytest.mark.parametrize(
    "data",
    [
        b"",
        b"bad",
        Z[:6],
        Z[:-3],
        damaged(Z, 10),
        damaged(Z, len(Z) // 2),
        damaged(Z, -3),
        Z + SUFFIX[:-5],
        Z + damaged(SUFFIX, 10),
    ],
    ids=[
        "empty",
        "invalid",
        "head",
        "short",
        "block-crc",
        "payload",
        "stream-crc",
        "concat-short",
        "concat-crc",
    ],
)
def test_error_prefix_and_message(data, threads):
    """Preserve all pre-error bytes and report corruption before a size mismatch."""
    prefix, message = streaming(data, threads)
    for it in blocks(data, threads):
        chunks = []
        with pytest.raises(mibz2.DecodeError) as error:
            for chunk in it:
                chunks.append(chunk)
        assert b"".join(chunks) == prefix
        assert str(error.value) == message
        assert not it.verified and list(it) == []
    for size in (0, len(RAW), len(RAW) + 5):
        with pytest.raises(mibz2.DecodeError) as error:
            _lent.decompress_exact(data, size, threads)
        assert str(error.value) == message


def test_bad_stream_crc_after_last_byte():
    """Ensure that a full last block does not imply a verified stream."""
    for it in blocks(damaged(Z, -3), 10):
        chunks = []
        with pytest.raises(mibz2.DecodeError):
            for chunk in it:
                assert not it.verified
                chunks.append(chunk)
        assert b"".join(chunks) == RAW
        assert not it.verified


def test_exact_size_limit():
    """Reject lengths outside Py_ssize_t before allocating output."""
    with pytest.raises(OverflowError):
        _lent.decompress_exact(EMPTY, sys.maxsize + 1)


def test_consumer_boundaries():
    """Ensure the consumer digest is independent of chunk boundaries."""
    for n in (0, 1, 7, 31, 32, 33, 65, 99, 256):
        source = RAW[:n]
        whole = _lent.Digest()
        whole.update(source)
        for step in (1, 3, 12, 29, 32, 33, 100):
            pieces = _lent.Digest()
            for at in range(0, n, step):
                pieces.update(source[at : at + step])
            assert pieces.finish() == whole.finish()


@pytest.mark.parametrize("threads", [1, 4, 10])
def test_expanded_run(threads):
    """A block may expand beyond both the block-size setting and the default I/O buffer."""
    raw = b"x" * 2_900_007
    data = bz2.compress(raw, compresslevel=1)
    for it in blocks(data, threads):
        chunks = list(it)
        assert b"".join(chunks) == raw and it.verified
    assert _lent.decompress_exact(data, len(raw), threads) == raw
