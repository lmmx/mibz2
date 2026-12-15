//! The Python extension module (feature `python`): `mibz2._mibz2`, wrapped by the
//! `mibz2` package (python/mibz2/)

use std::fs::File;
use std::io::{self, BufRead, Read};
use std::sync::{Arc, Mutex};

use pyo3::create_exception;
use pyo3::exceptions::{PyEOFError, PyOSError, PyValueError};
use pyo3::intern;
use pyo3::prelude::*;
use pyo3::pybacked::PyBackedBytes;
use pyo3::types::{PyBytes, PyList, PyString};

use crate::{bits, block, bwt, BzReader, Error, ErrorKind, Kernels, Scratch};

create_exception!(
    _mibz2,
    DecodeError,
    PyValueError,
    "The input is not valid bzip2 data"
);

/// The worker threads for `threads`: all the CPUs this process may use when `None`
fn threads_or_all(threads: Option<usize>) -> usize {
    threads
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
        .max(1)
}

/// Outputs below this many bytes are copied into a fresh `bytes` as before (`PyBytes::new`);
/// at or above it they take [`bytes_from_vec`]'s handover. Also its step: the most the source
/// and the result hold in common at any moment
const HANDOVER: usize = 4 << 20;

/// `src` written over the start of `dst` (`dst.len() >= src.len()`). Safe code: the loop is
/// recognised as a `memcpy` (as `whole::write_into`)
#[inline]
fn write_into(dst: &mut [std::mem::MaybeUninit<u8>], src: &[u8]) {
    for (d, s) in dst.iter_mut().zip(src) {
        *d = std::mem::MaybeUninit::new(*s);
    }
}

/// `src` moved into `dst` (`dst.len() == src.len()`) from the back, `step` bytes at a time,
/// `src` truncated and shrunk behind each step, so the two hold no more than `step` bytes in
/// common: where the allocator returns a shrunk large allocation's pages (glibc's `realloc`
/// of an `mmap`ped chunk is an `mremap`), the source's pages go as the destination's are
/// faulted in. Every byte of `dst` is written. Safe code (the caller's `dst` may be
/// uninitialised: it is written, never read)
fn move_back_first(dst: &mut [std::mem::MaybeUninit<u8>], mut src: Vec<u8>, step: usize) {
    assert_eq!(dst.len(), src.len());
    let step = step.max(1);
    while !src.is_empty() {
        let end = src.len();
        let at = end.saturating_sub(step);
        write_into(&mut dst[at..end], &src[at..]);
        src.truncate(at);
        if cfg!(all(target_os = "linux", target_env = "gnu")) {
            // (elsewhere a shrinking `realloc` may move the rest: keep it, as before)
            src.shrink_to(at);
        }
    }
}

/// `out` as a Python `bytes`, the GIL detached for the copy and the free. Below
/// [`HANDOVER`] bytes this is `PyBytes::new`. Above it the result is allocated uninitialised
/// and filled by [`move_back_first`], so the output is not held twice over (`PyBytes::new`
/// copies into a second whole buffer, and PyO3's `PyBytes::new_with` zero-fills its buffer,
/// faulting every page, before the source can go)
fn bytes_from_vec(py: Python<'_>, out: Vec<u8>) -> PyResult<Bound<'_, PyBytes>> {
    let n = out.len();
    if n < HANDOVER {
        let bytes = PyBytes::new(py, &out);
        py.detach(|| drop(out));
        return Ok(bytes);
    }
    let len = pyo3::ffi::Py_ssize_t::try_from(n)
        .map_err(|_| pyo3::exceptions::PyOverflowError::new_err("output too large"))?;
    // SAFETY (B5; docs/notebook/2026-12-15-python-uninit-bytes-handover.md):
    // - `PyBytes_FromStringAndSize(NULL, len)` (stable ABI) returns a new reference to a
    //   fresh `bytes` of `len` bytes whose contents are uninitialised, or NULL with an
    //   exception set (`from_owned_ptr_or_err` raises it). Its terminating NUL is set by
    //   CPython. The GIL is held (`py`).
    // - The new object is referenced only by `obj` until this function returns it: no other
    //   code, Python or Rust, can reach it while the GIL is detached below, so writing its
    //   contents there races with nothing. `obj` is not touched inside `detach`.
    // - `PyBytes_AsString` on a `bytes` returns a pointer to its `len` contiguous content
    //   bytes (never NULL for an exact `bytes`), valid while `obj` is alive, which it is for
    //   the whole of `dst`'s use (`dst` ends before `obj` is returned).
    // - `dst` is formed as `[MaybeUninit<u8>]`, so the uninitialised contents are never read
    //   as `u8`; `move_back_first` writes all `len` of them before Python can see `obj`.
    let obj = unsafe {
        Bound::from_owned_ptr_or_err(
            py,
            pyo3::ffi::PyBytes_FromStringAndSize(std::ptr::null(), len),
        )?
        .cast_into_unchecked::<PyBytes>()
    };
    let dst: &mut [std::mem::MaybeUninit<u8>] = unsafe {
        let p = pyo3::ffi::PyBytes_AsString(obj.as_ptr());
        debug_assert!(!p.is_null());
        std::slice::from_raw_parts_mut(p.cast::<std::mem::MaybeUninit<u8>>(), n)
    };
    py.detach(move || move_back_first(dst, out, HANDOVER));
    Ok(obj)
}

fn decode_err(e: Error) -> PyErr {
    match e.kind {
        ErrorKind::Io(_, msg) => PyOSError::new_err(msg),
        _ => DecodeError::new_err(e.to_string()),
    }
}

/// Safe 8-byte SWAR newline (`\n`) search.
#[inline]
fn find_newline(haystack: &[u8]) -> Option<usize> {
    const NL_MASK: u64 = 0x0a0a_0a0a_0a0a_0a0a;
    const LO_BITS: u64 = 0x0101_0101_0101_0101;
    const HI_BITS: u64 = 0x8080_8080_8080_8080;

    let chunks = haystack.chunks_exact(8);
    let rem = chunks.remainder();
    let mut off = 0usize;
    for chunk in chunks {
        let word = u64::from_le_bytes([
            chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
        ]);
        let x = word ^ NL_MASK;
        let has_zero = x.wrapping_sub(LO_BITS) & !x & HI_BITS;
        if has_zero != 0 {
            return Some(off + (has_zero.trailing_zeros() as usize >> 3));
        }
        off += 8;
    }
    for (i, &b) in rem.iter().enumerate() {
        if b == b'\n' {
            return Some(off + i);
        }
    }
    None
}

/// Safe 8-byte SWAR search for the first `\n` or `\r` byte.
#[inline]
fn find_nl_or_cr(haystack: &[u8]) -> Option<usize> {
    const NL_MASK: u64 = 0x0a0a_0a0a_0a0a_0a0a;
    const CR_MASK: u64 = 0x0d0d_0d0d_0d0d_0d0d;
    const LO_BITS: u64 = 0x0101_0101_0101_0101;
    const HI_BITS: u64 = 0x8080_8080_8080_8080;

    let chunks = haystack.chunks_exact(8);
    let rem = chunks.remainder();
    let mut off = 0usize;
    for chunk in chunks {
        let word = u64::from_le_bytes([
            chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
        ]);
        let xn = word ^ NL_MASK;
        let xc = word ^ CR_MASK;
        let has_zero =
            ((xn.wrapping_sub(LO_BITS) & !xn) | (xc.wrapping_sub(LO_BITS) & !xc)) & HI_BITS;
        if has_zero != 0 {
            return Some(off + (has_zero.trailing_zeros() as usize >> 3));
        }
        off += 8;
    }
    for (i, &b) in rem.iter().enumerate() {
        if b == b'\n' || b == b'\r' {
            return Some(off + i);
        }
    }
    None
}

/// Safe 8-byte SWAR search for the first `\r` byte.
#[inline]
fn find_cr(haystack: &[u8]) -> Option<usize> {
    const CR_MASK: u64 = 0x0d0d_0d0d_0d0d_0d0d;
    const LO_BITS: u64 = 0x0101_0101_0101_0101;
    const HI_BITS: u64 = 0x8080_8080_8080_8080;

    let chunks = haystack.chunks_exact(8);
    let rem = chunks.remainder();
    let mut off = 0usize;
    for chunk in chunks {
        let word = u64::from_le_bytes([
            chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
        ]);
        let xc = word ^ CR_MASK;
        let has_zero = xc.wrapping_sub(LO_BITS) & !xc & HI_BITS;
        if has_zero != 0 {
            return Some(off + (has_zero.trailing_zeros() as usize >> 3));
        }
        off += 8;
    }
    for (i, &b) in rem.iter().enumerate() {
        if b == b'\r' {
            return Some(off + i);
        }
    }
    None
}

/// Translate `\r\n` and standalone `\r` to `\n` in place.
fn translate_cr_in_place(buf: &mut Vec<u8>) {
    let Some(first) = find_cr(buf) else {
        return;
    };
    let len = buf.len();
    let mut r = first;
    let mut w = first;
    while r < len {
        let b = buf[r];
        if b == b'\r' {
            buf[w] = b'\n';
            w += 1;
            r += 1;
            if r < len && buf[r] == b'\n' {
                r += 1;
            }
        } else {
            buf[w] = b;
            w += 1;
            r += 1;
        }
    }
    buf.truncate(w);
}

/// Convert validated UTF-8 bytes directly into a Python `str` (`abi3-py310`, zero `unsafe`).
/// Invalid UTF-8 delegates to CPython's `bytes.decode("utf-8", "strict")` so the raised
/// `UnicodeDecodeError` carries identical `.object`, `.start`, `.end`, and `.reason`.
#[inline]
fn utf8_to_pystring<'py>(py: Python<'py>, bytes: &[u8]) -> PyResult<Bound<'py, PyString>> {
    match std::str::from_utf8(bytes) {
        Ok(s) => Ok(PyString::new(py, s)),
        Err(_) => {
            let obj =
                PyBytes::new(py, bytes).call_method1(intern!(py, "decode"), ("utf-8", "strict"))?;
            Ok(obj.cast_into::<PyString>()?)
        }
    }
}

