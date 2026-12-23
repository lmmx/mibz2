# mibz2

mibz2: a fast bzip2 decoder, block-parallel and multi-chain within each block.

- `decompress`: a whole .bz2 in memory, decoded.
- `BZ2Decompressor`: an incremental push decompressor matching `bz2.BZ2Decompressor` semantics.
- `open`: a .bz2 file (a path or a binary file object) read as a buffered binary file (`"rb"`) or UTF-8 text file (`"rt"`), decoded as it is read.

Every block's CRC is checked before any of that block's bytes are returned, and each stream's combined CRC is checked at the stream's end. Bytes read from a stream before its end come from blocks whose own CRCs matched, but the stream as a whole is verified only when a read reaches its end: until then, treat what has been read as provisional (see `BZ2Reader.verified`).

## BZ2Decompressor

```python
BZ2Decompressor()
```

Incremental bzip2 decompressor matching `bz2.BZ2Decompressor` semantics.

### decompress

```python
decompress(data: bytes | bytearray, max_length: int = -1) -> bytes
```

### eof

```python
eof: bool
```

### needs\_input

```python
needs_input: bool
```

### unused\_data

```python
unused_data: bytes
```

## DecodeError

Bases: `ValueError`

The input is not valid bzip2 data.

## decompress

```python
decompress(data: bytes | bytearray, threads: int | None = None) -> bytes
```

Decode a whole .bz2 (its streams one after another), every CRC checked.

It runs on every CPU this process may use, or on `threads`, as the Rust crate's `Plan::for_threads` spends them: a block a worker (past the physical cores on 8 to 10 of them, one a core; on the i9-10900K, one a core but one), or teams of 2 sharing each block (from 11 threads on 11 or more cores, or past the cores on 6 or 7).

Raises:

| Type | Description |
| --- | --- |
| `DecodeError` | When the input is not valid bzip2 data. |

## BZ2Reader

```python
BZ2Reader(source: Source, threads: int | None = None)
```

Bases: `RawIOBase`

A .bz2 file's decoded bytes, read in order (an unbuffered binary file).

Parameters:

| Name | Type | Description | Default |
| --- | --- | --- | --- |
| `source` | `Source` | A path, or a binary file object open for reading (its `read` is called). | *required* |
| `threads` | `int \| None` | Decoding threads: `1` decodes on the reading thread; more decode blocks at once, as the Rust crate's `Plan::for_threads` spends them: worker threads, a block each (past the physical cores on 8 to 10 of them, one a core; on the i9-10900K, one a core but one), or teams of 2 sharing each block (from 11 threads on 11 or more cores, or past the cores on 6 or 7). `None` (the default) asks for every CPU this process may use. | `None` |

Raises:

