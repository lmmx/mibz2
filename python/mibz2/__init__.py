"""mibz2: a fast bzip2 decoder, block-parallel and multi-chain within each block.

- [`decompress`][mibz2.decompress]: a whole .bz2 in memory, decoded.
- [`BZ2Decompressor`][mibz2.BZ2Decompressor]: an incremental push decompressor matching
  ``bz2.BZ2Decompressor`` semantics.
- [`open`][mibz2.open]: a .bz2 file (a path or a binary file object) read as a
  buffered binary file (``"rb"``) or UTF-8 text file (``"rt"``), decoded as it is read.

Every block's CRC is checked before any of that block's bytes are returned, and each
stream's combined CRC is checked at the stream's end. Bytes read from a stream before
its end come from blocks whose own CRCs matched, but the stream as a whole is verified
only when a read reaches its end: until then, treat what has been read as provisional
(see [`BZ2Reader.verified`][mibz2.BZ2Reader.verified]).
"""

from __future__ import annotations

import codecs
import io
import locale
import os
import sys
from collections.abc import Iterator
from typing import IO, TYPE_CHECKING, Any, Literal, NoReturn, Union, cast, overload

from ._mibz2 import (
    _HANDOVER_SHRINKS,
    BZ2Decompressor,
    DecodeError,
    Reader,
    TextReader,
    decompress,
)

__all__ = ["BZ2Decompressor", "BZ2Reader", "DecodeError", "decompress", "open"]

#: What a reader reads from: a path, or a binary file object open for reading
Source = Union[str, "os.PathLike[str]", IO[bytes], io.RawIOBase, io.BufferedIOBase]

#: Chunk size for whole-stream ``readall`` where the handover does not apply, and the
#: default ``read1`` and buffer size (1 MiB, above the 900 kB max bzip2 block).
_READALL_CHUNK = 1 << 20

#: Newline mode tags shared with Rust ``TextReader``.
_NL_MODES: dict[str | None, int] = {None: 0, "": 1, "\n": 2}
_VALID_NEWLINES = (None, "", "\n", "\r", "\r\n")


def _copy_into(b: Any, data: bytes) -> int:
    """Copy ``data`` into writable buffer ``b`` and return the number of bytes copied."""
    n = len(data)
    if n == 0:
        return 0
    if isinstance(b, memoryview) and b.ndim == 1 and b.format == "B":
        b[:n] = data
    elif isinstance(b, bytearray):
        memoryview(b)[:n] = data
    else:
        memoryview(b).cast("B")[:n] = data
    return n


def _readall_from(reader: Reader) -> bytes:
    """Drain all remaining decoded bytes from ``reader`` as one ``bytes``.

    On Linux/glibc ``Reader.read_full`` gathers them with the GIL detached and hands them
    over without holding the output twice (``bytes_from_vec`` in ``src/python.rs``).
    Elsewhere a growing buffer may be copied as it grows, so 1 MiB chunks are joined once.
    """
    if _HANDOVER_SHRINKS:
        return reader.read_full(sys.maxsize)
    chunks: list[bytes] = []
    read = reader.read
    while chunk := read(_READALL_CHUNK):
        chunks.append(chunk)
    if not chunks:
        return b""
    if len(chunks) == 1:
        return chunks[0]
    return b"".join(chunks)


def _detached(*_args: Any, **_kwargs: Any) -> NoReturn:
    """Raise ``ValueError`` when a detached buffered or text reader is used."""
    raise ValueError("underlying buffer has been detached")


def _detached_raw(*_args: Any, **_kwargs: Any) -> NoReturn:
    """Raise ``ValueError`` when a detached buffered reader is used."""
    raise ValueError("raw stream has been detached")