/// Compute the byte prefix of `slice` containing up to `max_chars` UTF-8 scalar values
/// (treating `\r\n` as one character when `translate_cr` is true, and stopping cleanly before
/// any incomplete trailing UTF-8 sequence or trailing `\r` if `more_follows` is true).
/// Returns `(bytes_consumed, chars_emitted, needs_cr_translation)`.
fn utf8_take_chars(
    slice: &[u8],
    max_chars: usize,
    translate_cr: bool,
    more_follows: bool,
) -> (usize, usize, bool) {
    // Fast ASCII path when no CR translation is needed (or no CR in prefix).
    let check_len = slice.len().min(max_chars);
    if slice[..check_len].is_ascii() && (!translate_cr || find_cr(&slice[..check_len]).is_none()) {
        return (check_len, check_len, false);
    }

    let mut pos = 0usize;
    let mut chars = 0usize;
    let mut has_cr = false;
    while pos < slice.len() && chars < max_chars {
        let b = slice[pos];
        if b < 0x80 {
            if translate_cr && b == b'\r' {
                if pos + 1 < slice.len() {
                    has_cr = true;
                    pos += if slice[pos + 1] == b'\n' { 2 } else { 1 };
                    chars += 1;
                    continue;
                }
                if more_follows {
                    break;
                }
                has_cr = true;
                pos += 1;
                chars += 1;
                continue;
            }
            pos += 1;
            chars += 1;
            continue;
        }
        // Multi-byte UTF-8 lead byte width (2..=4); invalid lead/continuation bytes advance 1
        // so `utf8_to_pystring` raises the exact CPython `UnicodeDecodeError`.
        let width = if b & 0xE0 == 0xC0 {
            2
        } else if b & 0xF0 == 0xE0 {
            3
        } else if b & 0xF8 == 0xF0 {
            4
        } else {
            1
        };
        if pos + width > slice.len() {
            if more_follows {
                break;
            }
            pos = slice.len();
            chars += 1;
            break;
        }
        pos += width;
        chars += 1;
    }
    (pos, chars, has_cr)
}

/// Retry `fill_buf` across `Interrupted` (non-blocking Python sources returning `None`),
/// returning the number of available bytes (`0` at EOF).
fn fill_buf_len<R: Read>(reader: &mut BzReader<R>) -> io::Result<usize> {
    loop {
        match reader.fill_buf() {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Ok(avail) => return Ok(avail.len()),
            Err(e) => return Err(e),
        }
    }
}

/// A Python binary file object (its `read`) as a `Read`. A Python exception it raises is
/// kept, and raised again in place of the `io::Error` it became
struct PyFile {
    obj: Py<PyAny>,
    raised: Arc<Mutex<Option<PyErr>>>,
}

impl Read for PyFile {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        Python::attach(|py| {
            let res = self
                .obj
                .call_method1(py, intern!(py, "read"), (buf.len(),))
                .and_then(|chunk| {
                    let chunk = chunk.bind(py);
                    if chunk.is_none() {
                        // a non-blocking file with nothing to read yet: read again
                        return Ok(None);
                    }
                    let data: PyBackedBytes = chunk.extract()?;
                    let n = data.len();
                    if n > buf.len() {
                        return Err(PyValueError::new_err(format!(
                            "read({}) returned {n} bytes",
                            buf.len()
                        )));
                    }
                    buf[..n].copy_from_slice(&data);
                    Ok(Some(n))
                });
            match res {
                Ok(Some(n)) => Ok(n),
                Ok(None) => Err(io::Error::new(io::ErrorKind::Interrupted, "no data yet")),
                Err(e) => {
                    *self.raised.lock().unwrap_or_else(|x| x.into_inner()) = Some(e);
                    Err(io::Error::other("the source's read raised an exception"))
                }
            }
        })
    }
}

type Source = Box<dyn Read + Send>;

struct ReaderState {
    reader: BzReader<Source>,
    /// Number of unread bytes currently buffered inside `reader` from the last
    /// `fill_buf`. While `avail_rem > 0`, `reader.fill_buf()` returns those bytes
    /// immediately without I/O, decoding, or blocking, so the GIL need not be detached.
    avail_rem: usize,
}

#[derive(Clone)]
struct SharedReader {
    inner: Arc<Mutex<Option<ReaderState>>>,
    raised: Arc<Mutex<Option<PyErr>>>,
    finished: Arc<Mutex<bool>>,
}

impl SharedReader {
    fn map_io_err(&self, e: io::Error) -> PyErr {
        if let Some(err) = self.raised.lock().unwrap_or_else(|x| x.into_inner()).take() {
            return err;
        }
        match e.into_inner().map(|inner| inner.downcast::<Error>()) {
            Some(Ok(err)) => decode_err(*err),
            Some(Err(other)) => PyOSError::new_err(other.to_string()),
            None => PyOSError::new_err("reading the input failed"),
        }
    }

    #[inline]
    fn ensure_buf(&self, py: Python<'_>, state: &mut ReaderState) -> PyResult<usize> {
        if state.avail_rem > 0 {
            return Ok(state.avail_rem);
        }
        let n = py
            .detach(|| fill_buf_len(&mut state.reader))
            .map_err(|e| self.map_io_err(e))?;
        state.avail_rem = n;
        if n == 0 {
            *self.finished.lock().unwrap_or_else(|x| x.into_inner()) = true;
        }
        Ok(n)
    }
}

/// The decoder behind `mibz2.BZ2Reader`: a .bz2 file's decoded bytes, read in order
#[pyclass(module = "mibz2._mibz2")]
struct Reader {
    shared: SharedReader,
    default_read1: usize,
}

impl Reader {
    #[inline]
    fn map_io_err(&self, e: io::Error) -> PyErr {
        self.shared.map_io_err(e)
    }

    #[inline]
    fn ensure_buf(&self, py: Python<'_>, state: &mut ReaderState) -> PyResult<usize> {
        self.shared.ensure_buf(py, state)
    }

