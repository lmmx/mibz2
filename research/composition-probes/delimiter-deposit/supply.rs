#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn dense_given<const SEP:bool>(b:&crate::block::CompactSymbols,d:&Given,f:&mut Runs) {
    use std::arch::x86_64::*;
    use std::mem::MaybeUninit;
    SETUP
    let events=&mut f.split.events;
    let len=d.ranks.len();
    assert_eq!(d.words.len(),len);
    assert_eq!(d.sizes.len(),len);
    events.clear();
    events.reserve(len);
    let dest=&mut events.spare_capacity_mut()[..len];
    for i in 0..len {
        let s=if SEP {d.ranks[i]} else { d.words[i] as u8 };
        assert!(s>=1);
        let s=s as usize;
        ADVANCE
        let word=if SEP {d.sizes[i]} else { d.words[i]&!255 };
        dest[i].write(word | c as u32);
    }
    // SAFETY: one initialized write per element.
    events.set_len(len);
}
