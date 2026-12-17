//! Research overlay only (direct-route-wall-ledger): rusage and madvise FFI kept
//! outside the forbid(unsafe_code) placement modules. Never a production path.

#[repr(C)]
struct Raw {
    f: [i64; 18],
}

extern "C" {
    fn getrusage(who: i32, usage: *mut Raw) -> i32;
    fn madvise(addr: *mut u8, len: usize, advice: i32) -> i32;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Usage {
    pub user_us: i64,
    pub sys_us: i64,
    pub minflt: i64,
    pub vcsw: i64,
    pub ivcsw: i64,
}

impl Usage {
    fn of(who: i32) -> Usage {
        let mut r = Raw { f: [0; 18] };
        // SAFETY: research overlay. `r` is a writable struct rusage-sized buffer
        // (18 longs on x86_64 Linux) that outlives the call.
        unsafe { getrusage(who, &mut r) };
        Usage {
            user_us: r.f[0] * 1_000_000 + r.f[1],
            sys_us: r.f[2] * 1_000_000 + r.f[3],
            minflt: r.f[8],
            vcsw: r.f[16],
            ivcsw: r.f[17],
        }
    }
    /// RUSAGE_THREAD
    pub fn thread() -> Usage {
        Self::of(1)
    }
    /// RUSAGE_SELF
    pub fn process() -> Usage {
        Self::of(0)
    }
    pub fn minus(self, o: Usage) -> Usage {
        Usage {
            user_us: self.user_us - o.user_us,
            sys_us: self.sys_us - o.sys_us,
            minflt: self.minflt - o.minflt,
            vcsw: self.vcsw - o.vcsw,
            ivcsw: self.ivcsw - o.ivcsw,
        }
    }
}


/// MADV_HUGEPAGE over a page-aligned slice of a live allocation; returns madvise's rc.
pub fn advise_huge(s: &[u8]) -> i32 {
    // SAFETY: research overlay. The range is inside a live allocation borrowed for the
    // call; MADV_HUGEPAGE changes neither contents nor ownership.
    unsafe { madvise(s.as_ptr() as *mut u8, s.len(), 14) }
}