    fn readline_inner<'py>(
        &self,
        py: Python<'py>,
        state: &mut ReaderState,
        limit: Option<usize>,
    ) -> PyResult<Option<Bound<'py, PyBytes>>> {
        if limit == Some(0) {
            return Ok(Some(PyBytes::new(py, &[])));
        }
        let avail_len = self.ensure_buf(py, state)?;
        if avail_len == 0 {
            return Ok(None);
        }
        // Fast path: line ends (or hits `limit`) inside the currently decoded block.
        let avail = state.reader.fill_buf().map_err(|e| self.map_io_err(e))?;
        let max_take = limit.map_or(avail.len(), |l| avail.len().min(l));
        if let Some(pos) = find_newline(&avail[..max_take]) {
            let take = pos + 1;
            let bytes = PyBytes::new(py, &avail[..take]);
            state.reader.consume(take);
            state.avail_rem -= take;
            return Ok(Some(bytes));
        }
        if limit == Some(max_take) {
            let bytes = PyBytes::new(py, &avail[..max_take]);
            state.reader.consume(max_take);
            state.avail_rem -= max_take;
            return Ok(Some(bytes));
        }

        // Slow path: line spans a decoded block boundary.
        let mut line = Vec::with_capacity(max_take.saturating_mul(2).min(1 << 20));
        line.extend_from_slice(&avail[..max_take]);
        state.reader.consume(max_take);
        state.avail_rem = 0;

        let mut rem_limit = limit.map(|l| l - max_take);
        loop {
            let next_len = self.ensure_buf(py, state)?;
            if next_len == 0 {
                break;
            }
            let avail = state.reader.fill_buf().map_err(|e| self.map_io_err(e))?;
            let max_take = rem_limit.map_or(avail.len(), |l| avail.len().min(l));
            if let Some(pos) = find_newline(&avail[..max_take]) {
                let take = pos + 1;
                line.extend_from_slice(&avail[..take]);
                state.reader.consume(take);
                state.avail_rem -= take;
                break;
            }
            line.extend_from_slice(&avail[..max_take]);
            state.reader.consume(max_take);
            state.avail_rem -= max_take;
            if let Some(ref mut r) = rem_limit {
                *r -= max_take;
                if *r == 0 {
                    break;
                }
            }
        }
        Ok(Some(PyBytes::new(py, &line)))
    }
}

#[pymethods]
impl Reader {
    /// `source`: a path (str, from os.fspath) or a binary file object. `threads`: 1
    /// decodes on the reading thread; more, that many blocks at once on worker threads
    #[new]
    #[pyo3(signature = (source, threads=None, buffer_size=1048576))]
    fn new(
        source: &Bound<'_, PyAny>,
        threads: Option<usize>,
        buffer_size: usize,
    ) -> PyResult<Self> {
        let raised = Arc::new(Mutex::new(None));
        let src: Source = match source.extract::<String>() {
            Ok(path) => {
                Box::new(File::open(&path).map_err(|e| PyOSError::new_err(format!("{path}: {e}")))?)
            }
            Err(_) => Box::new(PyFile {
                obj: source.clone().unbind(),
                raised: Arc::clone(&raised),
            }),
        };
        let threads = threads_or_all(threads);
        let reader = if threads == 1 {
            BzReader::new(src)
        } else {
            BzReader::parallel(src, threads)
        };
        Ok(Reader {
            shared: SharedReader {
                inner: Arc::new(Mutex::new(Some(ReaderState {
                    reader,
                    avail_rem: 0,
                }))),
                raised,
                finished: Arc::new(Mutex::new(false)),
            },
            default_read1: buffer_size.max(1),
        })
    }

    /// Up to `size` decoded bytes from at most one decoded block; empty at EOF, once
    /// every stream's CRC has been checked
    fn read<'py>(&self, py: Python<'py>, size: usize) -> PyResult<Bound<'py, PyBytes>> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|x| x.into_inner());
        let state = guard
            .as_mut()
            .ok_or_else(|| PyValueError::new_err("I/O operation on closed file"))?;
        if size == 0 {
            if state.avail_rem > 0 {
                return Ok(PyBytes::new(py, &[]));
            }
            let res = py.detach(|| loop {
                match state.reader.read(&mut []) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    other => break other,
                }
            });
            return match res {
                Ok(_) => Ok(PyBytes::new(py, &[])),
                Err(e) => Err(self.map_io_err(e)),
            };
        }
        let avail_len = self.ensure_buf(py, state)?;
        if avail_len == 0 {
            return Ok(PyBytes::new(py, &[]));
        }
        let avail = state.reader.fill_buf().map_err(|e| self.map_io_err(e))?;
        let n = size.min(avail.len());
        let bytes = PyBytes::new(py, &avail[..n]);
        state.reader.consume(n);
        state.avail_rem -= n;
        Ok(bytes)
    }

    /// `io.BufferedReader.read1(size=-1)` directly in C: up to `size` bytes (or `buffer_size`
    /// when `size < 0`) from at most one decoded block.
    #[pyo3(signature = (size=-1))]
    fn read1<'py>(&self, py: Python<'py>, size: isize) -> PyResult<Bound<'py, PyBytes>> {
        let sz = if size < 0 {
            self.default_read1
        } else {
            size as usize
        };
        self.read(py, sz)
    }

    /// Read up to `size` decoded bytes, looping across blocks until `size` bytes are
    /// gathered or EOF is reached (matching `io.BufferedReader.read(size)` semantics)
    fn read_full<'py>(&self, py: Python<'py>, size: usize) -> PyResult<Bound<'py, PyBytes>> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|x| x.into_inner());
        let state = guard
            .as_mut()
            .ok_or_else(|| PyValueError::new_err("I/O operation on closed file"))?;
        if size == 0 {
            if state.avail_rem > 0 {
                return Ok(PyBytes::new(py, &[]));
            }
            let res = py.detach(|| loop {
                match state.reader.read(&mut []) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    other => break other,
                }
            });
            return match res {
                Ok(_) => Ok(PyBytes::new(py, &[])),
                Err(e) => Err(self.map_io_err(e)),
            };
        }
        let avail_len = self.ensure_buf(py, state)?;
        if avail_len == 0 {
            return Ok(PyBytes::new(py, &[]));
        }
        if avail_len >= size {
            let avail = state.reader.fill_buf().map_err(|e| self.map_io_err(e))?;
            let bytes = PyBytes::new(py, &avail[..size]);
            state.reader.consume(size);
            state.avail_rem -= size;
            return Ok(bytes);
        }

        // Cross-block read: gather up to `size` bytes in one GIL-detached loop.
        let (out, eof, rem_avail) = py
            .detach(|| -> io::Result<(Vec<u8>, bool, usize)> {
                let mut out = Vec::with_capacity(size.min(8 << 20));
                let mut eof = false;
                let mut rem_avail = 0usize;
                while out.len() < size {
                    let avail = match state.reader.fill_buf() {
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                        Ok(a) => a,
                        Err(e) => return Err(e),
                    };
                    if avail.is_empty() {
                        eof = true;
                        rem_avail = 0;
                        break;
                    }
                    let want = (size - out.len()).min(avail.len());
                    rem_avail = avail.len() - want;
                    out.extend_from_slice(&avail[..want]);
                    state.reader.consume(want);
                }
                Ok((out, eof, rem_avail))
            })
            .map_err(|e| self.map_io_err(e))?;

        state.avail_rem = rem_avail;
        if eof {
            *self
                .shared
                .finished
                .lock()
                .unwrap_or_else(|x| x.into_inner()) = true;
        }
        bytes_from_vec(py, out)
    }

    /// Return buffered bytes without advancing the stream position (at least 1 byte
    /// unless EOF)
    #[pyo3(signature = (size=0))]
    fn peek<'py>(&self, py: Python<'py>, size: usize) -> PyResult<Bound<'py, PyBytes>> {
        let _ = size;
        let mut guard = self.shared.inner.lock().unwrap_or_else(|x| x.into_inner());
        let state = guard
            .as_mut()
            .ok_or_else(|| PyValueError::new_err("I/O operation on closed file"))?;
        let avail_len = self.ensure_buf(py, state)?;
        if avail_len == 0 {
            return Ok(PyBytes::new(py, &[]));
        }
        let avail = state.reader.fill_buf().map_err(|e| self.map_io_err(e))?;
        Ok(PyBytes::new(py, avail))
    }

    /// Read and return one line (ending in `\n`), or up to `size` bytes if `size >= 0`
    #[pyo3(signature = (size=None))]
    fn readline<'py>(&self, py: Python<'py>, size: Option<isize>) -> PyResult<Bound<'py, PyBytes>> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|x| x.into_inner());
        let state = guard
            .as_mut()
            .ok_or_else(|| PyValueError::new_err("I/O operation on closed file"))?;
        let limit = match size {
            None => None,
            Some(n) if n < 0 => None,
            Some(n) => Some(n as usize),
        };
        match self.readline_inner(py, state, limit)? {
            Some(line) => Ok(line),
            None => Ok(PyBytes::new(py, &[])),
        }
    }

    /// Read and return a list of lines; stop once at least `hint` bytes have been read if
    /// `hint > 0`. Scans each decoded block in a tight inner loop (one consume per block)
    #[pyo3(signature = (hint=None))]
    fn readlines<'py>(&self, py: Python<'py>, hint: Option<isize>) -> PyResult<Bound<'py, PyList>> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|x| x.into_inner());
        let state = guard
            .as_mut()
            .ok_or_else(|| PyValueError::new_err("I/O operation on closed file"))?;
        let limit_bytes = match hint {
            Some(n) if n > 0 => Some(n as usize),
            _ => None,
        };
        let list = PyList::empty(py);
        let mut total = 0usize;
        let mut carry: Vec<u8> = Vec::new();
        loop {
            let avail_len = self.ensure_buf(py, state)?;
            if avail_len == 0 {
                if !carry.is_empty() {
                    list.append(PyBytes::new(py, &carry))?;
                }
                break;
            }
            let avail = state.reader.fill_buf().map_err(|e| self.map_io_err(e))?;
            let mut pos = 0usize;
            let mut hit_hint = false;
            while pos < avail.len() {
                if let Some(rel) = find_newline(&avail[pos..]) {
                    let end = pos + rel + 1;
                    let line_len;
                    if carry.is_empty() {
                        let slice = &avail[pos..end];
                        line_len = slice.len();
                        list.append(PyBytes::new(py, slice))?;
                    } else {
                        carry.extend_from_slice(&avail[pos..end]);
                        line_len = carry.len();
                        list.append(PyBytes::new(py, &carry))?;
                        carry.clear();
                    }
                    pos = end;
                    total = total.saturating_add(line_len);
                    if let Some(h) = limit_bytes {
                        if total >= h {
                            hit_hint = true;
                            break;
                        }
                    }
                } else {
                    carry.extend_from_slice(&avail[pos..]);
                    pos = avail.len();
                    break;
                }
            }
            state.reader.consume(pos);
            state.avail_rem -= pos;
            if hit_hint {
                break;
            }
        }
        Ok(list)
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyBytes>>> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|x| x.into_inner());
        let state = guard
            .as_mut()
            .ok_or_else(|| PyValueError::new_err("I/O operation on closed file"))?;
        self.readline_inner(py, state, None)
    }

    /// True once the reader has reached the end and every block's and stream's CRC
    /// matched
    #[getter]
    fn verified(&self) -> bool {
        *self
            .shared
            .finished
            .lock()
            .unwrap_or_else(|x| x.into_inner())
    }

    /// Stop decoding (its worker threads stop) and drop the source
    fn close(&self, py: Python<'_>) {
        let state = self
            .shared
            .inner
            .lock()
            .unwrap_or_else(|x| x.into_inner())
            .take();
        py.detach(|| drop(state));
    }
}

