//! Untimed abi3 demonstration of direct expansion into a private Python result.
//! All inputs, including a bytearray snapshot, are owned for the entire call.
#![forbid(unsafe_code)]

use mibz2::{placed::contiguous::try_decode_into, BzReader};
use pyo3::exceptions::{PyOSError, PyOverflowError, PyValueError};
use pyo3::prelude::*;
use pyo3::pybacked::PyBackedBytes;
use pyo3::types::PyBytes;
use std::io::{self, BufRead, Cursor};

/// When speculative placement fails, start from the original input. Drain
/// all streams, including on a size mismatch. A real stream error wins.
/// As in #3432, there is no intermediate whole-output allocation.
fn recover(data: PyBackedBytes, mut dst: &mut [u8], workers: usize) -> io::Result<bool> {
    let mut stream = BzReader::parallel(Cursor::new(data), workers);
    let mut short = false;
    loop {
        let next = stream.fill_buf()?;
        if next.is_empty() {
            return Ok(!short && dst.is_empty());
        }
        let n = next.len();
        if !short && n <= dst.len() {
            let (chunk, rest) = dst.split_at_mut(n);
            chunk.copy_from_slice(next);
            dst = rest;
        } else {
            short = true;
        }
        stream.consume(n);
    }
}

/// Return (immutable bytes, used direct placement). No Python reference to
/// a partially written result is exposed. PyO3's zero fill is still paid.
#[pyfunction]
#[pyo3(signature = (data, size, threads=1))]
fn decompress_exact<'py>(
    py: Python<'py>,
    data: PyBackedBytes,
    size: usize,
    threads: usize,
) -> PyResult<(Bound<'py, PyBytes>, bool)> {
    if size > isize::MAX as usize {
        return Err(PyOverflowError::new_err("output too large"));
    }
    let workers = threads.clamp(1, 10);
    let mut direct = false;
    let result = PyBytes::new_with(py, size, |bytes| {
        let (placed, exact) = py
            .detach(
                move || match try_decode_into(data.as_ref(), bytes, workers) {
                    Some(n) => Ok((true, n == size)),
                    None => recover(data, bytes, workers).map(|ok| (false, ok)),
                },
            )
            .map_err(|e| PyOSError::new_err(e.to_string()))?;
        direct = placed;
        if !exact {
            return Err(PyValueError::new_err("incorrect decoded length"));
        }
        Ok(())
    })?;
    Ok((result, direct))
}

#[pymodule]
fn _placed(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add_function(wrap_pyfunction!(decompress_exact, module)?)
}
