#[derive(Clone, Copy)]
pub struct Kernels {
    clmul: bool,
}
#[allow(dead_code)]
#[path = "../../../src/crc.rs"]
mod crc;

/// # Safety
/// The caller provides n initialized bytes valid for the duration of this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn check_crc(p: *const u8, n: usize) -> u32 {
    let data = unsafe { std::slice::from_raw_parts(p, n) };
    crc::crc32(
        data,
        Kernels {
            clmul: is_x86_feature_detected!("pclmulqdq")
                && is_x86_feature_detected!("ssse3")
                && is_x86_feature_detected!("sse4.1"),
        },
    )
}