/// Newline handling modes for `TextReader` (UTF-8 strict, `abi3-py310`, zero `unsafe`).
const NL_TRANSLATE: u8 = 0; // newline=None: \n, \r\n, \r -> \n
const NL_KEEP: u8 = 1; // newline="": \n, \r\n, \r kept untranslated
const NL_LF_ONLY: u8 = 2; // newline="\n": split only on \n, no translation

/// Direct Rust UTF-8 strict text reader wrapping a `Reader`.
///
/// Decodes lines and whole-stream text straight from `BzReader::fill_buf()` into
/// `PyString` (`PyUnicode_FromStringAndSize` under `abi3-py310`, zero `unsafe`), avoiding
/// `io.TextIOWrapper`'s 8 KiB `read1()` chunking, intermediate `PyBytes`, and double-copy
/// `decoded_chars` buffers.
#[pyclass(module = "mibz2._mibz2")]
struct TextReader {
    shared: SharedReader,
    nl_mode: u8,
}

impl TextReader {
    /// Read one UTF-8 line with no character limit (the hot path for `__next__` and `readline()`).
    fn readline_unbounded<'py>(
        &self,
        py: Python<'py>,
        state: &mut ReaderState,
    ) -> PyResult<Option<Bound<'py, PyString>>> {
        let avail_len = self.shared.ensure_buf(py, state)?;
        if avail_len == 0 {
            return Ok(None);
        }
        let avail = state
            .reader
            .fill_buf()
            .map_err(|e| self.shared.map_io_err(e))?;

        // Fast path: line terminates inside the currently decoded block.
        let hit = if self.nl_mode == NL_LF_ONLY {
            find_newline(avail)
        } else {
            find_nl_or_cr(avail)
        };
        if let Some(pos) = hit {
            let b = avail[pos];
            if b == b'\n' {
                let take = pos + 1;
                let s = utf8_to_pystring(py, &avail[..take])?;
                state.reader.consume(take);
                state.avail_rem -= take;
                return Ok(Some(s));
            }
            // Hit `\r` in NL_TRANSLATE or NL_KEEP.
            if pos + 1 < avail.len() {
                let is_crlf = avail[pos + 1] == b'\n';
                let take = pos + if is_crlf { 2 } else { 1 };
                let s = if self.nl_mode == NL_KEEP {
                    utf8_to_pystring(py, &avail[..take])?
                } else {
                    let mut tmp = Vec::with_capacity(pos + 1);
                    tmp.extend_from_slice(&avail[..pos]);
                    tmp.push(b'\n');
                    utf8_to_pystring(py, &tmp)?
                };
                state.reader.consume(take);
                state.avail_rem -= take;
                return Ok(Some(s));
            }
            // `\r` sits on the exact last byte of the decoded block: peek the next block for `\n`.
            let mut line = Vec::with_capacity(pos + 2);
            line.extend_from_slice(&avail[..pos]);
            {
                let alen = avail.len();
                state.reader.consume(alen);
            }
            state.avail_rem = 0;
            let next_len = self.shared.ensure_buf(py, state)?;
            let mut saw_lf = false;
            if next_len > 0 {
                let next_avail = state
                    .reader
                    .fill_buf()
                    .map_err(|e| self.shared.map_io_err(e))?;
                if next_avail[0] == b'\n' {
                    saw_lf = true;
                    state.reader.consume(1);
                    state.avail_rem -= 1;
                }
            }
            if self.nl_mode == NL_TRANSLATE {
                line.push(b'\n');
            } else {
                line.push(b'\r');
                if saw_lf {
                    line.push(b'\n');
                }
            }
            return Ok(Some(utf8_to_pystring(py, &line)?));
        }

        // Slow path: line spans a decoded block boundary.
        let mut line = Vec::with_capacity(avail.len().saturating_mul(2).min(1 << 20));
        line.extend_from_slice(avail);
        {
            let alen = avail.len();
            state.reader.consume(alen);
        }
        state.avail_rem = 0;

        loop {
            let next_len = self.shared.ensure_buf(py, state)?;
            if next_len == 0 {
                break;
            }
            let avail = state
                .reader
                .fill_buf()
                .map_err(|e| self.shared.map_io_err(e))?;
            let hit = if self.nl_mode == NL_LF_ONLY {
                find_newline(avail)
            } else {
                find_nl_or_cr(avail)
            };
            if let Some(pos) = hit {
                let b = avail[pos];
                if b == b'\n' {
                    let take = pos + 1;
                    line.extend_from_slice(&avail[..take]);
                    state.reader.consume(take);
                    state.avail_rem -= take;
                    break;
                }
                if pos + 1 < avail.len() {
                    let is_crlf = avail[pos + 1] == b'\n';
                    let take = pos + if is_crlf { 2 } else { 1 };
                    if self.nl_mode == NL_TRANSLATE {
                        line.extend_from_slice(&avail[..pos]);
                        line.push(b'\n');
                    } else {
                        line.extend_from_slice(&avail[..take]);
                    }
                    state.reader.consume(take);
                    state.avail_rem -= take;
                    break;
                }
                // `\r` on last byte of block.
                line.extend_from_slice(&avail[..pos]);
                {
                    let alen = avail.len();
                    state.reader.consume(alen);
                }
                state.avail_rem = 0;
                let peek_len = self.shared.ensure_buf(py, state)?;
                let mut saw_lf = false;
                if peek_len > 0 {
                    let peek_avail = state
                        .reader
                        .fill_buf()
                        .map_err(|e| self.shared.map_io_err(e))?;
                    if peek_avail[0] == b'\n' {
                        saw_lf = true;
                        state.reader.consume(1);
                        state.avail_rem -= 1;
                    }
                }
                if self.nl_mode == NL_TRANSLATE {
                    line.push(b'\n');
                } else {
                    line.push(b'\r');
                    if saw_lf {
                        line.push(b'\n');
                    }
                }
                break;
            }
            line.extend_from_slice(avail);
            {
                let alen = avail.len();
                state.reader.consume(alen);
            }
            state.avail_rem = 0;
        }
        Ok(Some(utf8_to_pystring(py, &line)?))
    }

    /// Read at most `max_chars` Unicode characters, stopping early at a line terminator if
    /// `stop_at_nl` is true. Never splits a multi-byte UTF-8 sequence across block boundaries.
    fn read_bounded_chars<'py>(
        &self,
        py: Python<'py>,
        state: &mut ReaderState,
        max_chars: usize,
        stop_at_nl: bool,
    ) -> PyResult<Bound<'py, PyString>> {
        if max_chars == 0 {
            return Ok(PyString::new(py, ""));
        }
        let avail_len = self.shared.ensure_buf(py, state)?;
        if avail_len == 0 {
            return Ok(PyString::new(py, ""));
        }

        let translate_cr = self.nl_mode == NL_TRANSLATE;
        // Fast single-block ASCII path when `stop_at_nl` is false.
        if !stop_at_nl {
            let avail = state
                .reader
                .fill_buf()
                .map_err(|e| self.shared.map_io_err(e))?;
            if avail.len() >= max_chars {
                let prefix = &avail[..max_chars];
                if prefix.is_ascii() && (!translate_cr || find_cr(prefix).is_none()) {
                    let s = utf8_to_pystring(py, prefix)?;
                    state.reader.consume(max_chars);
                    state.avail_rem -= max_chars;
                    return Ok(s);
                }
            }
        }

        let mut out: Vec<u8> = Vec::with_capacity(max_chars.min(64 << 10));
        let mut chars_left = max_chars;
        // Pending incomplete UTF-8 lead bytes (<= 3) or trailing `\r` (1 byte) from previous block.
        let mut pending: [u8; 4] = [0; 4];
        let mut pend_len = 0usize;

        while chars_left > 0 {
            let next_len = self.shared.ensure_buf(py, state)?;
            if next_len == 0 {
                if pend_len > 0 {
                    if translate_cr && pend_len == 1 && pending[0] == b'\r' {
                        out.push(b'\n');
                    } else {
                        out.extend_from_slice(&pending[..pend_len]);
                    }
                }
                break;
            }
            let avail = state
                .reader
                .fill_buf()
                .map_err(|e| self.shared.map_io_err(e))?;
            let mut pos = 0usize;

            // Resolve pending trailing `\r` or incomplete UTF-8 sequence from previous block.
            if pend_len > 0 {
                if pending[0] == b'\r' && pend_len == 1 {
                    let saw_lf = avail[0] == b'\n';
                    if translate_cr {
                        if saw_lf {
                            pos = 1;
                        }
                        out.push(b'\n');
                        chars_left -= 1;
                        pend_len = 0;
                        if stop_at_nl || chars_left == 0 {
                            state.reader.consume(pos);
                            state.avail_rem -= pos;
                            break;
                        }
                    } else if self.nl_mode == NL_KEEP {
                        out.push(b'\r');
                        chars_left -= 1;
                        pend_len = 0;
                        if saw_lf && chars_left > 0 {
                            out.push(b'\n');
                            pos = 1;
                            chars_left -= 1;
                        }
                        if stop_at_nl || chars_left == 0 {
                            state.reader.consume(pos);
                            state.avail_rem -= pos;
                            break;
                        }
                    }
                } else {
                    let b0 = pending[0];
                    let width: usize = if b0 & 0xE0 == 0xC0 {
                        2
                    } else if b0 & 0xF0 == 0xE0 {
                        3
                    } else if b0 & 0xF8 == 0xF0 {
                        4
                    } else {
                        1
                    };
                    let need = width.saturating_sub(pend_len);
                    let take = need.min(avail.len());
                    pending[pend_len..pend_len + take].copy_from_slice(&avail[..take]);
                    pend_len += take;
                    pos += take;
                    if pend_len == width {
                        out.extend_from_slice(&pending[..pend_len]);
                        pend_len = 0;
                        chars_left -= 1;
                        if chars_left == 0 {
                            state.reader.consume(pos);
                            state.avail_rem -= pos;
                            break;
                        }
                    } else {
                        state.reader.consume(pos);
                        state.avail_rem -= pos;
                        continue;
                    }
                }
            }

            let slice = &avail[pos..];
            if slice.is_empty() {
                state.reader.consume(pos);
                state.avail_rem -= pos;
                continue;
            }

            if stop_at_nl {
                let hit = if self.nl_mode == NL_LF_ONLY {
                    find_newline(slice)
                } else {
                    find_nl_or_cr(slice)
                };
                let search_end = hit.map_or(slice.len(), |p| p + 1);
                let sub = &slice[..search_end];
                let more = hit.is_none();
                let (used, got_chars, has_cr) =
                    utf8_take_chars(sub, chars_left, translate_cr, more);

                if used < sub.len() {
                    // Either hit `chars_left` before the terminator, or hit an incomplete
                    // trailing sequence / trailing `\r` at the end of `avail`.
                    if got_chars == chars_left {
                        let start = out.len();
                        out.extend_from_slice(&sub[..used]);
                        if has_cr {
                            let mut tail = out.split_off(start);
                            translate_cr_in_place(&mut tail);
                            out.extend_from_slice(&tail);
                        }
                        state.reader.consume(pos + used);
                        state.avail_rem -= pos + used;
                        break;
                    }
                    // Trailing incomplete UTF-8 or `\r` at block end.
                    let start = out.len();
                    out.extend_from_slice(&sub[..used]);
                    if has_cr {
                        let mut tail = out.split_off(start);
                        translate_cr_in_place(&mut tail);
                        out.extend_from_slice(&tail);
                    }
                    let rem = &sub[used..];
                    pending[..rem.len()].copy_from_slice(rem);
                    pend_len = rem.len();
                    chars_left -= got_chars;
                    {
                        let alen = avail.len();
                        state.reader.consume(alen);
                    }
                    state.avail_rem = 0;
                    continue;
                }

                // Consumed all of `sub` (`used == search_end`).
                if let Some(p) = hit {
                    let term = slice[p];
                    if term == b'\n' {
                        let start = out.len();
                        out.extend_from_slice(sub);
                        if has_cr {
                            let mut tail = out.split_off(start);
                            translate_cr_in_place(&mut tail);
                            out.extend_from_slice(&tail);
                        }
                        state.reader.consume(pos + search_end);
                        state.avail_rem -= pos + search_end;
                        break;
                    }
                    // `term == b'\r'` (in NL_TRANSLATE or NL_KEEP).
                    if p + 1 < slice.len() {
                        let is_crlf = slice[p + 1] == b'\n';
                        if translate_cr {
                            // `utf8_take_chars` already counted `\r` as 1 char; absorb `\n` too.
                            let start = out.len();
                            out.extend_from_slice(&slice[..p]);
                            out.push(b'\n');
                            if has_cr {
                                let mut tail = out.split_off(start);
                                translate_cr_in_place(&mut tail);
                                out.extend_from_slice(&tail);
                            }
                            let advance = p + if is_crlf { 2 } else { 1 };
                            state.reader.consume(pos + advance);
                            state.avail_rem -= pos + advance;
                            break;
                        }
                        // NL_KEEP: keep `\r`, plus `\n` if `is_crlf` and `chars_left > got_chars`.
                        out.extend_from_slice(sub);
                        let mut advance = search_end;
                        if is_crlf && got_chars < chars_left {
                            out.push(b'\n');
                            advance += 1;
                        }
                        state.reader.consume(pos + advance);
                        state.avail_rem -= pos + advance;
                        break;
                    }
                    // `\r` on exact last byte of block!
                    if translate_cr {
                        // Emit prefix before `\r`, defer `\r` to next iteration to absorb `\n`.
                        let start = out.len();
                        out.extend_from_slice(&slice[..p]);
                        if has_cr {
                            let mut tail = out.split_off(start);
                            translate_cr_in_place(&mut tail);
                            out.extend_from_slice(&tail);
                        }
                        let prefix_chars = got_chars - 1;
                        chars_left -= prefix_chars;
                        pending[0] = b'\r';
                        pend_len = 1;
                        {
                            let alen = avail.len();
                            state.reader.consume(alen);
                        }
                        state.avail_rem = 0;
                        continue;
                    }
                    // NL_KEEP on exact last byte of block: emit prefix before `\r`, defer `\r`.
                    out.extend_from_slice(&slice[..p]);
                    let prefix_chars = got_chars - 1;
                    chars_left -= prefix_chars;
                    pending[0] = b'\r';
                    pend_len = 1;
                    {
                        let alen = avail.len();
                        state.reader.consume(alen);
                    }
                    state.avail_rem = 0;
                    continue;
                }

                // No terminator in block.
                let start = out.len();
                out.extend_from_slice(sub);
                if has_cr {
                    let mut tail = out.split_off(start);
                    translate_cr_in_place(&mut tail);
                    out.extend_from_slice(&tail);
                }
                chars_left -= got_chars;
                {
                    let alen = avail.len();
                    state.reader.consume(alen);
                }
                state.avail_rem = 0;
            } else {
                let (used, got_chars, has_cr) =
                    utf8_take_chars(slice, chars_left, translate_cr, true);
                let start = out.len();
                out.extend_from_slice(&slice[..used]);
                if has_cr {
                    let mut tail = out.split_off(start);
                    translate_cr_in_place(&mut tail);
                    out.extend_from_slice(&tail);
                }
                chars_left -= got_chars;
                if chars_left == 0 {
                    state.reader.consume(pos + used);
                    state.avail_rem -= pos + used;
                    break;
                }
                let rem = &slice[used..];
                if !rem.is_empty() {
                    pending[..rem.len()].copy_from_slice(rem);
                    pend_len = rem.len();
                }
                {
                    let alen = avail.len();
                    state.reader.consume(alen);
                }
                state.avail_rem = 0;
            }
        }
        utf8_to_pystring(py, &out)
    }
}

