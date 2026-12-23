//! Standalone adversarial replay of the *unchanged* experimental modules in #3482.
//! Uses their actual internal dictionaries, marked-row links and anchor guards.
#![allow(dead_code)]
#[path = "../src/dual_page_v2.rs"]
mod dual;
#[path = "../src/packed_quantum_v3.rs"]
mod v3;
#[path = "../src/packed_quantum_v4.rs"]
mod v4;
mod probe_mode {
    use std::sync::atomic::{AtomicU64, AtomicU8};
    pub static PROFILE: AtomicU8 = AtomicU8::new(0);
    pub static T_PHASE1_NS: AtomicU64 = AtomicU64::new(0);
    pub static T_PHASE2_NS: AtomicU64 = AtomicU64::new(0);
}

const INLINE: usize = 16;
const LONG: u8 = 255;

fn long_word<'a>(slot: &[u8; INLINE], bytes: &'a [u8]) -> &'a [u8] {
    let from = u32::from_le_bytes(slot[0..4].try_into().unwrap()) as usize;
    let to = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &bytes[from..to]
}
fn repeat(n: usize, out: &mut Vec<u8>) {
    assert!(!out.is_empty());
    while out.len() < n {
        out.extend_from_within(..out.len().min(n - out.len()));
    }
}

fn main() {
    #[cfg(target_arch = "x86_64")]
    assert!(std::is_x86_feature_detected!("avx2"));
    let mut random = 0x7ede_c016_abe1_1417u64;
    let mut next = |n| {
        random ^= random << 13;
        random ^= random >> 7;
        random ^= random << 17;
        random as usize % n
    };
    let mut long = Vec::new();
    let mut slots = vec![[0u8; 16]; 520];
    let mut widths = vec![1u8; 520];
    for (i, slot) in slots.iter_mut().enumerate() {
        if i < 256 {
            slot[0] = i as u8;
        } else if i < 512 {
            widths[i] = 2 + (i % 15) as u8;
            for b in slot {
                *b = next(256) as u8;
            }
        } else {
            widths[i] = LONG;
            slot[..4].copy_from_slice(&(long.len() as u32).to_le_bytes());
            for _ in 0..17 + (i - 512) * 13 {
                long.push(next(256) as u8);
            }
            slot[4..8].copy_from_slice(&(long.len() as u32).to_le_bytes());
        }
    }

    let mut v2 = dual::DualPageV2Arena::default();
    let mut v3 = v3::PackedQuantumArena::default();
    let mut v4 = v4::PackedQuantumV4Arena::default();
    let mut cases = [0usize; 7];
    let rounds = if cfg!(miri) { 1 } else { 160 };
    let mut output = Vec::new();
    for rep in 0..rounds {
        let m: usize = if rep == 0 { 33_791 } else { 23_000 + next(41_000) };
        let bits = usize::BITS - (m - 1).leading_zeros();
        let mut order: Vec<usize> = (0..m).collect();
        if rep > 0 {
            for i in (1..m).rev() {
                order.swap(i, next(i + 1));
            }
        }
        let mut links = vec![0u32; m];
        let mut raw = Vec::new();
        let root = order[0] as u32;
        for (j, &pos) in order.iter().enumerate() {
            let code = match (j / 32 + rep) % 11 {
                0 => next(256),
                1 => 256 + next(256),
                _ if next(17) == 0 => 512 + next(8),
                _ if next(6) == 0 => 256 + next(256),
                _ => next(256),
            };
            links[pos] = order[(j + 1) % m] as u32 | ((code as u32) << bits);
            if widths[code] == LONG {
                raw.extend_from_slice(long_word(&slots[code], &long));
            } else {
                raw.extend_from_slice(&slots[code][..widths[code] as usize]);
            }
        }
        let n = match rep % 4 {
            0 => raw.len(),
            1 => (raw.len() - 37).max(m),
            2 => raw.len() + 103,
            _ => raw.len().saturating_sub(501).max(m),
        };
        assert!(n <= 900_000);
        raw.truncate(n);
        repeat(n, &mut raw);
        macro_rules! test {
            ($which:expr, $walker:expr) => {{
                let mut state = links.clone();
                output.resize(n + 72, 0xcc);
                output[n + 32..].fill(0xcd);
                let take = $walker(
                    &mut state, true, root, bits, &slots, &widths, &long, n, &mut output,
                );
                if take {
                    assert!(raw == output, "case {rep} arm {}", $which);
                    cases[$which] += 1;
                } else {
                    assert!(links == state, "damaged restart in arm {}", $which);
                }
                if rep == 0 {
                    assert!(take, "did not take arm {}", $which);
                }
            }};
        }
        test!(0, |a,b,c,d,e,f,g,h,i| v2.try_walk::<true>(a,b,c,d,e,f,g,h,i));
        test!(1, |a,b,c,d,e,f,g,h,i| v3.try_walk::<true, 512>(a,b,c,d,e,f,g,h,i));
        test!(2, |a,b,c,d,e,f,g,h,i| v3.try_walk::<true, 1024>(a,b,c,d,e,f,g,h,i));
        test!(3, |a,b,c,d,e,f,g,h,i| v4.try_walk::<true, true>(a,b,c,d,e,f,g,h,i));
        if !cfg!(miri) {
            test!(4, |a,b,c,d,e,f,g,h,i| v2.try_walk::<false>(a,b,c,d,e,f,g,h,i));
            test!(5, |a,b,c,d,e,f,g,h,i| v3.try_walk::<false, 512>(a,b,c,d,e,f,g,h,i));
            test!(6, |a,b,c,d,e,f,g,h,i| v4.try_walk::<false, false>(a,b,c,d,e,f,g,h,i));
        }
    }
    println!("seed=7edec016abe11417 cases={rounds} accepted={cases:?}");
}
