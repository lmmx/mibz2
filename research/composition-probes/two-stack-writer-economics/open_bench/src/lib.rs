use mibz2::{crc, rle, Kernels};
use std::slice;

pub struct RleBuf {
    out: Vec<u8>,
    k: Kernels,
}

#[inline]
pub fn fold_words(data: &[u8]) -> u64 {
    let mut s: u64 = 0;
    let mut i = 0;
    let n = data.len();
    while i + 8 <= n {
        let w = u64::from_le_bytes(data[i..i + 8].try_into().unwrap());
        s = s.wrapping_add(w);
        i += 8;
    }
    if i < n {
        let mut tail = [0u8; 8];
        tail[..n - i].copy_from_slice(&data[i..]);
        s = s.wrapping_add(u64::from_le_bytes(tail));
    }
    s
}

#[no_mangle]
pub extern "C" fn mibz2_rle_buf_new() -> *mut RleBuf {
    Box::into_raw(Box::new(RleBuf {
        out: Vec::with_capacity(1 << 20),
        k: Kernels::detect(),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn mibz2_rle_buf_free(ptr: *mut RleBuf) {
    if !ptr.is_null() {
        drop(Box::from_raw(ptr));
    }
}

/// Runs production `mibz2::rle::unrle` (AVX2+BMI1) + `mibz2::crc::crc32` (PCLMULQDQ) + fold
/// on a contiguous pre-RLE1 block slice. Returns 0 on success, -1 on RLE1 error.
#[no_mangle]
pub unsafe extern "C" fn mibz2_unrle_crc_fold(
    buf: *mut RleBuf,
    rle_ptr: *const u8,
    rle_len: usize,
    crc_out: *mut u32,
    out_ptr_out: *mut *const u8,
    out_len_out: *mut usize,
    fold_out: *mut u64,
) -> i32 {
    let b = &mut *buf;
    let rle = slice::from_raw_parts(rle_ptr, rle_len);
    b.out.clear();
    if rle::unrle(rle, &mut b.out, b.k).is_err() {
        return -1;
    }
    let c = crc::crc32(&b.out, b.k);
    let f = fold_words(&b.out);
    *crc_out = c;
    *out_ptr_out = b.out.as_ptr();
    *out_len_out = b.out.len();
    *fold_out = f;
    0
}

/// Runs production `mibz2::crc::update_with` (PCLMULQDQ) on a slice.
#[no_mangle]
pub unsafe extern "C" fn mibz2_crc_update(state: u32, ptr: *const u8, len: usize) -> u32 {
    let k = Kernels::detect();
    let s = slice::from_raw_parts(ptr, len);
    crc::update_with(state, s, k)
}