#[pymethods]
impl TextReader {
    #[new]
    #[pyo3(signature = (reader, nl_mode=0))]
    fn new(reader: &Bound<'_, Reader>, nl_mode: u8) -> PyResult<Self> {
        if nl_mode > NL_LF_ONLY {
            return Err(PyValueError::new_err("invalid newline mode"));
        }
        let shared = reader.borrow().shared.clone();
        Ok(TextReader { shared, nl_mode })
    }

    #[pyo3(signature = (size=None))]
    fn readline<'py>(
        &self,
        py: Python<'py>,
        size: Option<isize>,
    ) -> PyResult<Bound<'py, PyString>> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|x| x.into_inner());
        let state = guard
            .as_mut()
            .ok_or_else(|| PyValueError::new_err("I/O operation on closed file"))?;
        match size {
            None => match self.readline_unbounded(py, state)? {
                Some(line) => Ok(line),
                None => Ok(PyString::new(py, "")),
            },
            Some(n) if n < 0 => match self.readline_unbounded(py, state)? {
                Some(line) => Ok(line),
                None => Ok(PyString::new(py, "")),
            },
            Some(n) => self.read_bounded_chars(py, state, n as usize, true),
        }
    }

    #[pyo3(signature = (hint=None))]
    fn readlines<'py>(&self, py: Python<'py>, hint: Option<isize>) -> PyResult<Bound<'py, PyList>> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|x| x.into_inner());
        let state = guard
            .as_mut()
            .ok_or_else(|| PyValueError::new_err("I/O operation on closed file"))?;
        let limit_chars = match hint {
            Some(n) if n > 0 => Some(n as usize),
            _ => None,
        };
        let list = PyList::empty(py);
        let mut total_chars = 0usize;
        let mut carry: Vec<u8> = Vec::new();
        let mut pending_cr = false;

        loop {
            let avail_len = self.shared.ensure_buf(py, state)?;
            if avail_len == 0 {
                if pending_cr {
                    carry.push(if self.nl_mode == NL_TRANSLATE {
                        b'\n'
                    } else {
                        b'\r'
                    });
                    list.append(utf8_to_pystring(py, &carry)?)?;
                    carry.clear();
                } else if !carry.is_empty() {
                    list.append(utf8_to_pystring(py, &carry)?)?;
                    carry.clear();
                }
                break;
            }
            let avail = state
                .reader
                .fill_buf()
                .map_err(|e| self.shared.map_io_err(e))?;
            let mut pos = 0usize;
            let mut hit_hint = false;

            if pending_cr {
                pending_cr = false;
                let saw_lf = avail[0] == b'\n';
                if saw_lf {
                    pos = 1;
                }
                if self.nl_mode == NL_TRANSLATE {
                    carry.push(b'\n');
                } else {
                    carry.push(b'\r');
                    if saw_lf {
                        carry.push(b'\n');
                    }
                }
                let s = utf8_to_pystring(py, &carry)?;
                if limit_chars.is_some() {
                    total_chars = total_chars.saturating_add(match std::str::from_utf8(&carry) {
                        Ok(st) if st.is_ascii() => st.len(),
                        Ok(st) => st.chars().count(),
                        Err(_) => carry.len(),
                    });
                }
                list.append(s)?;
                carry.clear();
                if let Some(h) = limit_chars {
                    if total_chars >= h {
                        state.reader.consume(pos);
                        state.avail_rem -= pos;
                        break;
                    }
                }
            }

            while pos < avail.len() {
                let hit = if self.nl_mode == NL_LF_ONLY {
                    find_newline(&avail[pos..])
                } else {
                    find_nl_or_cr(&avail[pos..])
                };
                if let Some(rel) = hit {
                    let hit_idx = pos + rel;
                    let b = avail[hit_idx];
                    if b == b'\n' {
                        let end = hit_idx + 1;
                        let line_bytes: &[u8] = if carry.is_empty() {
                            &avail[pos..end]
                        } else {
                            carry.extend_from_slice(&avail[pos..end]);
                            &carry
                        };
                        let s = utf8_to_pystring(py, line_bytes)?;
                        if limit_chars.is_some() {
                            total_chars =
                                total_chars.saturating_add(match std::str::from_utf8(line_bytes) {
                                    Ok(st) if st.is_ascii() => st.len(),
                                    Ok(st) => st.chars().count(),
                                    Err(_) => line_bytes.len(),
                                });
                        }
                        list.append(s)?;
                        if !carry.is_empty() {
                            carry.clear();
                        }
                        pos = end;
                    } else {
                        // `\r` in NL_TRANSLATE or NL_KEEP.
                        if hit_idx + 1 < avail.len() {
                            let is_crlf = avail[hit_idx + 1] == b'\n';
                            let end = hit_idx + if is_crlf { 2 } else { 1 };
                            let line_bytes: &[u8] = if self.nl_mode == NL_KEEP && carry.is_empty() {
                                &avail[pos..end]
                            } else {
                                if self.nl_mode == NL_TRANSLATE {
                                    carry.extend_from_slice(&avail[pos..hit_idx]);
                                    carry.push(b'\n');
                                } else {
                                    carry.extend_from_slice(&avail[pos..end]);
                                }
                                &carry
                            };
                            let s = utf8_to_pystring(py, line_bytes)?;
                            if limit_chars.is_some() {
                                total_chars = total_chars.saturating_add(
                                    match std::str::from_utf8(line_bytes) {
                                        Ok(st) if st.is_ascii() => st.len(),
                                        Ok(st) => st.chars().count(),
                                        Err(_) => line_bytes.len(),
                                    },
                                );
                            }
                            list.append(s)?;
                            if !carry.is_empty() {
                                carry.clear();
                            }
                            pos = end;
                        } else {
                            carry.extend_from_slice(&avail[pos..hit_idx]);
                            pending_cr = true;
                            pos = avail.len();
                            break;
                        }
                    }
                    if let Some(h) = limit_chars {
                        if total_chars >= h {
                            hit_hint = true;
                            break;
                        }
                    }
                } else {
                    carry.extend_from_slice(&avail[pos..]);
                    pos = avail.len();
                    break;
                }
            }
            state.reader.consume(pos);
            state.avail_rem -= pos;
            if hit_hint {
                break;
            }
        }
        Ok(list)
    }

    #[pyo3(signature = (size=None))]
    fn read<'py>(&self, py: Python<'py>, size: Option<isize>) -> PyResult<Bound<'py, PyString>> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|x| x.into_inner());
        let state = guard
            .as_mut()
            .ok_or_else(|| PyValueError::new_err("I/O operation on closed file"))?;
        if let Some(n) = size {
            if n >= 0 {
                return self.read_bounded_chars(py, state, n as usize, false);
            }
        }
        // Whole-stream text read: gather, translate CR, and validate UTF-8 off the GIL.
        let translate_cr = self.nl_mode == NL_TRANSLATE;
        let out = py
            .detach(|| -> io::Result<Result<String, Vec<u8>>> {
                let mut out = Vec::new();
                loop {
                    let avail = match state.reader.fill_buf() {
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                        Ok(a) => a,
                        Err(e) => return Err(e),
                    };
                    if avail.is_empty() {
                        break;
                    }
                    let n = avail.len();
                    out.extend_from_slice(avail);
                    state.reader.consume(n);
                }
                if translate_cr {
                    translate_cr_in_place(&mut out);
                }
                Ok(String::from_utf8(out).map_err(|e| e.into_bytes()))
            })
            .map_err(|e| self.shared.map_io_err(e))?;

        state.avail_rem = 0;
        *self
            .shared
            .finished
            .lock()
            .unwrap_or_else(|x| x.into_inner()) = true;

        match out {
            Ok(s) => {
                let py_s = PyString::new(py, &s);
                py.detach(|| drop(s));
                Ok(py_s)
            }
            Err(bad) => {
                let res = utf8_to_pystring(py, &bad);
                py.detach(|| drop(bad));
                res
            }
        }
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyString>>> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|x| x.into_inner());
        let state = guard
            .as_mut()
            .ok_or_else(|| PyValueError::new_err("I/O operation on closed file"))?;
        self.readline_unbounded(py, state)
    }
}