class BZ2Reader(io.RawIOBase):
    """A .bz2 file's decoded bytes, read in order (an unbuffered binary file).

    Parameters
    ----------
    source
        A path, or a binary file object open for reading (its ``read`` is called).
    threads
        Decoding threads: ``1`` decodes on the reading thread; more decode blocks at
        once, as the Rust crate's ``Plan::for_threads`` spends them: worker threads, a
        block each (past the physical cores on 8 to 10 of them, one a core; on the
        i9-10900K, one a core but one), or teams of 2 sharing each block (from 11 threads
        on 11 or more cores, or past the cores on 6 or 7).
        ``None`` (the default) asks for every CPU this process may use.

    Raises
    ------
    DecodeError
        From a read, when the input is not valid bzip2 data: a block whose CRC does not
        match (none of its bytes are returned), a stream whose combined CRC does not
        match (raised by the read that reaches the stream's end), or a malformed or
        truncated stream. The error says which block and bit it was found at, which is
        where decoding failed and need not be where the input was damaged.
    """

    def __init__(self, source: Source, threads: int | None = None) -> None:
        super().__init__()
        if isinstance(source, (str, os.PathLike)):
            source = os.fspath(source)
        reader = Reader(source, threads)
        self._reader = reader
        # Bind hot C methods directly on the instance to avoid a Python call hop per
        # line while preserving ValueError on closed readers (enforced in Rust).
        self.__dict__["readline"] = reader.readline
        self.__dict__["readlines"] = reader.readlines

    def readable(self) -> bool:
        """True: a reader is readable."""
        return True

    def readinto(self, b: Any) -> int:
        """Read up to ``len(b)`` decoded bytes into ``b``; 0 at the end (when verified)."""
        if self.closed:
            raise ValueError("I/O operation on closed file")
        return _copy_into(b, self._reader.read(len(b)))

    def readall(self) -> bytes:
        """Read and return all remaining decoded bytes until EOF."""
        if self.closed:
            raise ValueError("I/O operation on closed file")
        return _readall_from(self._reader)

    def read(self, size: int | None = -1) -> bytes:
        """Read up to ``size`` bytes, or all remaining bytes if ``size`` is negative or ``None``."""
        if size is None or size < 0:
            return self.readall()
        if self.closed:
            raise ValueError("I/O operation on closed file")
        return self._reader.read(size)

    def readline(self, size: int | None = -1) -> bytes:
        """Read and return one line, or up to ``size`` bytes if ``size >= 0``."""
        if self.closed:
            raise ValueError("I/O operation on closed file")
        return self._reader.readline(size)

    def readlines(self, hint: int = -1) -> list[bytes]:
        """Read and return a list of lines; stop after ``hint`` bytes if ``hint > 0``."""
        if self.closed:
            raise ValueError("I/O operation on closed file")
        return self._reader.readlines(hint)

    @property
    def verified(self) -> bool:
        """True once a read has reached the end and every block's and stream's CRC matched.

        Until then, the bytes read so far have each passed their block's CRC, but the
        stream's combined CRC has not yet been checked.
        """
        return self._reader.verified

    def close(self) -> None:
        """Stop decoding (its worker threads stop) and close the reader."""
        if not self.closed:
            self._reader.close()
        super().close()


if TYPE_CHECKING:
    _BufferedBase = io.BufferedReader[BZ2Reader]
else:
    _BufferedBase = io.BufferedReader


