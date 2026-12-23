import bz2
import io
import os
import random

import pytest

import mibz2


def sample(n: int = 3_000_000, seed: int = 0) -> bytes:
    rng = random.Random(seed)
    words = [bytes(rng.choice(b"abcdefghij") for _ in range(rng.randint(1, 9))) for _ in range(500)]
    out = bytearray()
    while len(out) < n:
        out += rng.choice(words) + b" "
    return bytes(out[:n])


DATA = sample()
# 100 kB blocks, so the sample spans many blocks
COMPRESSED = bz2.compress(DATA, compresslevel=1)


@pytest.mark.parametrize("threads", [1, 4, None])
def test_decompress(threads):
    assert mibz2.decompress(COMPRESSED, threads=threads) == DATA


def test_decompress_bytearray_and_multistream():
    two = bytearray(COMPRESSED + bz2.compress(b"tail"))
    assert mibz2.decompress(two) == DATA + b"tail"


@pytest.mark.parametrize("threads", [1, 4])
def test_open_path(tmp_path, threads):
    path = tmp_path / "a.bz2"
    path.write_bytes(COMPRESSED)
    with mibz2.open(path, threads=threads) as f:
        assert not f.raw.verified
        assert f.read() == DATA
        assert f.raw.verified


@pytest.mark.parametrize("threads", [1, 4])
def test_open_file_object(threads):
    with mibz2.open(io.BytesIO(COMPRESSED), threads=threads) as f:
        assert f.read() == DATA
        assert f.raw.verified


def test_lines(tmp_path):
    text = b"".join(b"line %d\n" % i for i in range(10_000))
    path = tmp_path / "lines.bz2"
    path.write_bytes(bz2.compress(text))
    with mibz2.open(os.fspath(path)) as f:
        assert f.readlines() == text.splitlines(keepends=True)


def test_not_bz2():
    with pytest.raises(mibz2.DecodeError):
        mibz2.decompress(b"not a bz2 stream at all")