struct DecompressorState {
    in_buf: Vec<u8>,
    bit_pos: u64,
    level: Option<u32>,
    combined_crc: u32,
    kernels: Kernels,
    scan_scratch: block::ScanScratch,
    syms: Vec<u16>,
    scratch: Scratch<bwt::Cells>,
    out_buf: Vec<u8>,
    out_pos: usize,
    stream_done: bool,
    trailing: Vec<u8>,
    needs_input: bool,
}

impl DecompressorState {
    fn new() -> Self {
        DecompressorState {
            in_buf: Vec::new(),
            bit_pos: 0,
            level: None,
            combined_crc: 0,
            kernels: Kernels::detect(),
            scan_scratch: block::ScanScratch::default(),
            syms: Vec::new(),
            scratch: Scratch::<bwt::Cells>::default(),
            out_buf: Vec::new(),
            out_pos: 0,
            stream_done: false,
            trailing: Vec::new(),
            needs_input: true,
        }
    }

    fn is_eof(&self) -> bool {
        self.stream_done && self.out_pos == self.out_buf.len()
    }

    fn compact_input(&mut self, force: bool) {
        let consumed = (self.bit_pos / 8) as usize;
        if consumed == 0 {
            return;
        }
        if consumed >= self.in_buf.len() {
            self.in_buf.clear();
            self.bit_pos = 0;
        } else if force || consumed >= 65_536 {
            self.in_buf.drain(..consumed);
            self.bit_pos -= (consumed as u64) * 8;
        }
    }