class _BZ2BufferedReader(_BufferedBase):
    """Buffered reader delegating directly to Rust's block-buffered ``Reader``.

    Preserves ``isinstance(..., io.BufferedReader)``, ``.raw``, ``.raw.verified``,
    ``detach()``, and ``io.TextIOWrapper`` compatibility without double-buffering
    through ``io.BufferedReader``'s C buffer.
    """

    def __init__(self, raw: BZ2Reader, buffer_size: int = 1 << 20) -> None:
        if buffer_size <= 0:
            raise ValueError("buffer size must be strictly positive")
        super().__init__(raw, 1)
        reader = raw._reader
        self._reader: Reader | None = reader
        self._buf_size = buffer_size
        self.__dict__["readline"] = reader.readline
        self.__dict__["readlines"] = reader.readlines
        self.__dict__["peek"] = reader.peek
        if buffer_size == _READALL_CHUNK:
            self.__dict__["read1"] = reader.read1

    def _active_reader(self) -> Reader:
        """Return the underlying Rust ``Reader`` or raise if detached."""
        reader = self._reader
        if reader is None:
            raise ValueError("raw stream has been detached")
        return reader

    def detach(self) -> BZ2Reader:
        """Separate and return the underlying raw ``BZ2Reader``."""
        self._reader = None
        self.__dict__["readline"] = _detached_raw
        self.__dict__["readlines"] = _detached_raw
        self.__dict__["peek"] = _detached_raw
        self.__dict__["read1"] = _detached_raw
        return cast(BZ2Reader, super().detach())

    def read(self, size: int | None = -1) -> bytes:
        """Read up to ``size`` bytes, or all remaining bytes if ``size`` is negative or ``None``."""
        reader = self._active_reader()
        if size is None or size < 0:
            return _readall_from(reader)
        return reader.read_full(size)

    def read1(self, size: int = -1) -> bytes:
        """Read up to ``size`` bytes from at most one decoded block."""
        reader = self._active_reader()
        if size < 0:
            size = self._buf_size
        return reader.read(size)

    def readinto(self, b: Any) -> int:
        """Read decoded bytes into ``b`` until full or EOF; return bytes read."""
        reader = self._active_reader()
        if isinstance(b, memoryview) and b.ndim == 1 and b.format == "B":
            mv = b
        elif isinstance(b, bytearray):
            mv = memoryview(b)
        else:
            mv = memoryview(b).cast("B")
        cap = len(mv)
        if cap == 0:
            reader.read(0)
            return 0
        total = 0
        read = reader.read
        while total < cap:
            chunk = read(cap - total)
            n = len(chunk)
            if n == 0:
                break
            mv[total : total + n] = chunk
            total += n
        return total

    def readinto1(self, b: Any) -> int:
        """Read bytes from at most one decoded block into ``b``; return bytes read."""
        reader = self._active_reader()
        return _copy_into(b, reader.read(len(b)))

    def peek(self, size: int = 0) -> bytes:
        """Return buffered bytes without advancing the stream position."""
        return self._active_reader().peek(size)

    def readline(self, size: int | None = -1) -> bytes:
        """Read and return one line, or up to ``size`` bytes if ``size >= 0``."""
        return self._active_reader().readline(size)

    def readlines(self, hint: int = -1) -> list[bytes]:
        """Read and return a list of lines; stop after ``hint`` bytes if ``hint > 0``."""
        return self._active_reader().readlines(hint)

    def __iter__(self) -> Iterator[bytes]:
        """Iterate decoded lines directly over the Rust block buffer."""
        reader = self._active_reader()
        if self.closed:
            raise ValueError("I/O operation on closed file")
        return reader

    def __next__(self) -> bytes:
        """Return the next decoded line, or raise ``StopIteration`` at EOF."""
        return next(self._active_reader())


