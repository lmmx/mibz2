#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn dense_step(b:&crate::block::CompactSymbols, f:&mut Runs) -> Option<usize> {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    SETUP
    let mut n=0u64;
    for v in &mut f.split.events {
        let r=*v;
        let s=(r as u8) as usize;
        if s==0 {return None;}
        ADVANCE
        n+=(r>>8) as u64;
        *v=(r&!255)|(c as u32);
    }
    (n<=b.max_len as u64).then_some(n as usize)
}
