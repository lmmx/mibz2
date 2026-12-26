//! The pool with one worker through the decoder's own entry, counted from its call to its return. It builds in
//! an arm with marks and in one without, so it says what the marks change.
//! meter_plain FILE
fn request(code: usize) {
    let a = [(b'C' as usize) << 24 | (b'T' as usize) << 16 | code, 0, 0, 0, 0, 0];
    // SAFETY: valgrind.h's sequence for amd64, which does nothing outside Valgrind
    unsafe {
        std::arch::asm!("rol rdi, 3", "rol rdi, 13", "rol rdi, 61", "rol rdi, 51", "xchg rbx, rbx",
            in("rax") a.as_ptr(), inout("rdx") 0usize => _, options(nostack));
    }
}
fn main() {
    let data = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut out = vec![0u8; 3 << 30];
    request(4);
    let n = mibz2::placed::contiguous::try_decode_into(&data, &mut out, 1).unwrap();
    request(5);
    println!("{n} bytes");
}