class _BZ2TextReader(io.TextIOBase):
    """UTF-8 strict text reader delegating directly to Rust's ``TextReader``.

    Avoids ``io.TextIOWrapper``'s 8 KiB ``read1`` chunking and triple-copy buffering
    while implementing ``io.TextIOBase`` (``.buffer``, ``.encoding``, ``.errors``,
    ``detach()``, ``readline()``, ``readlines()``, ``read()``, and line iteration).
    """

    def __init__(
        self,
        buffer: _BZ2BufferedReader,
        nl_mode: int,
        encoding: str,
        errors: str,
    ) -> None:
        super().__init__()
        reader = buffer._active_reader()
        tr = TextReader(reader, nl_mode)
        self._buffer: _BZ2BufferedReader | None = buffer
        self._tr: TextReader | None = tr
        self._encoding = encoding
        self._errors = errors
        self.__dict__["readline"] = tr.readline
        self.__dict__["readlines"] = tr.readlines
        self.__dict__["read"] = tr.read

    def _active_tr(self) -> TextReader:
        """Return the underlying Rust ``TextReader`` or raise if detached."""
        tr = self._tr
        if tr is None:
            raise ValueError("underlying buffer has been detached")
        return tr

    @property
    def buffer(self) -> _BZ2BufferedReader:
        """Return the underlying buffered binary stream."""
        buf = self._buffer
        if buf is None:
            raise ValueError("underlying buffer has been detached")
        return buf

    @property
    def encoding(self) -> str:  # ty: ignore[incompatible-property-override]
        """Return the name of the text encoding."""
        return self._encoding

    @property
    def errors(self) -> str:  # ty: ignore[incompatible-property-override]
        """Return the error handling mode."""
        return self._errors

    def readable(self) -> bool:
        """True: a text reader is readable."""
        return True

    def detach(self) -> _BZ2BufferedReader:
        """Separate and return the underlying buffered binary stream."""
        buf = self._buffer
        if buf is None:
            raise ValueError("underlying buffer has been detached")
        self._buffer = None
        self._tr = None
        self.__dict__["readline"] = _detached
        self.__dict__["readlines"] = _detached
        self.__dict__["read"] = _detached
        return buf

    def read(self, size: int | None = -1) -> str:
        """Read up to ``size`` characters, or all remaining text if negative or ``None``."""
        return self._active_tr().read(size)

    def readline(self, size: int | None = -1) -> str:
        """Read and return one line, or up to ``size`` characters if ``size >= 0``."""
        return self._active_tr().readline(size)

    def readlines(self, hint: int = -1) -> list[str]:
        """Read and return a list of lines; stop after ``hint`` characters if ``hint > 0``."""
        return self._active_tr().readlines(hint)

    def __iter__(self) -> Iterator[str]:
        """Iterate decoded UTF-8 lines directly over the Rust block buffer."""
        tr = self._active_tr()
        if self.closed:
            raise ValueError("I/O operation on closed file")
        return tr

    def __next__(self) -> str:
        """Return the next decoded UTF-8 line, or raise ``StopIteration`` at EOF."""
        return next(self._active_tr())

    @property
    def closed(self) -> bool:
        """True once the underlying stream has been closed."""
        if self._buffer is None:
            return super().closed
        return self._buffer.closed

    def close(self) -> None:
        """Close the text reader and its underlying buffered stream."""
        buf = self._buffer
        if buf is not None and not buf.closed:
            buf.close()
        super().close()


def _default_encoding() -> str:
    """Return the process's default text encoding (Python 3.10–3.15 compatible)."""
    if sys.flags.utf8_mode:
        return "utf-8"
    return locale.getpreferredencoding(False)


def _is_utf8(encoding: str) -> bool:
    """Return True if ``encoding`` resolves to Python's UTF-8 codec."""
    try:
        return codecs.lookup(encoding).name == "utf-8"
    except LookupError:
        return False


@overload
def open(  # noqa: A001
    source: Source,
    mode: Literal["rt"],
    /,
    buffer_size: int = 1 << 20,
    *,
    threads: int | None = None,
    encoding: str | None = None,
    errors: str | None = None,
    newline: str | None = None,
) -> io.TextIOBase: ...


@overload
def open(  # noqa: A001
    source: Source,
    mode: Literal["r", "rb"],
    /,
    buffer_size: int = 1 << 20,
    *,
    threads: int | None = None,
    encoding: None = None,
    errors: None = None,
    newline: None = None,
) -> io.BufferedReader[BZ2Reader]: ...


@overload
def open(  # noqa: A001
    source: Source,
    threads: int,
    /,
    buffer_size: int = 1 << 20,
    *,
    mode: Literal["r", "rb"] = "rb",
    encoding: None = None,
    errors: None = None,
    newline: None = None,
) -> io.BufferedReader[BZ2Reader]: ...


@overload
def open(  # noqa: A001
    source: Source,
    threads: int,
    /,
    buffer_size: int = 1 << 20,
    *,
    mode: Literal["rt"],
    encoding: str | None = None,
    errors: str | None = None,
    newline: str | None = None,
) -> io.TextIOBase: ...


@overload
def open(  # noqa: A001
    source: Source,
    mode_or_threads: None = None,
    /,
    buffer_size: int = 1 << 20,
    *,
    mode: Literal["r", "rb"] = "rb",
    threads: int | None = None,
    encoding: None = None,
    errors: None = None,
    newline: None = None,
) -> io.BufferedReader[BZ2Reader]: ...