    /// Decode complete blocks from `in_buf` into `out_buf` until either `out_buf` has at least
    /// `target_avail` unread bytes (when `Some`) or more input is needed or end-of-stream is hit.
    fn pump(&mut self, target_avail: Option<usize>) -> Result<(), ErrorKind> {
        if self.stream_done {
            return Ok(());
        }
        if let Some(lim) = target_avail {
            if self.out_buf.len() - self.out_pos >= lim {
                return Ok(());
            }
        }

        // Parse 4-byte stream header `BZh[1-9]` once available.
        if self.level.is_none() {
            let byte_pos = (self.bit_pos / 8) as usize;
            if self.in_buf.len() - byte_pos < 4 {
                self.needs_input = true;
                return Ok(());
            }
            let h = &self.in_buf[byte_pos..byte_pos + 4];
            if &h[..3] != b"BZh" || !(b'1'..=b'9').contains(&h[3]) {
                return Err(ErrorKind::NotBz2);
            }
            self.level = Some((h[3] - b'0') as u32);
            self.bit_pos += 32;
        }

        let level = self.level.unwrap();
        loop {
            if let Some(lim) = target_avail {
                if self.out_buf.len() - self.out_pos >= lim {
                    self.needs_input = false;
                    self.compact_input(false);
                    return Ok(());
                }
            }
            let mut br = bits::Bits::at(&self.in_buf, self.bit_pos);
            let syms = std::mem::take(&mut self.syms);
            let item = block::read_item_with_scratch(&mut br, level, syms, &mut self.scan_scratch);
            if br.overran() {
                // Incomplete block: recycle `syms` and wait for more input.
                self.syms = match item {
                    Ok(block::Item::Block(b)) => b.syms,
                    Ok(block::Item::End(_)) => Vec::new(),
                    Err((_, s)) => s,
                };
                self.compact_input(true);
                self.needs_input = true;
                return Ok(());
            }
            let next_bit = br.bit_pos();
            match item {
                Ok(block::Item::Block(b)) => {
                    self.bit_pos = next_bit;
                    let crc = crate::decode_block(
                        &b,
                        self.kernels,
                        &mut self.scratch,
                        &mut self.out_buf,
                    )?;
                    self.combined_crc = self.combined_crc.rotate_left(1) ^ crc;
                    self.syms = b.syms;
                    self.compact_input(false);
                }
                Ok(block::Item::End(stored)) => {
                    if self.combined_crc != stored {
                        return Err(ErrorKind::StreamCrc {
                            stored,
                            computed: self.combined_crc,
                        });
                    }
                    let end_byte = next_bit.div_ceil(8) as usize;
                    if end_byte < self.in_buf.len() {
                        self.trailing.extend_from_slice(&self.in_buf[end_byte..]);
                    }
                    self.in_buf.clear();
                    self.bit_pos = 0;
                    self.stream_done = true;
                    self.needs_input = false;
                    return Ok(());
                }
                Err((kind, s)) => {
                    self.syms = s;
                    return Err(kind);
                }
            }
        }
    }
}

/// Incremental push bzip2 decompressor matching `bz2.BZ2Decompressor` semantics
/// (`decompress(data, max_length=-1)`, `eof`, `needs_input`, `unused_data`).
#[pyclass(module = "mibz2._mibz2")]
struct BZ2Decompressor {
    state: Mutex<DecompressorState>,
}

#[pymethods]
impl BZ2Decompressor {
    #[new]
    fn new() -> Self {
        BZ2Decompressor {
            state: Mutex::new(DecompressorState::new()),
        }
    }

    /// Decompress `data` (bytes or bytearray), returning up to `max_length` bytes
    /// (unlimited when `max_length < 0`). Raises `EOFError` once `eof` is `True`.
    #[pyo3(signature = (data, max_length=-1))]
    fn decompress<'py>(
        &self,
        py: Python<'py>,
        data: PyBackedBytes,
        max_length: isize,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let mut guard = self.state.lock().unwrap_or_else(|x| x.into_inner());
        let st: &mut DecompressorState = &mut guard;
        if st.is_eof() {
            return Err(PyEOFError::new_err("End of stream already reached"));
        }
        let input: &[u8] = &data;
        if !input.is_empty() {
            if st.stream_done {
                st.trailing.extend_from_slice(input);
            } else {
                st.in_buf.extend_from_slice(input);
            }
        }
        if max_length == 0 {
            if !st.is_eof() && (st.out_pos < st.out_buf.len() || !st.in_buf.is_empty()) {
                st.needs_input = false;
            }
            return Ok(PyBytes::new(py, &[]));
        }

        let target = if max_length < 0 {
            None
        } else {
            Some(max_length as usize)
        };

        // Fast path: buffered output already satisfies `max_length` without detaching GIL.
        let need_pump = !st.stream_done
            && match target {
                None => true,
                Some(lim) => st.out_buf.len() - st.out_pos < lim,
            };
        if need_pump {
            py.detach(|| st.pump(target)).map_err(|kind| {
                decode_err(Error {
                    kind,
                    block: None,
                    bit: None,
                })
            })?;
        }

