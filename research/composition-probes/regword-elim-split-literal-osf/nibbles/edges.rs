//! Copy to the root of a staged safe arm and compile directly. This exercises the real anchor
//! admission, restart, partially used quanta, clamp, evacuation, and short-cycle repetition.
#![forbid(unsafe_code)]
#[path = "src/open/out_tail_tour.rs"]
mod tour;
const INLINE: usize = 16;
const LONG: u8 = 255;

fn long_word<'a>(slot: &[u8; INLINE], bytes: &'a [u8]) -> &'a [u8] {
    let start = u32::from_le_bytes(slot[..4].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
    &bytes[start..end]
}

fn repeat(n: usize, out: &mut Vec<u8>) {
    assert!(!out.is_empty());
    while out.len() < n {
        out.extend_from_within(..out.len().min(n - out.len()));
    }
}

fn main() {
    let mut state = 0xb486_75ed_d602_232eu64;
    let mut rand = |size| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state as usize % size
    };
    let mut slots = vec![[0; 16]; 4097];
    let mut widths = vec![1; 4097];
    let mut spelling = Vec::new();
    for (i, slot) in slots.iter_mut().enumerate() {
        if i < 256 {
            slot[0] = i as u8;
        } else if i % 19 != 0 {
            widths[i] = 2 + (i % 15) as u8;
            for b in slot {
                *b = rand(256) as u8;
            }
        } else {
            widths[i] = LONG;
            slot[..4].copy_from_slice(&(spelling.len() as u32).to_le_bytes());
            for _ in 0..17 + rand(173) {
                spelling.push(rand(256) as u8);
            }
            slot[4..8].copy_from_slice(&(spelling.len() as u32).to_le_bytes());
        }
    }

    let mut arena = tour::Arena::default();
    let mut out = Vec::new();
    let mut accepted = 0;
    let mut refused = 0;
    for trial in 0..176 {
        let m: usize = 96 * (228 + trial % 41) + (trial % 13);
        let bits = usize::BITS - (m - 1).leading_zeros();
        let mut order: Vec<usize> = (0..m).collect();
        if trial >= 64 {
            for pos in (1..m).rev() {
                order.swap(pos, rand(pos + 1));
            }
        }
        let mut links = vec![0; m];
        let mut raw = Vec::new();
        for (j, &pos) in order.iter().enumerate() {
            let code = match (trial + j / 257) % 7 {
                0 => rand(256),
                1 => 256 + rand(3840),
                2 => [0, 255, 256, 4095, 512, 1024, 2048, 3840][j % 8],
                3 if j % 5 == 0 => 266,
                _ if rand(5) == 0 => 256 + rand(3840),
                _ => rand(256),
            };
            links[pos] = (order[(j + 1) % m] as u32) | ((code as u32) << bits);
            if widths[code] == LONG {
                raw.extend_from_slice(long_word(&slots[code], &spelling));
            } else {
                raw.extend_from_slice(&slots[code][..widths[code] as usize]);
            }
        }
        let n = match trial % 5 {
            0 => raw.len(),
            1 => raw.len() - 73,
            2 => raw.len() + 257,
            3 => raw.len() + 16,
            _ => raw.len() - 1,
        };
        assert!(n < 900_000);
        raw.truncate(n);
        repeat(n, &mut raw);
        for case in 0..4 {
            let mut copy = links.clone();
            let limit = if case == 1 { 4097 } else { 4096 };
            if case == 2 {
                let root = order[0];
                copy[root] = root as u32;
            }
            let before = copy.clone();
            out.resize(n + 16, 0x7c);
            let ok = arena.try_walk(&mut copy, case != 3, order[0] as u32, bits,
                                     &slots[..limit], &widths[..limit], &spelling, n, &mut out);
            if ok {
                assert!(case == 0 && out == raw, "trial {trial}, case {case}");
                accepted += 1;
            } else {
                assert!(copy == before && case != 0, "trial {trial}, case {case}");
                refused += 1;
            }
        }
    }
    println!("seed=b48675edd602232e exact={accepted} restart={refused}");
}
