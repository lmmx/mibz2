// S10. A 19-byte input covers sixteen quartet starts. There must
// be a count byte at offset 19 as well, even for the final window.
#[forbid(unsafe_code)]
#[inline(always)]
fn sixteen_starts(window: &[u8]) -> bool {
    let load = |i: usize| u128::from_ne_bytes(window[i..i + 16].try_into().unwrap());
    let (a, b, c, d) = (load(0), load(1), load(2), load(3));
    let diff = (a ^ b) | (b ^ c) | (c ^ d);
    let mut quartet = false;
    for v in diff.to_ne_bytes() {
        quartet |= v == 0;
    }
    quartet
}

#[forbid(unsafe_code)]
#[inline]
fn seal_flags(word: &[u8]) -> u8 {
    let n = word.len();
    if n < 20 {
        return super::super::interval_rle::scan_long_word_flags(word);
    }
    let last = word[n - 1];
    let suffix = if word[n - 2] != last {
        1
    } else if word[n - 3] != last {
        2
    } else if word[n - 4] != last {
        3
    } else {
        4
    };
    let stop = n - 20;
    let mut at = 0;
    while at < stop {
        if sixteen_starts(&word[at..at + 19]) {
            return suffix | 8;
        }
        at += 16;
    }
    suffix | (u8::from(sixteen_starts(&word[stop..stop + 19])) << 3)
}

// The tape is disjoint from the spelling Vec, even if extending it
// reallocates. Nothing is appended on a hit. All old dictionary
// entries and their slots remain valid throughout this lookup.
#[forbid(unsafe_code)]
#[inline]
fn seal_long_parts(
    base: &[u8],
    terminal: u8,
    table: &mut [u32],
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
) -> (u32, u8) {
    let mut slot = None;
    if !table.is_empty() {
        let i = long_hash_tape_plus_byte(base, terminal) as usize & (table.len() - 1);
        let packed = table[i];
        let prior = (packed & 0xffff) as usize;
        if prior != 0 && lens[prior] == LONG {
            let prev = super::super::long_word(&inline16[prior], spelling);
            if prev.len() == base.len() + 1
                && prev[base.len()] == terminal
                && &prev[..base.len()] == base
            {
                return (prior as u32, (packed >> 16) as u8);
            }
        }
        slot = Some(&mut table[i]);
    }
    let start = spelling.len();
    spelling.extend_from_slice(base);
    spelling.push(terminal);
    let flags = seal_flags(&spelling[start..]);
    let code = lens.len() as u32;
    inline16.push(super::super::long_slot(start as u32, spelling.len() as u32));
    lens.push(LONG);
    if code < 65_536 {
        if let Some(dest) = slot {
            *dest = u32::from(flags) << 16 | code;
        }
    }
    (code, flags)
}
