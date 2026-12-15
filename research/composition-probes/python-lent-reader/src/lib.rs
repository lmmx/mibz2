//! Two abi3-py310 delivery paths over the production reader, plus a no-output control.
#![forbid(unsafe_code)]
mod digest;

use std::io::{self, BufRead, Cursor};

use mibz2::BzReader;
use pyo3::exceptions::{PyOSError, PyOverflowError, PyValueError};
use pyo3::prelude::*;
use pyo3::pybacked::PyBackedBytes;
use pyo3::types::{PyBytes, PyType};

type Reader = BzReader<Cursor<PyBackedBytes>>;

fn reader(data: PyBackedBytes, threads: Option<usize>) -> Reader {
    let threads = threads
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
        .max(1);
    if threads == 1 {
        BzReader::new(Cursor::new(data))
    } else {
        BzReader::parallel_in_memory(data, threads)
    }
}

// In the actual binding, reuse the existing DecodeError exception and decode_err.
fn io_err(py: Python<'_>, err: io::Error) -> PyErr {
    if err.kind() == io::ErrorKind::InvalidData {
        let ty = py
            .import("mibz2")
            .and_then(|m| m.getattr("DecodeError"))
            .and_then(|e| Ok(e.cast_into::<PyType>()?));
        match ty {
            Ok(ty) => PyErr::from_type(ty, err.to_string()),
            Err(e) => e,
        }
    } else {
        PyOSError::new_err(err.to_string())
    }
}

/// An iterator of owned decoded chunks from one in-memory input.
#[pyclass(module = "_lent")]
struct Blocks {
    inner: Option<Reader>,
    #[pyo3(get)]
    verified: bool,
}

#[pymethods]
impl Blocks {
    #[new]
    #[pyo3(signature = (data, threads=None))]
    fn new(py: Python<'_>, data: PyBackedBytes, threads: Option<usize>) -> Self {
        Self {
            inner: Some(py.detach(move || reader(data, threads))),
            verified: false,
        }
    }

    fn __iter__(this: PyRef<'_, Self>) -> PyRef<'_, Self> {
        this
    }

    fn __next__<'py>(&mut self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyBytes>>> {
        let Some(reader) = self.inner.as_mut() else {
            return Ok(None);
        };
        // Acquire one validated block without holding the GIL. PyBackedBytes
        // keeps immutable input alive, including for a private bytearray snapshot.
        let block = py.detach(|| reader.fill_buf());
        match block {
            Ok([]) => {
                self.verified = true;
                self.close(py);
                Ok(None)
            }
            Ok(bytes) => {
                let n = bytes.len();
                let chunk = PyBytes::new(py, bytes);
                reader.consume(n);
                Ok(Some(chunk))
            }
            Err(err) => {
                self.close(py);
                Err(io_err(py, err))
            }
        }
    }

    fn close(&mut self, py: Python<'_>) {
        if let Some(reader) = self.inner.take() {
            py.detach(move || drop(reader));
        }
    }

    fn __enter__(this: PyRef<'_, Self>) -> PyRef<'_, Self> {
        this
    }

    fn __exit__(
        &mut self,
        py: Python<'_>,
        _ty: &Bound<'_, PyAny>,
        _value: &Bound<'_, PyAny>,
        _tb: &Bound<'_, PyAny>,
    ) {
        self.close(py);
    }
}

/// Correctness tests force the pool here. Never use this hook to measure production.
#[pyfunction]
fn forced_pool(data: PyBackedBytes, threads: usize, workers: usize) -> Blocks {
    Blocks {
        inner: Some(BzReader::parallel_in_memory_as(
            data,
            threads,
            Some(workers),
        )),
        verified: false,
    }
}

/// Continue to EOF even when the expected size is wrong. A stream error has precedence.
fn fill(mut reader: Reader, mut dst: &mut [u8]) -> io::Result<bool> {
    let mut overflow = false;
    loop {
        let block = reader.fill_buf()?;
        if block.is_empty() {
            return Ok(!overflow && dst.is_empty());
        }
        let n = block.len();
        if !overflow && n <= dst.len() {
            let (out, tail) = dst.split_at_mut(n);
            out.copy_from_slice(block);
            dst = tail;
        } else {
            overflow = true;
        }
        reader.consume(n);
    }
}

#[pyfunction]
#[pyo3(signature = (data, size, threads=None))]
fn decompress_exact<'py>(
    py: Python<'py>,
    data: PyBackedBytes,
    size: usize,
    threads: Option<usize>,
) -> PyResult<Bound<'py, PyBytes>> {
    if size > isize::MAX as usize {
        return Err(PyOverflowError::new_err("output too large"));
    }
    let reader = py.detach(move || reader(data, threads));
    PyBytes::new_with(py, size, |bytes| {
        let exact = py
            .detach(move || fill(reader, bytes))
            .map_err(|e| io_err(py, e))?;
        if exact {
            Ok(())
        } else {
            Err(PyValueError::new_err("decoded size does not match size"))
        }
    })
}

/// Control diagnostic. The decoder and CRC work are real, but no bytes are delivered.
#[pyfunction]
#[pyo3(signature = (data, threads=None))]
fn drain_lent(py: Python<'_>, data: PyBackedBytes, threads: Option<usize>) -> PyResult<u64> {
    py.detach(move || {
        let mut reader = reader(data, threads);
        let mut total = 0;
        loop {
            let bytes = reader.fill_buf()?;
            let n = std::hint::black_box(bytes).len();
            if n == 0 {
                return Ok(total);
            }
            total += n as u64;
            reader.consume(n);
        }
    })
    .map_err(|e| io_err(py, e))
}

#[pymodule]
fn _lent(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Blocks>()?;
    m.add_class::<digest::Digest>()?;
    m.add_function(wrap_pyfunction!(forced_pool, m)?)?;
    m.add_function(wrap_pyfunction!(decompress_exact, m)?)?;
    m.add_function(wrap_pyfunction!(drain_lent, m)?)?;
    Ok(())
}