@overload
def open(  # noqa: A001
    source: Source,
    mode_or_threads: None = None,
    /,
    buffer_size: int = 1 << 20,
    *,
    mode: Literal["rt"],
    threads: int | None = None,
    encoding: str | None = None,
    errors: str | None = None,
    newline: str | None = None,
) -> io.TextIOBase: ...


def open(  # noqa: A001
    source: Source,
    mode_or_threads: str | int | None = None,
    buffer_size: int = 1 << 20,
    *,
    mode: str | None = None,
    threads: int | None = None,
    encoding: str | None = None,
    errors: str | None = None,
    newline: str | None = None,
) -> io.BufferedReader[BZ2Reader] | io.TextIOBase:
    r"""Open a .bz2 file for reading, decoded as it is read.

    Supports both binary mode (``"rb"`` / ``"r"``, default) and text mode (``"rt"``).
    For UTF-8 strict text mode with universal or LF newlines, lines and full reads
    decode directly from Rust's block buffer without ``io.TextIOWrapper``'s 8 KiB
    re-buffering; other encodings and error handlers fall back to ``io.TextIOWrapper``.

    Parameters
    ----------
    source
        A path, or a binary file object open for reading.
    mode_or_threads
        Either a mode string (``"r"``, ``"rb"``, or ``"rt"``) matching ``bz2.open``,
        or an integer ``threads`` count for backwards compatibility with
        ``mibz2.open(source, threads)``.
    buffer_size
        The buffered reader's buffer, in bytes.
    mode
        Explicit mode string (``"r"``, ``"rb"``, or ``"rt"``).
    threads
        Decoding threads, as for [`BZ2Reader`][mibz2.BZ2Reader].
    encoding
        Text encoding (only valid when ``mode="rt"``).
    errors
        Unicode error handler (only valid when ``mode="rt"``).
    newline
        Newline translation mode (only valid when ``mode="rt"``).

    Returns
    -------
    io.BufferedReader or io.TextIOBase
        In binary mode, a buffered binary file over a [`BZ2Reader`][mibz2.BZ2Reader]
        (its ``raw``), whose ``raw.verified`` says whether the whole input has been read
        and verified. In text mode, a text stream whose ``.buffer.raw.verified`` tracks
        stream verification.

    Examples
    --------
    >>> import bz2, mibz2, tempfile, os
    >>> path = os.path.join(tempfile.mkdtemp(), "a.bz2")
    >>> with bz2.open(path, "wb") as f:
    ...     _ = f.write(b"line one\nline two\n")
    >>> with mibz2.open(path) as f:
    ...     lines = f.readlines()
    ...     verified = f.raw.verified
    >>> lines, verified
    ([b'line one\n', b'line two\n'], True)
    """
    if isinstance(mode_or_threads, str):
        if mode is not None:
            raise TypeError("open() got multiple values for argument 'mode'")
        resolved_mode = mode_or_threads
        resolved_threads = threads
    else:
        if mode_or_threads is not None:
            if threads is not None:
                raise TypeError("open() got multiple values for argument 'threads'")
            resolved_threads = mode_or_threads
        else:
            resolved_threads = threads
        resolved_mode = "rb" if mode is None else mode

    if resolved_mode in ("r", "rb"):
        if encoding is not None:
            raise ValueError("Argument 'encoding' not supported in binary mode")
        if errors is not None:
            raise ValueError("Argument 'errors' not supported in binary mode")
        if newline is not None:
            raise ValueError("Argument 'newline' not supported in binary mode")
        return _BZ2BufferedReader(BZ2Reader(source, resolved_threads), buffer_size)

    if resolved_mode == "rt":
        if newline not in _VALID_NEWLINES:
            raise ValueError(f"illegal newline value: {newline!r}")
        buffered = _BZ2BufferedReader(BZ2Reader(source, resolved_threads), buffer_size)
        enc = _default_encoding() if encoding is None else encoding
        err_mode = "strict" if errors is None else errors
        if _is_utf8(enc) and err_mode == "strict" and newline in _NL_MODES:
            return _BZ2TextReader(buffered, _NL_MODES[newline], enc, err_mode)
        return io.TextIOWrapper(buffered, encoding=encoding, errors=errors, newline=newline)

    raise ValueError(f"Invalid mode: {resolved_mode!r}")
