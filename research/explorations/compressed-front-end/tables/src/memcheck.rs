//! What a program tells Valgrind's memcheck of its memory (`valgrind/memcheck.h`'s requests). Outside Valgrind they do nothing.

fn ask(other: usize, a: [usize; 6]) -> usize {
    let mut r = other;
    // SAFETY: four rotations that come to nothing and an exchange of a register with itself; Valgrind reads `a` and writes `rdx`
    unsafe {
        std::arch::asm!("rol rdi, 3", "rol rdi, 13", "rol rdi, 61", "rol rdi, 51", "xchg rbx, rbx", in("rax") a.as_ptr(), inout("rdx") r, options(nostack));
    }
    r
}

/// `n` bytes from `p` on may not be touched
pub fn noaccess(p: *const u8, n: usize) {
    ask(0, [0x4d43_0000, p as usize, n, 0, 0, 0]);
}

/// `n` bytes from `p` on may be touched and hold nothing of use
pub fn undefined(p: *const u8, n: usize) {
    ask(0, [0x4d43_0001, p as usize, n, 0, 0, 0]);
}

/// Whether `n` bytes from `p` on hold values made from defined ones: 0, or the first address that does not (`usize::MAX` outside memcheck)
pub fn check(p: *const u8, n: usize) -> usize {
    ask(usize::MAX, [0x4d43_0005, p as usize, n, 0, 0, 0])
}

/// Errors so far (`usize::MAX` outside Valgrind)
pub fn errors() -> usize {
    ask(usize::MAX, [0x1201, 0, 0, 0, 0, 0])
}
