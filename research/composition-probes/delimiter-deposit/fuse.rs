fn locate(b:&crate::block::CompactSymbols, f:&mut Runs) -> Option<usize> {
    let t=&mut f.split;
    let mut n=0u64;
    let p=u64::from(b.orig_ptr);
    for (i,batch) in t.events.chunks(256).enumerate() {
        // Each width uses at most 22 bits. 256 such values fit u32.
        let sum=batch.iter().map(|x|x>>8).sum::<u32>();
        let end=n+u64::from(sum);
        if n<=p && p<end {
            let mut pos=n;
            for (j,&x) in batch.iter().enumerate() {
                pos+=u64::from(x>>8);
                if p<pos {
                    t.marked=i*256+j;
                    break;
                }
            }
        }
        n=end;
    }
    if n>b.max_len as u64 || n<=p { return None; }
    t.seq=Some(b.seq_to_unseq);
    Some(n as usize)
}

#[repr(align(64))]
struct Rows([u8;224]);

pub(crate) struct Move {
    a:std::arch::x86_64::__m128i,
    b:std::arch::x86_64::__m128i,
    lower: Rows,
}

impl Move {
    pub fn start(s:&[u8;256]) -> Self {
        use std::arch::x86_64::*;
        assert!(front_fast(Kernels::detect()));
        let mut lower=Rows([0;224]);
        lower.0.copy_from_slice(&s[32..]);
        // SAFETY: all instances are made here with SSE2 and AVX2
        // detected, and these are unaligned loads within s.
        unsafe {
            let a=_mm_loadu_si128(s.as_ptr().cast());
            let b=_mm_loadu_si128(s.as_ptr().add(16).cast());
            Self{a,b,lower}
        }
    }
    #[inline(always)]
    pub fn first(&self)->u8 {
        // SAFETY: SSE2 checked at construction.
        unsafe { std::arch::x86_64::_mm_cvtsi128_si32(self.a) as u8 }
    }
    #[inline(always)]
    pub fn read(&mut self,rank:u8)->usize {
        use std::arch::x86_64::*;
        assert_ne!(rank,0);
        let s=rank as usize;
        let (mut f0,mut f1)=(self.a,self.b);
        let steps=STEPS.as_ptr();
        let tail=self.lower.0.as_mut_ptr();
        // SAFETY: rank is 1..=255 and Rows is 64-aligned. second
        // reads and rewrites at most 7 full rows in the 224-byte tail.
        // Every target feature of front_fast holds from construction.
        unsafe {
            let idx = _mm256_setr_epi8(
                0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,
                16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31,
            );
            ADVANCE
            self.a=f0;
            self.b=f1;
            c as usize
        }
    }
}