@pytest.mark.parametrize("threads", [1, 4])
def test_corrupt_block_returns_none_of_its_bytes(threads):
    bad = bytearray(COMPRESSED)
    # a bit inside the second half of the input: a later block is damaged
    bad[len(bad) * 3 // 4] ^= 0x10
    got = bytearray()
    with mibz2.open(io.BytesIO(bytes(bad)), threads=threads) as f:
        with pytest.raises(mibz2.DecodeError):
            while chunk := f.read1(1 << 16):
                got += chunk
        assert not f.raw.verified
    # whatever was returned before the error is a prefix of the true output
    assert DATA.startswith(bytes(got))
    assert len(got) < len(DATA)


def test_truncated():
    with pytest.raises(mibz2.DecodeError):
        mibz2.decompress(COMPRESSED[:-10])
    with mibz2.open(io.BytesIO(COMPRESSED[:-10])) as f:
        with pytest.raises(mibz2.DecodeError):
            f.read()
        assert not f.raw.verified


def test_source_exception_propagates():
    class Broken(io.RawIOBase):
        def readable(self):
            return True

        def read(self, n=-1):
            raise RuntimeError("the source broke")

    with mibz2.open(Broken(), threads=1) as f:
        with pytest.raises(RuntimeError, match="the source broke"):
            f.read()


@pytest.mark.parametrize("threads", [1, 4])
def test_reader_zero_huge_and_closed(threads):
    from mibz2._mibz2 import Reader

    r = Reader(io.BytesIO(COMPRESSED), threads=threads)
    assert r.read(0) == b""
    assert not r.verified
    first = r.read(7)
    assert first == DATA[:7]
    assert r.read(0) == b""
    out = bytearray(first)
    # Huge size must cap at the lent decoded block rather than over-allocating
    while chunk := r.read(1 << 40):
        out += chunk
    assert bytes(out) == DATA
    assert r.verified
    assert r.read(0) == b""
    assert r.read(16) == b""
    r.close()
    with pytest.raises(ValueError, match="closed"):
        r.read(0)
    with pytest.raises(ValueError, match="closed"):
        r.read(16)


@pytest.mark.parametrize("threads", [1, 4])
def test_reader_nonblocking_and_empty(threads):
    from mibz2._mibz2 import Reader

    class NonBlocking:
        def __init__(self, payload: bytes) -> None:
            self.payload = payload
            self.pos = 0
            self.calls = 0

        def read(self, size: int) -> bytes | None:
            self.calls += 1
            if self.calls % 3 == 1 and self.pos < len(self.payload):
                return None
            chunk = self.payload[self.pos : self.pos + min(size, 4096)]
            self.pos += len(chunk)
            return chunk

    r = Reader(NonBlocking(COMPRESSED), threads=threads)
    out = bytearray()
    while chunk := r.read(65_536):
        out += chunk
    assert bytes(out) == DATA
    assert r.verified
    r.close()

    empty = Reader(io.BytesIO(bz2.compress(b"")), threads=threads)
    assert empty.read(0) == b""
    assert not empty.verified
    assert empty.read(1024) == b""
    assert empty.verified
    empty.close()


@pytest.mark.parametrize("threads", [1, 4])
def test_reader_corrupt_persists_on_zero_read(threads):
    from mibz2._mibz2 import Reader

    bad = bytearray(COMPRESSED)
    bad[len(bad) // 2] ^= 0xFF
    r = Reader(io.BytesIO(bytes(bad)), threads=threads)
    with pytest.raises(mibz2.DecodeError):
        while r.read(65_536):
            pass
    with pytest.raises(mibz2.DecodeError):
        r.read(0)
    r.close()


@pytest.mark.parametrize("threads", [1, 4])
def test_bz2reader_readall_and_read_modes(threads):
    # readall(), read(-1), and read(None) all return full data and set verified=True
    for call in (
        lambda r: r.readall(),
        lambda r: r.read(-1),
        lambda r: r.read(None),
        lambda r: r.read(),
    ):
        with mibz2.BZ2Reader(io.BytesIO(COMPRESSED), threads=threads) as r:
            assert not r.verified
            assert call(r) == DATA
            assert r.verified
            assert r.readall() == b""
            assert r.read(-1) == b""
            assert r.read(0) == b""
            assert r.verified


@pytest.mark.parametrize("threads", [1, 4])
def test_bz2reader_partial_read_then_readall(threads):
    # Direct BZ2Reader partial read followed by readall()
    with mibz2.BZ2Reader(io.BytesIO(COMPRESSED), threads=threads) as r:
        assert r.read(0) == b""
        assert not r.verified
        head = r.read(100)
        assert head == DATA[:100]
        assert not r.verified
        rest = r.readall()
        assert head + rest == DATA
        assert r.verified

    # Buffered mibz2.open() partial read followed by read()
    with mibz2.open(io.BytesIO(COMPRESSED), threads=threads) as f:
        head = f.read(100)
        assert head == DATA[:100]
        rest = f.read()
        assert head + rest == DATA
        assert f.raw.verified


@pytest.mark.parametrize("threads", [1, 4])
def test_bz2reader_readall_empty_single_block_and_multistream(threads):
    # Empty bzip2 stream
    with mibz2.BZ2Reader(io.BytesIO(bz2.compress(b"")), threads=threads) as r:
        assert not r.verified
        assert r.readall() == b""
        assert r.verified

    # Single small block (exercises len(chunks) == 1 zero-join fast path)
    small = b"hello world" * 100
    with mibz2.BZ2Reader(io.BytesIO(bz2.compress(small)), threads=threads) as r:
        assert r.readall() == small
        assert r.verified

    # Multi-stream concatenation
    two = COMPRESSED + bz2.compress(b"second-stream-tail")
    with mibz2.BZ2Reader(io.BytesIO(two), threads=threads) as r:
        assert r.readall() == DATA + b"second-stream-tail"
        assert r.verified


@pytest.mark.parametrize("threads", [1, 4])
def test_bz2reader_readall_closed_and_corrupt(threads):
    r = mibz2.BZ2Reader(io.BytesIO(COMPRESSED), threads=threads)
    r.close()
    with pytest.raises(ValueError, match="closed"):
        r.readall()
    with pytest.raises(ValueError, match="closed"):
        r.read(-1)
    with pytest.raises(ValueError, match="closed"):
        r.read(None)
    with pytest.raises(ValueError, match="closed"):
        r.read(0)
    with pytest.raises(ValueError, match="closed"):
        r.read(16)

    # Corrupt block CRC propagates DecodeError and leaves verified=False
    bad = bytearray(COMPRESSED)
    bad[len(bad) * 3 // 4] ^= 0x10
    with mibz2.BZ2Reader(io.BytesIO(bytes(bad)), threads=threads) as r:
        with pytest.raises(mibz2.DecodeError):
            r.readall()
        assert not r.verified

    # Truncated stream propagates DecodeError and leaves verified=False
    with mibz2.BZ2Reader(io.BytesIO(COMPRESSED[:-10]), threads=threads) as r:
        with pytest.raises(mibz2.DecodeError):
            r.readall()
        assert not r.verified


# Multi-block line corpus (100 kB blocks, no trailing newline)
_LINE_RAW = b"alpha\nbeta\ngamma" * 70_000
_LINE_COMPRESSED = bz2.compress(_LINE_RAW, compresslevel=1)


@pytest.mark.parametrize("threads", [1, 4])
def test_readline_limits_cross_block_and_eof(threads):
    # Test both mibz2.open() and raw BZ2Reader with size=0, small limit, exact limit,
    # large limit, negative/None, no-trailing-newline tail, and EOF persistence.
    for opener in (
        lambda: mibz2.open(io.BytesIO(_LINE_COMPRESSED), threads=threads),
        lambda: mibz2.BZ2Reader(io.BytesIO(_LINE_COMPRESSED), threads=threads),
    ):
        with opener() as f:
            raw_obj = f.raw if isinstance(f, io.BufferedReader) else f
            assert not raw_obj.verified
            assert f.readline(0) == b""
            assert f.readline(3) == b"alp"
            assert f.readline(3) == b"ha\n"
            assert f.readline(5) == b"beta\n"
            assert f.readline(100) == b"gammaalpha\n"
            assert f.readline(-1) == b"beta\n"
            assert f.readline(None) == b"gammaalpha\n"
            out = bytearray(b"alpha\nbeta\ngammaalpha\nbeta\ngammaalpha\n")
            while line := f.readline():
                out += line
            assert bytes(out) == _LINE_RAW
            assert raw_obj.verified
            assert f.readline() == b""
            assert f.readline(10) == b""
            assert f.readline(0) == b""


@pytest.mark.parametrize("threads", [1, 4])
def test_readline_very_long_cross_block_line(threads):
    # A single line spanning >2 compressed blocks (250 kB with no newline until the end)
    long_line = (b"x" * 250_000) + b"\n" + b"tail-no-nl"
    comp = bz2.compress(long_line, compresslevel=1)
    with mibz2.open(io.BytesIO(comp), threads=threads) as f:
        assert f.readline(150_000) == b"x" * 150_000
        assert f.readline() == (b"x" * 100_000) + b"\n"
        assert f.readline() == b"tail-no-nl"
        assert f.readline() == b""
        assert f.raw.verified


@pytest.mark.parametrize("threads", [1, 4])
def test_readlines_and_hint(threads):
    expected = _LINE_RAW.splitlines(keepends=True)
    for opener in (
        lambda: mibz2.open(io.BytesIO(_LINE_COMPRESSED), threads=threads),
        lambda: mibz2.BZ2Reader(io.BytesIO(_LINE_COMPRESSED), threads=threads),
    ):
        with opener() as f:
            raw_obj = f.raw if isinstance(f, io.BufferedReader) else f
            part = f.readlines(1234)
            assert sum(len(x) for x in part) >= 1234
            assert len(part) < len(expected)
            assert not raw_obj.verified
            rest = f.readlines(-1)
            assert part + rest == expected
            assert raw_obj.verified
            assert f.readlines() == []
            assert f.readlines(0) == []

    # Empty stream readlines
    with mibz2.open(io.BytesIO(bz2.compress(b"")), threads=threads) as f:
        assert f.readlines() == []
        assert f.raw.verified


@pytest.mark.parametrize("threads", [1, 4])
def test_iter_and_next_raw_and_buffered(threads):
    expected = _LINE_RAW.splitlines(keepends=True)
    for opener in (
        lambda: mibz2.open(io.BytesIO(_LINE_COMPRESSED), threads=threads),
        lambda: mibz2.BZ2Reader(io.BytesIO(_LINE_COMPRESSED), threads=threads),
    ):
        with opener() as f:
            raw_obj = f.raw if isinstance(f, io.BufferedReader) else f
            first = next(f)
            assert first == expected[0]
            rest = list(f)
            assert [first, *rest] == expected
            assert raw_obj.verified
            with pytest.raises(StopIteration):
                next(f)


@pytest.mark.parametrize("threads", [1, 4])
def test_buffered_reader_contract_peek_readinto_detach_and_text(threads):
    with pytest.raises(ValueError, match="positive"):
        mibz2.open(io.BytesIO(_LINE_COMPRESSED), threads=threads, buffer_size=0)

    # isinstance(io.BufferedReader), peek non-advancing, read(size) cross-block, read1
    with mibz2.open(io.BytesIO(_LINE_COMPRESSED), threads=threads) as f:
        assert isinstance(f, io.BufferedReader)
        assert isinstance(f.raw, mibz2.BZ2Reader)
        p1 = f.peek(10)
        p2 = f.peek(10)
        assert p1 == p2 and p1.startswith(b"alpha\n")
        assert f.read(0) == b""
        # Cross-block bounded read (250 kB > 100 kB block)
        head = f.read(250_000)
        assert len(head) == 250_000
        assert head == _LINE_RAW[:250_000]
        # read1 returns up to one block
        chunk1 = f.read1(10_000)
        assert 0 < len(chunk1) <= 10_000
        rest = f.read()
        assert head + chunk1 + rest == _LINE_RAW
        assert f.raw.verified
        assert f.peek(10) == b""

    # readinto / readinto1 with bytearray, memoryview, non-byte cast view, and 0-length
    with mibz2.open(io.BytesIO(_LINE_COMPRESSED), threads=threads) as f:
        assert f.readinto(bytearray(0)) == 0
        assert f.readinto1(bytearray(0)) == 0
        buf16 = memoryview(bytearray(200)).cast("H")
        n_cast = f.readinto1(buf16)
        assert 0 < n_cast <= 200
        out = bytearray(buf16.cast("B")[:n_cast])
        buf_big = bytearray(250_000)
        while n := f.readinto(buf_big):
            out += buf_big[:n]
        assert bytes(out) == _LINE_RAW
        assert f.raw.verified

    # detach() returns BZ2Reader cleanly and invalidates detached wrapper
    f_det = mibz2.open(io.BytesIO(_LINE_COMPRESSED), threads=threads)
    first = f_det.readline()
    assert first == b"alpha\n"
    raw = f_det.detach()
    assert isinstance(raw, mibz2.BZ2Reader)
    for op in (
        lambda x: x.read(10),
        lambda x: x.read1(10),
        lambda x: x.readinto(bytearray(10)),
        lambda x: x.readinto1(bytearray(10)),
        lambda x: x.readline(),
        lambda x: x.readlines(),
        lambda x: x.peek(),
        lambda x: list(x),
        lambda x: next(x),
    ):
        with pytest.raises(ValueError, match="detached"):
            op(f_det)
    rest_lines = list(raw)
    assert first + b"".join(rest_lines) == _LINE_RAW
    assert raw.verified
    raw.close()

    # io.TextIOWrapper interoperability
    with mibz2.open(io.BytesIO(_LINE_COMPRESSED), threads=threads) as f:
        text_out = io.TextIOWrapper(f, encoding="ascii").read()
        assert text_out == _LINE_RAW.decode("ascii")
        assert f.raw.verified


@pytest.mark.parametrize("threads", [1, 4])
def test_line_and_buffered_closed_and_corrupt_errors(threads):
    f = mibz2.open(io.BytesIO(_LINE_COMPRESSED), threads=threads)
    f.close()
    for op in (
        lambda x: x.read(10),
        lambda x: x.read1(10),
        lambda x: x.readinto(bytearray(10)),
        lambda x: x.readinto1(bytearray(10)),
        lambda x: x.readline(),
        lambda x: x.readlines(),
        lambda x: x.peek(),
        lambda x: list(x),
        lambda x: next(x),
    ):
        with pytest.raises(ValueError, match="closed"):
            op(f)

    r = mibz2.BZ2Reader(io.BytesIO(_LINE_COMPRESSED), threads=threads)
    r.close()
    for op in (
        lambda x: x.readline(),
        lambda x: x.readlines(),
        lambda x: x.readinto(bytearray(10)),
        lambda x: list(x),
        lambda x: next(x),
    ):
        with pytest.raises(ValueError, match="closed"):
            op(r)

    bad = bytearray(_LINE_COMPRESSED)
    bad[len(bad) * 3 // 4] ^= 0x10
    for mode in ("iter", "readline", "readlines", "read_full"):
        with mibz2.open(io.BytesIO(bytes(bad)), threads=threads) as bf:
            with pytest.raises(mibz2.DecodeError):
                if mode == "iter":
                    for _ in bf:
                        pass
                elif mode == "readline":
                    while bf.readline():
                        pass
                elif mode == "readlines":
                    bf.readlines()
                else:
                    while bf.read(250_000):
                        pass
            assert not bf.raw.verified


@pytest.mark.parametrize("threads", [1, 4])
def test_reader_nonblocking_lines_and_read_full(threads):
    class NonBlocking(io.RawIOBase):
        def __init__(self, payload: bytes) -> None:
            super().__init__()
            self.payload = payload
            self.pos = 0
            self.calls = 0

        def readable(self) -> bool:
            return True

        def read(self, size: int = -1) -> bytes | None:
            self.calls += 1
            if self.calls % 3 == 1 and self.pos < len(self.payload):
                return None
            cap = 4096 if size < 0 else min(size, 4096)
            chunk = self.payload[self.pos : self.pos + cap]
            self.pos += len(chunk)
            return chunk

    with mibz2.open(NonBlocking(_LINE_COMPRESSED), threads=threads) as f:
        assert f.readlines() == _LINE_RAW.splitlines(keepends=True)
        assert f.raw.verified

    with mibz2.open(NonBlocking(_LINE_COMPRESSED), threads=threads) as f:
        out = bytearray()
        while chunk := f.read(250_000):
            out += chunk
        assert bytes(out) == _LINE_RAW
        assert f.raw.verified


# Multi-block level-1 UTF-8 + mixed EOL corpus with `\r|\n` and 2/3/4-byte UTF-8
# sequences placed right across 100 kB bzip2 block boundaries.
def _build_text_boundary_payload() -> bytes:
    parts: list[bytes] = []
    # Block 1: fill to 99,999 bytes ending with `\r`, followed by `\n` at byte 100,000.
    head = (
        "alpha\nbeta\r\ngamma\rdelta\r\ncafé\r\n日本語\r🚀🔥\nline-with-only-cr\rnext\r\n"
    ).encode("utf-8")
    parts.append(head)
    pad1 = 99_999 - len(head)
    parts.append(b"a" * (pad1 - 1) + b"\n")
    cur = sum(len(p) for p in parts)
    parts.append(b"x" * (99_999 - cur))
    parts.append(b"\r")  # byte 99,999 (last byte of ~100 kB block)
    parts.append(b"\n")  # byte 100,000 (first byte of next block)

    # Straddle a 4-byte emoji (😀 = 4 bytes) across byte 200,000.
    cur = sum(len(p) for p in parts)
    pad2 = 199_998 - cur
    parts.append(b"b" * (pad2 - 1) + b"\n")
    parts.append("😀".encode("utf-8"))  # bytes 199,998..200,002
    parts.append("é中😀\r\n".encode("utf-8"))

    # Straddle a 3-byte char (中 = 3 bytes) across byte 300,000 and end with lone `\r`.
    cur = sum(len(p) for p in parts)
    pad3 = 299_999 - cur
    parts.append(b"c" * (pad3 - 1) + b"\n")
    parts.append("中".encode("utf-8"))  # bytes 299,999..300,002
    parts.append("tail-no-nl\r\nfinal-lone-cr\r".encode("utf-8"))
    return b"".join(parts)


_TEXT_RAW = _build_text_boundary_payload()
_TEXT_COMPRESSED = bz2.compress(_TEXT_RAW, compresslevel=1)


def _text_verified(f: io.TextIOBase) -> bool:
    buf = getattr(f, "buffer")
    assert isinstance(buf, io.BufferedReader)
    assert isinstance(buf.raw, mibz2.BZ2Reader)
    return buf.raw.verified


def test_open_mode_and_argument_validation(tmp_path):
    p = tmp_path / "sample.bz2"
    p.write_bytes(bz2.compress(b"hello\nworld\n"))

    # Positional & keyword modes + backwards-compatible positional threads.
    with mibz2.open(p, "rb") as f:
        assert isinstance(f, io.BufferedReader)
        assert f.read() == b"hello\nworld\n"
    with mibz2.open(p, "r") as f:
        assert isinstance(f, io.BufferedReader)
        assert f.read() == b"hello\nworld\n"
    with mibz2.open(p, 2) as f:
        assert isinstance(f, io.BufferedReader)
        assert f.read() == b"hello\nworld\n"
    with mibz2.open(p, 2, 65536) as f:
        assert isinstance(f, io.BufferedReader)
        assert f.read() == b"hello\nworld\n"
    with mibz2.open(p, "rt", encoding="utf-8") as f:
        assert isinstance(f, io.TextIOBase)
        assert f.read() == "hello\nworld\n"
    with mibz2.open(p, mode="rt", threads=2, encoding="utf-8") as f:
        assert isinstance(f, io.TextIOBase)
        assert f.read() == "hello\nworld\n"

    # Binary mode rejects text-only kwargs.
    open_any = getattr(mibz2, "open")
    for kw in ({"encoding": "utf-8"}, {"errors": "strict"}, {"newline": "\n"}):
        with pytest.raises(ValueError, match="binary mode"):
            open_any(p, "rb", **kw)

    # Invalid mode / newline / duplicate arguments.
    for bad_mode in ("wt", "wb", "w", "x", "rtb", ""):
        with pytest.raises(ValueError, match="Invalid mode"):
            open_any(p, bad_mode)
    with pytest.raises(ValueError, match="newline"):
        mibz2.open(p, "rt", newline="x")
    with pytest.raises(TypeError, match="mode"):
        open_any(p, "rt", mode="rt")
    with pytest.raises(TypeError, match="threads"):
        open_any(p, 2, threads=2)


@pytest.mark.parametrize("threads", [1, 4])
@pytest.mark.parametrize("newline", [None, "", "\n", "\r", "\r\n"])
def test_open_rt_parity_with_stdlib_bz2(threads, newline):
    # Whole-stream read().
    with (
        bz2.open(io.BytesIO(_TEXT_COMPRESSED), "rt", encoding="utf-8", newline=newline) as ref,
        mibz2.open(
            io.BytesIO(_TEXT_COMPRESSED),
            "rt",
            threads=threads,
            encoding="utf-8",
            newline=newline,
        ) as got,
    ):
        assert got.read() == ref.read()
        assert _text_verified(got)

    # Bounded read(size) across block boundaries, multi-byte UTF-8, and \r|\n.
    sizes = [0, 1, 2, 7, 13, 99_980, 3, 1, 1, 99_995, 5, 100_000, 50_000]
    with (
        bz2.open(io.BytesIO(_TEXT_COMPRESSED), "rt", encoding="utf-8", newline=newline) as ref,
        mibz2.open(
            io.BytesIO(_TEXT_COMPRESSED),
            "rt",
            threads=threads,
            encoding="utf-8",
            newline=newline,
        ) as got,
    ):
        for sz in sizes:
            assert got.read(sz) == ref.read(sz)
        assert got.read() == ref.read()
        assert _text_verified(got)

    # Iteration and readlines().
    with (
        bz2.open(io.BytesIO(_TEXT_COMPRESSED), "rt", encoding="utf-8", newline=newline) as ref,
        mibz2.open(
            io.BytesIO(_TEXT_COMPRESSED),
            "rt",
            threads=threads,
            encoding="utf-8",
            newline=newline,
        ) as got,
    ):
        ref_lines = list(ref)
        got_lines = list(got)
        assert got_lines == ref_lines
        assert _text_verified(got)

    with (
        bz2.open(io.BytesIO(_TEXT_COMPRESSED), "rt", encoding="utf-8", newline=newline) as ref,
        mibz2.open(
            io.BytesIO(_TEXT_COMPRESSED),
            "rt",
            threads=threads,
            encoding="utf-8",
            newline=newline,
        ) as got,
    ):
        assert got.readlines() == ref.readlines()
        assert _text_verified(got)

    # readlines(hint) and bounded readline(size).
    with (
        bz2.open(io.BytesIO(_TEXT_COMPRESSED), "rt", encoding="utf-8", newline=newline) as ref,
        mibz2.open(
            io.BytesIO(_TEXT_COMPRESSED),
            "rt",
            threads=threads,
            encoding="utf-8",
            newline=newline,
        ) as got,
    ):
        for sz in (0, 1, 3, 7, 15, 100_050, -1):
            assert got.readline(sz) == ref.readline(sz)
        # Hint stops at a line boundary with at least `hint` characters read.
        batch = got.readlines(10)
        assert batch and sum(len(x) for x in batch) >= 10
        rest = got.readlines()
        ref_rest = ref.readlines()
        assert batch + rest == ref_rest
        assert _text_verified(got)


@pytest.mark.parametrize("threads", [1, 4])
def test_open_rt_encodings_errors_and_invalid_utf8(threads):
    # Non-UTF-8 encodings and BOM fall back cleanly to io.TextIOWrapper.
    for enc, text in [
        ("latin-1", "café naïve\r\nüber\n"),
        ("utf-16", "hello 世界\n😀\n"),
        ("utf-8-sig", "\ufeffbom-line\nnext\n"),
    ]:
        comp = bz2.compress(text.encode(enc))
        with (
            bz2.open(io.BytesIO(comp), "rt", encoding=enc) as ref,
            mibz2.open(io.BytesIO(comp), "rt", threads=threads, encoding=enc) as got,
        ):
            assert got.read() == ref.read()

    # Invalid UTF-8: replace / ignore match stdlib, strict raises exact UnicodeDecodeError.
    bad_utf8 = b"ok-line\nbad-\xff\xfe-bytes\nend\n"
    bad_comp = bz2.compress(bad_utf8)
    for err_mode in ("replace", "ignore"):
        with (
            bz2.open(io.BytesIO(bad_comp), "rt", encoding="utf-8", errors=err_mode) as ref,
            mibz2.open(
                io.BytesIO(bad_comp),
                "rt",
                threads=threads,
                encoding="utf-8",
                errors=err_mode,
            ) as got,
        ):
            assert got.read() == ref.read()

    # Strict UTF-8 error metadata matches Python's bytes.decode("utf-8", "strict").
    with pytest.raises(UnicodeDecodeError) as ref_exc:
        b"bad-\xff\xfe-bytes\n".decode("utf-8", "strict")

    for op_name in ("read", "read_bounded", "readline", "readlines", "iter"):
        with mibz2.open(
            io.BytesIO(bad_comp), "rt", threads=threads, encoding="utf-8", errors="strict"
        ) as got:
            with pytest.raises(UnicodeDecodeError) as got_exc:
                if op_name == "read":
                    got.read()
                elif op_name == "read_bounded":
                    while got.read(5):
                        pass
                elif op_name == "readline":
                    assert got.readline() == "ok-line\n"
                    got.readline()
                elif op_name == "readlines":
                    got.readlines()
                else:
                    it = iter(got)
                    assert next(it) == "ok-line\n"
                    next(it)
            assert got_exc.value.reason == ref_exc.value.reason


@pytest.mark.parametrize("threads", [1, 4])
def test_open_rt_contract_detach_close_and_corrupt(threads):
    # Contract: TextIOBase, properties, detach(), and post-detach errors.
    f = mibz2.open(io.BytesIO(_TEXT_COMPRESSED), "rt", threads=threads, encoding="utf-8")
    assert isinstance(f, io.TextIOBase)
    assert f.readable()
    assert f.encoding == "utf-8"
    assert f.errors == "strict"
    f_buf = getattr(f, "buffer")
    assert isinstance(f_buf, io.BufferedReader)
    assert isinstance(f_buf.raw, mibz2.BZ2Reader)
    first = f.readline()
    assert first == "alpha\n"

    buf = f.detach()
    assert isinstance(buf, io.BufferedReader)
    assert isinstance(buf.raw, mibz2.BZ2Reader)
    for op in (
        lambda x: x.read(),
        lambda x: x.read(5),
        lambda x: x.readline(),
        lambda x: x.readlines(),
        lambda x: list(x),
        lambda x: next(x),
        lambda x: getattr(x, "buffer"),
        lambda x: x.detach(),
    ):
        with pytest.raises(ValueError, match="detached"):
            op(f)
    rest = buf.read()
    assert first.encode("utf-8") + rest == _TEXT_RAW
    assert buf.raw.verified
    buf.close()

    # Closed file raises ValueError on every operation.
    f2 = mibz2.open(io.BytesIO(_TEXT_COMPRESSED), "rt", threads=threads, encoding="utf-8")
    f2.close()
    assert f2.closed
    for op in (
        lambda x: x.read(),
        lambda x: x.read(5),
        lambda x: x.readline(),
        lambda x: x.readlines(),
        lambda x: list(x),
        lambda x: next(x),
    ):
        with pytest.raises(ValueError, match="closed"):
            op(f2)

    # Corrupt CRC raises DecodeError and leaves verified False.
    bad = bytearray(_TEXT_COMPRESSED)
    bad[len(bad) * 3 // 4] ^= 0x10
    for mode in ("read", "readline", "readlines", "iter"):
        with mibz2.open(io.BytesIO(bytes(bad)), "rt", threads=threads, encoding="utf-8") as bf:
            with pytest.raises(mibz2.DecodeError):
                if mode == "read":
                    bf.read()
                elif mode == "readline":
                    while bf.readline():
                        pass
                elif mode == "readlines":
                    bf.readlines()
                else:
                    for _ in bf:
                        pass
            assert not _text_verified(bf)


def test_bz2_decompressor_parity_with_stdlib():
    # Empty stream + trailing bytes.
    empty_bz2 = bz2.compress(b"")
    d = mibz2.BZ2Decompressor()
    assert not d.eof
    assert d.needs_input
    assert d.unused_data == b""
    assert d.decompress(empty_bz2 + b"TAIL") == b""
    assert d.eof
    assert not d.needs_input
    assert d.unused_data == b"TAIL"
    with pytest.raises(EOFError):
        d.decompress(b"")
    with pytest.raises(EOFError):
        d.decompress(b"", max_length=0)

    # 1-byte feed parity on a compact stream.
    small_payload = b"one-byte-feed\n" * 400
    small_comp = bz2.compress(small_payload, compresslevel=1)
    ref_1 = bz2.BZ2Decompressor()
    got_1 = mibz2.BZ2Decompressor()
    ref_1_out = bytearray()
    got_1_out = bytearray()
    for b in small_comp + b"T":
        chunk = bytes([b])
        if not ref_1.eof:
            ref_1_out += ref_1.decompress(chunk)
        if not got_1.eof:
            got_1_out += got_1.decompress(chunk)
        assert got_1.eof == ref_1.eof
        if got_1.eof:
            break
    assert bytes(got_1_out) == bytes(ref_1_out) == small_payload
    assert got_1.unused_data == ref_1.unused_data

    # Chunk-size sweep on a multi-block stream (including 64-byte feeds + bytearray input).
    payload = b"hello world\n" * 12_000 + bytes(range(256)) * 500
    compressed = bz2.compress(payload, compresslevel=1)
    for chunk_size in (64, 4096, 65_536, len(compressed)):
        ref_d = bz2.BZ2Decompressor()
        got_d = mibz2.BZ2Decompressor()
        ref_out = bytearray()
        got_out = bytearray()
        src = compressed + b"EXTRA-TRAILING"
        for i in range(0, len(src), chunk_size):
            chunk = bytearray(src[i : i + chunk_size])
            if not ref_d.eof:
                ref_out += ref_d.decompress(chunk)
            if not got_d.eof:
                got_out += got_d.decompress(chunk)
            assert got_d.eof == ref_d.eof
            if got_d.eof:
                assert got_d.unused_data == ref_d.unused_data
                break
        assert bytes(got_out) == bytes(ref_out) == payload
        assert got_d.eof and not got_d.needs_input
        assert got_d.unused_data == ref_d.unused_data

    # max_length=0, 1, 7, 500, 65536: `eof` stays False until output drained!
    for max_len in (1, 7, 500, 65_536):
        got_d = mibz2.BZ2Decompressor()
        out = bytearray()
        # max_length=0 buffers input without emitting output.
        assert got_d.decompress(compressed[:100], max_length=0) == b""
        assert not got_d.eof
        assert not got_d.needs_input
        # Feed remaining bytes with trailing data.
        rem = compressed[100:] + b"END"
        pos = 0
        while not got_d.eof:
            if got_d.needs_input:
                chunk = rem[pos : pos + 1024]
                pos += len(chunk)
            else:
                chunk = b""
            piece = got_d.decompress(chunk, max_length=max_len)
            assert len(piece) <= max_len
            out += piece
            if not got_d.eof:
                assert got_d.unused_data == b""
        assert bytes(out) == payload
        assert got_d.unused_data == b"END" + rem[pos:]
        with pytest.raises(EOFError):
            got_d.decompress(b"")

    # Multi-stream handoff via unused_data.
    p1 = b"stream-one\n" * 5000
    p2 = b"stream-two\n" * 6000
    p3 = b"stream-three\n" * 4000
    multi = (
        bz2.compress(p1, compresslevel=1)
        + bz2.compress(p2, compresslevel=1)
        + bz2.compress(p3, compresslevel=1)
    )
    decoded_streams = []
    buf = multi
    while buf:
        dec = mibz2.BZ2Decompressor()
        acc = bytearray()
        pos = 0
        while not dec.eof:
            step = buf[pos : pos + 1024]
            pos += len(step)
            acc += dec.decompress(step, max_length=4096)
            while not dec.eof and not dec.needs_input:
                acc += dec.decompress(b"", max_length=4096)
        decoded_streams.append(bytes(acc))
        buf = dec.unused_data + buf[pos:]
    assert decoded_streams == [p1, p2, p3]

    # Corrupt magic, block data, and stream CRC all raise DecodeError.
    with pytest.raises(mibz2.DecodeError):
        mibz2.BZ2Decompressor().decompress(b"NOT-BZ2")
    bad_block = bytearray(compressed)
    bad_block[len(compressed) // 2] ^= 0x10
    with pytest.raises(mibz2.DecodeError):
        mibz2.BZ2Decompressor().decompress(bytes(bad_block))
    bad_crc = bytearray(compressed)
    bad_crc[-2] ^= 0x01
    with pytest.raises(mibz2.DecodeError):
        mibz2.BZ2Decompressor().decompress(bytes(bad_crc))


# Outputs past the 4 MiB handover (`bytes_from_vec` in src/python.rs: an uninitialised
# `bytes` filled back to front in 4 MiB steps), at a length no step divides
BIG = sample(13_000_007, seed=7)
BIG_COMPRESSED = bz2.compress(BIG, compresslevel=9)


@pytest.mark.parametrize("threads", [1, 2, 4])
def test_handover_decompress_large(threads):
    assert mibz2.decompress(BIG_COMPRESSED, threads=threads) == BIG
    tail = bz2.compress(b"x" * 5_000_000)
    assert mibz2.decompress(BIG_COMPRESSED + tail, threads=threads) == BIG + b"x" * 5_000_000


@pytest.mark.parametrize("threads", [1, 4])
def test_handover_whole_reads_large(tmp_path, threads):
    path = tmp_path / "big.bz2"
    path.write_bytes(BIG_COMPRESSED)
    with mibz2.open(path, threads=threads) as f:
        assert f.read() == BIG
        assert f.raw.verified
        assert f.read() == b""
    with mibz2.BZ2Reader(path, threads=threads) as r:
        assert r.readall() == BIG
        assert r.verified
    with mibz2.BZ2Reader(io.BytesIO(BIG_COMPRESSED), threads=threads) as r:
        head = r.read(1234)
        assert head == BIG[:1234]
        assert r.read(None) == BIG[1234:]
    with mibz2.open(io.BytesIO(BIG_COMPRESSED), threads=threads) as f:
        # a sized read past the handover, then the rest
        assert f.read(9_000_001) == BIG[:9_000_001]
        assert f.read(-1) == BIG[9_000_001:]


@pytest.mark.parametrize("threads", [1, 4])
def test_handover_corrupt_and_truncated_large(threads):
    bad = bytearray(BIG_COMPRESSED)
    bad[len(bad) * 7 // 8] ^= 0x10
    with pytest.raises(mibz2.DecodeError):
        mibz2.decompress(bytes(bad), threads=threads)
    with mibz2.BZ2Reader(io.BytesIO(bytes(bad)), threads=threads) as r:
        with pytest.raises(mibz2.DecodeError):
            r.readall()
        assert not r.verified
    with mibz2.open(io.BytesIO(BIG_COMPRESSED[:-100]), threads=threads) as f:
        with pytest.raises(mibz2.DecodeError):
            f.read()
        assert not f.raw.verified


@pytest.mark.parametrize("shrinks", [True, False])
def test_readall_both_routes(monkeypatch, tmp_path, shrinks):
    # the handover route (Linux/glibc) and the chunk-and-join route (elsewhere) agree
    monkeypatch.setattr(mibz2, "_HANDOVER_SHRINKS", shrinks)
    path = tmp_path / "big.bz2"
    path.write_bytes(BIG_COMPRESSED)
    with mibz2.open(path, threads=2) as f:
        assert f.read() == BIG
        assert f.raw.verified
    with mibz2.BZ2Reader(io.BytesIO(COMPRESSED)) as r:
        assert r.read(10) == DATA[:10]
        assert r.readall() == DATA[10:]
        assert r.readall() == b""
