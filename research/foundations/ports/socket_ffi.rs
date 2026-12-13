use std::mem::ManuallyDrop;
use std::slice;

#[no_mangle]
pub unsafe extern "C" fn native(
    p: *const u8,
    n: usize,
    len: *mut usize,
    cap: *mut usize,
) -> *mut u8 {
    let v = mibz2::decode(slice::from_raw_parts(p, n)).unwrap();
    let mut v = ManuallyDrop::new(v);
    *len = v.len();
    *cap = v.capacity();
    v.as_mut_ptr()
}

#[no_mangle]
pub unsafe extern "C" fn dispose(p: *mut u8, n: usize, cap: usize) {
    drop(Vec::from_raw_parts(p, n, cap))
}

#[no_mangle]
pub unsafe extern "C" fn matched_check(p: *const u8, n: usize) -> u32 {
    mibz2::crc::crc32(slice::from_raw_parts(p, n), mibz2::Kernels::detect())
}
