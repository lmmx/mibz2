use std::sync::atomic::{AtomicUsize,Ordering};
static MODE:AtomicUsize=AtomicUsize::new(0);
pub(crate) fn select(m:usize){MODE.store(m,Ordering::Relaxed);}

fn populate(dst:&mut [MaybeUninit<u8>]) {
    // No page shared with a different task. Advice is only a hint:
    // an error or partial population still leaves the full copy to do.
    unsafe extern "C"{fn madvise(p:*mut std::ffi::c_void,n:usize,advice:i32)->i32;}
    let p=dst.as_mut_ptr();
    let skip=p.align_offset(4096);
    let len=dst.len().saturating_sub(skip)&!4095;
    if len>0 {
        // SAFETY: skip+len <= dst.len(), this task owns the writable range.
        // Linux MADV_POPULATE_WRITE (23) does not discard or protect data.
        unsafe {madvise(p.add(skip).cast(),len,23);}
    }
}

fn copy_range(dst:&mut [MaybeUninit<u8>],src:&[u8],mode:usize){
    assert_eq!(dst.len(),src.len());
    if mode&2==0 || dst.len()<65536 {write_into(dst,src);return;}
    use std::arch::x86_64::*;
    let lead=dst.as_mut_ptr().align_offset(64);
    let end=lead+((dst.len()-lead)&!63);
    write_into(&mut dst[..lead],&src[..lead]);
    // SAFETY: isolated x86-64 v3 experiment. Each iteration loads and
    // stores two complete 32-byte halves of one aligned destination line.
    // The source and destination live in distinct allocations. Fence
    // before releasing any buffer or making output visible to the reader.
    unsafe{
        for i in (lead..end).step_by(64){
            let a=_mm256_loadu_si256(src.as_ptr().add(i).cast());
            let b=_mm256_loadu_si256(src.as_ptr().add(i+32).cast());
            _mm256_stream_si256(dst.as_mut_ptr().add(i).cast(),a);
            _mm256_stream_si256(dst.as_mut_ptr().add(i+32).cast(),b);
        }
        _mm_sfence();
    }
    write_into(&mut dst[end..],&src[end..]);
}

// Apply advice only to full, naturally aligned PMDs inside this Vec's
// unwritten capacity. Never read the header or assume glibc alignment.
fn folios(dst:&mut [MaybeUninit<u8>]){
    unsafe extern "C"{fn madvise(p:*mut std::ffi::c_void,n:usize,advice:i32)->i32;}
    let p=dst.as_mut_ptr();
    let skip=p.align_offset(2<<20);
    let len=dst.len().saturating_sub(skip)&!((2<<20)-1);
    if len>0 {
        // SAFETY: only the exclusive interior is advised. Linux
        // MADV_HUGEPAGE (14) does not initialise, discard or protect it.
        unsafe{madvise(p.add(skip).cast(),len,14);}
    }
}