| Type | Description |
| --- | --- |
| `DecodeError` | From a read, when the input is not valid bzip2 data: a block whose CRC does not match (none of its bytes are returned), a stream whose combined CRC does not match (raised by the read that reaches the stream's end), or a malformed or truncated stream. The error says which block and bit it was found at, which is where decoding failed and need not be where the input was damaged. |

### readable

```python
readable() -> bool
```

True: a reader is readable.

### readinto

```python
readinto(b: Any) -> int
```

Read up to `len(b)` decoded bytes into `b`; 0 at the end (when verified).

### readall

```python
readall() -> bytes
```

Read and return all remaining decoded bytes until EOF.

### read

```python
read(size: int | None = -1) -> bytes
```

Read up to `size` bytes, or all remaining bytes if `size` is negative or `None`.

### readline

```python
readline(size: int | None = -1) -> bytes
```

Read and return one line, or up to `size` bytes if `size >= 0`.

### readlines

```python
readlines(hint: int = -1) -> list[bytes]
```

Read and return a list of lines; stop after `hint` bytes if `hint > 0`.

### verified

```python
verified: bool
```

True once a read has reached the end and every block's and stream's CRC matched.

Until then, the bytes read so far have each passed their block's CRC, but the stream's combined CRC has not yet been checked.

### close

```python
close() -> None
```

Stop decoding (its worker threads stop) and close the reader.

## open

```python
open(
    source: Source,
    mode: Literal["rt"],
    /,
    buffer_size: int = 1 << 20,
    *,
    threads: int | None = None,
    encoding: str | None = None,
    errors: str | None = None,
    newline: str | None = None,
) -> TextIOBase
```

```python
open(
    source: Source,
    mode: Literal["r", "rb"],
    /,
    buffer_size: int = 1 << 20,
    *,
    threads: int | None = None,
    encoding: None = None,
    errors: None = None,
    newline: None = None,
) -> BufferedReader[BZ2Reader]
```

```python
open(
    source: Source,
    threads: int,
    /,
    buffer_size: int = 1 << 20,
    *,
    mode: Literal["r", "rb"] = "rb",
    encoding: None = None,
    errors: None = None,
    newline: None = None,
) -> BufferedReader[BZ2Reader]
```

```python
open(
    source: Source,
    threads: int,
    /,
    buffer_size: int = 1 << 20,
    *,
    mode: Literal["rt"],
    encoding: str | None = None,
    errors: str | None = None,
    newline: str | None = None,
) -> TextIOBase
```

```python
open(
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
) -> BufferedReader[BZ2Reader]
```

```python
open(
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
) -> TextIOBase
```

```python
open(
    source: Source,
    mode_or_threads: str | int | None = None,
    buffer_size: int = 1 << 20,
    *,
    mode: str | None = None,
    threads: int | None = None,
    encoding: str | None = None,
    errors: str | None = None,
    newline: str | None = None,
) -> BufferedReader[BZ2Reader] | TextIOBase
```

Open a .bz2 file for reading, decoded as it is read.

Supports both binary mode (`"rb"` / `"r"`, default) and text mode (`"rt"`). For UTF-8 strict text mode with universal or LF newlines, lines and full reads decode directly from Rust's block buffer without `io.TextIOWrapper`'s 8 KiB re-buffering; other encodings and error handlers fall back to `io.TextIOWrapper`.

Parameters:

| Name | Type | Description | Default |
| --- | --- | --- | --- |
| `source` | `Source` | A path, or a binary file object open for reading. | *required* |
| `mode_or_threads` | `str \| int \| None` | Either a mode string (`"r"`, `"rb"`, or `"rt"`) matching `bz2.open`, or an integer `threads` count for backwards compatibility with `mibz2.open(source, threads)`. | `None` |
| `buffer_size` | `int` | The buffered reader's buffer, in bytes. | `1 << 20` |
| `mode` | `str \| None` | Explicit mode string (`"r"`, `"rb"`, or `"rt"`). | `None` |
| `threads` | `int \| None` | Decoding threads, as for `BZ2Reader`. | `None` |
| `encoding` | `str \| None` | Text encoding (only valid when `mode="rt"`). | `None` |
| `errors` | `str \| None` | Unicode error handler (only valid when `mode="rt"`). | `None` |
| `newline` | `str \| None` | Newline translation mode (only valid when `mode="rt"`). | `None` |

Returns:

| Type | Description |
| --- | --- |
| `BufferedReader or TextIOBase` | In binary mode, a buffered binary file over a `BZ2Reader` (its `raw`), whose `raw.verified` says whether the whole input has been read and verified. In text mode, a text stream whose `.buffer.raw.verified` tracks stream verification. |

Examples:

```pycon
>>> import bz2, mibz2, tempfile, os
>>> path = os.path.join(tempfile.mkdtemp(), "a.bz2")
>>> with bz2.open(path, "wb") as f:
...     _ = f.write(b"line one\nline two\n")
>>> with mibz2.open(path) as f:
...     lines = f.readlines()
...     verified = f.raw.verified
>>> lines, verified
([b'line one\n', b'line two\n'], True)
```