        let avail = st.out_buf.len() - st.out_pos;
        let take = target.map_or(avail, |lim| avail.min(lim));
        let bytes = PyBytes::new(py, &st.out_buf[st.out_pos..st.out_pos + take]);
        st.out_pos += take;
        if st.out_pos == st.out_buf.len() {
            st.out_buf.clear();
            st.out_pos = 0;
            if st.stream_done {
                st.needs_input = false;
            }
        } else {
            st.needs_input = false;
        }
        Ok(bytes)
    }

    #[getter]
    fn eof(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|x| x.into_inner())
            .is_eof()
    }

    #[getter]
    fn needs_input(&self) -> bool {
        let st = self.state.lock().unwrap_or_else(|x| x.into_inner());
        if st.is_eof() {
            false
        } else {
            st.needs_input
        }
    }

    #[getter]
    fn unused_data<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        let st = self.state.lock().unwrap_or_else(|x| x.into_inner());
        if st.is_eof() {
            PyBytes::new(py, &st.trailing)
        } else {
            PyBytes::new(py, &[])
        }
    }
}

/// A whole .bz2 (its streams one after another) decoded, every block's and stream's CRC
/// checked: on all the CPUs this process may use, or on `threads`
#[pyfunction]
#[pyo3(signature = (data, threads=None))]
fn decompress<'py>(
    py: Python<'py>,
    data: PyBackedBytes,
    threads: Option<usize>,
) -> PyResult<Bound<'py, PyBytes>> {
    let input: &[u8] = &data;
    let threads = threads_or_all(threads);
    let out = py
        .detach(|| {
            if threads == 1 {
                crate::decode(input)
            } else {
                crate::decode_parallel(input, threads)
            }
        })
        .map_err(decode_err)?;
    bytes_from_vec(py, out)
}

#[pymodule]
fn _mibz2(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(decompress, m)?)?;
    m.add_class::<Reader>()?;
    m.add_class::<TextReader>()?;
    m.add_class::<BZ2Decompressor>()?;
    m.add("DecodeError", m.py().get_type::<DecodeError>())?;
    // whether a whole read's source shrinks behind the handover (`move_back_first`): where it
    // does not, `readall` keeps gathering 1 MiB chunks and joining them (python/mibz2)
    m.add(
        "_HANDOVER_SHRINKS",
        cfg!(all(target_os = "linux", target_env = "gnu")),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        find_cr, find_newline, find_nl_or_cr, move_back_first, translate_cr_in_place,
        utf8_take_chars,
    };
    use std::mem::MaybeUninit;

    /// `move_back_first` writes every byte of an uninitialised destination exactly from the
    /// source, at every length against every step (none, one, partial and many steps; a
    /// step of 0 is taken as 1). Miri checks no uninitialised byte is read.
    #[test]
    fn miri_move_back_first_writes_every_byte() {
        for n in [0usize, 1, 2, 7, 8, 9, 63, 64, 65, 257] {
            for step in [0usize, 1, 3, 8, 64, 65, 300] {
                let src: Vec<u8> = (0..n).map(|i| (i * 131 + 7) as u8).collect();
                let want = src.clone();
                let mut dst: Vec<MaybeUninit<u8>> = Vec::with_capacity(n);
                dst.resize_with(n, MaybeUninit::uninit);
                move_back_first(&mut dst, src, step);
                // SAFETY: move_back_first wrote all n bytes (what this test checks; under
                // Miri, reading an unwritten byte here is reported)
                let got: Vec<u8> = dst.iter().map(|b| unsafe { b.assume_init() }).collect();
                assert_eq!(got, want, "n {n} step {step}");
            }
        }
    }

    #[test]
    #[should_panic]
    fn move_back_first_rejects_a_length_mismatch() {
        let mut dst = vec![MaybeUninit::<u8>::uninit(); 3];
        move_back_first(&mut dst, vec![1, 2], 1);
    }

    #[test]
    fn find_newline_swar_matches_scalar_all_bytes_and_alignments() {
        assert_eq!(find_newline(b""), None);
        assert_eq!(find_newline(b"\n"), Some(0));
        assert_eq!(find_newline(b"abcdefg"), None);
        assert_eq!(find_newline(b"abcdefgh"), None);

        // No non-newline byte produces a false positive in any lane (including 0x00, 0x09,
        // 0x0b, 0x8a, 0xff and adjacent pairs that exercise SWAR borrows).
        let non_nl: Vec<u8> = (0u8..=255).filter(|&b| b != b'\n').collect();
        for start in 0..16 {
            assert_eq!(find_newline(&non_nl[start..]), None);
        }

        // Exact position across every offset 0..32 with varied prefix/suffix bytes.
        for len in 1..=33 {
            for pos in 0..len {
                for fill in [0x00u8, 0x09, 0x0b, 0x7f, 0x80, 0x8a, 0xff] {
                    let mut buf = vec![fill; len];
                    buf[pos] = b'\n';
                    assert_eq!(
                        find_newline(&buf),
                        Some(pos),
                        "len={len} pos={pos} fill={fill:#x}"
                    );
                    // Second newline after `pos` still returns first `pos`.
                    if pos + 1 < len {
                        buf[len - 1] = b'\n';
                        assert_eq!(find_newline(&buf), Some(pos));
                    }
                }
            }
        }
    }

    #[test]
    fn find_nl_or_cr_and_find_cr_match_scalar() {
        assert_eq!(find_nl_or_cr(b""), None);
        assert_eq!(find_cr(b""), None);

        let non_eol: Vec<u8> = (0u8..=255).filter(|&b| b != b'\n' && b != b'\r').collect();
        for start in 0..16 {
            assert_eq!(find_nl_or_cr(&non_eol[start..]), None);
            assert_eq!(find_cr(&non_eol[start..]), None);
        }
        let non_cr: Vec<u8> = (0u8..=255).filter(|&b| b != b'\r').collect();
        for start in 0..16 {
            assert_eq!(find_cr(&non_cr[start..]), None);
        }

        for len in 1..=33 {
            for pos in 0..len {
                for fill in [0x00u8, 0x09, 0x0c, 0x0e, 0x7f, 0x8d, 0xff] {
                    for target in *b"\n\r" {
                        let mut buf = vec![fill; len];
                        buf[pos] = target;
                        assert_eq!(find_nl_or_cr(&buf), Some(pos));
                        assert_eq!(find_cr(&buf), (target == b'\r').then_some(pos));
                        if pos + 1 < len {
                            buf[len - 1] = if target == b'\n' { b'\r' } else { b'\n' };
                            assert_eq!(find_nl_or_cr(&buf), Some(pos));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn translate_cr_in_place_handles_all_eol_forms() {
        for (input, expected) in [
            (&b""[..], &b""[..]),
            (b"plain ascii\nline2\n", b"plain ascii\nline2\n"),
            (b"\r", b"\n"),
            (b"\r\n", b"\n"),
            (b"\r\r\n\n\r", b"\n\n\n\n"),
            (b"a\r\nb\rc\nd\r\n", b"a\nb\nc\nd\n"),
        ] {
            let mut v = input.to_vec();
            translate_cr_in_place(&mut v);
            assert_eq!(v, expected, "input={input:?}");
        }
    }

    #[test]
    fn utf8_take_chars_respects_multibyte_and_trailing_cr() {
        // Multi-byte UTF-8: 'é' (2B), '中' (3B), '😀' (4B).
        let s = "aé中😀z".as_bytes();
        assert_eq!(utf8_take_chars(s, 0, true, true), (0, 0, false));
        assert_eq!(utf8_take_chars(s, 1, true, true), (1, 1, false));
        assert_eq!(utf8_take_chars(s, 2, true, true), (3, 2, false));
        assert_eq!(utf8_take_chars(s, 3, true, true), (6, 3, false));
        assert_eq!(utf8_take_chars(s, 4, true, true), (10, 4, false));
        assert_eq!(utf8_take_chars(s, 5, true, true), (11, 5, false));

        // Incomplete trailing UTF-8 sequence held back when `more_follows == true`.
        assert_eq!(utf8_take_chars(&s[..8], 10, true, true), (6, 3, false));
        assert_eq!(utf8_take_chars(&s[..8], 10, true, false), (8, 4, false));

        // `\r\n` counts as 1 char when `translate_cr == true`, 2 when false.
        assert_eq!(utf8_take_chars(b"a\r\nb", 2, true, true), (3, 2, true));
        assert_eq!(utf8_take_chars(b"a\r\nb", 2, false, true), (2, 2, false));

        // Trailing `\r` held back when `translate_cr && more_follows`.
        assert_eq!(utf8_take_chars(b"ab\r", 5, true, true), (2, 2, false));
        assert_eq!(utf8_take_chars(b"ab\r", 5, true, false), (3, 3, true));
    }
}
