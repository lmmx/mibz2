#![forbid(unsafe_code)]
// Standalone reference uses the MSB-first bit recurrence, not the
// production tables or inversion code. No decoder data enters these tests.
#[derive(Copy, Clone)]
pub struct Kernels;
mod crc {
    pub const POLY: u32 = 0x04c11db7;
    pub fn update(mut s: u32, data: &[u8]) -> u32 {
        for &byte in data {
            s ^= u32::from(byte) << 24;
            for _ in 0..8 {
                let bit = s >> 31;
                s = (s << 1) ^ (POLY & 0u32.wrapping_sub(bit));
            }
        }
        s
    }
    pub fn update_with(s: u32, data: &[u8], _: crate::Kernels) -> u32 {
        update(s, data)
    }
}
fn count(_: &'static str, _: usize) {}
const MAX_WORD: usize = 16384;
#[derive(Clone, Copy, Debug)]
struct Action {
    start: u32,
    code: u16,
    len: u16,
}
mod fold;

fn fill(state: &mut u64, bytes: &mut [u8]) {
    for b in bytes {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *b = (*state >> 32) as u8;
    }
}

fn check<const H: usize>(rand: &mut u64, first: usize, pairs: &[(usize, usize)]) {
    let mut start = first;
    let mut data = vec![0; first + pairs.iter().map(|(a, b)| a + b).sum::<usize>()];
    let s = *rand as u32;
    fill(rand, &mut data);
    let mut slots = vec![[0; 16]; pairs.len()];
    let mut actions = Vec::new();
    for (code, &(n, g)) in pairs.iter().enumerate() {
        assert!(H < n && n <= MAX_WORD);
        let z = fold::seed(&data[start..start + n], Kernels);
        slots[code][8..].copy_from_slice(&z.to_le_bytes());
        actions.push(Action {
            start: start as u32,
            code: code as u16,
            len: n as u16,
        });
        start += n + g;
    }
    let want = crc::update(s, &data);
    let got = fold::tile::<H>(s, &data, &actions, &slots, Kernels);
    assert_eq!(
        want, got,
        "head {H}, leading {first}, pairs {pairs:?}, initial {s:08x}"
    );
}

#[test]
fn reference_check() {
    assert_eq!(!crc::update(!0, b"123456789"), 0xfc891918);
}
fn phases<const H: usize>() {
    let mut rand = 0x713e8f612ce44527;
    for left in 0..64 {
        check::<H>(&mut rand, left, &[]);
        for right in 0..64 {
            let m = H + left + 1;
            let n = H + right + 1;
            check::<H>(&mut rand, left, &[(m, right), (n, 0), (m + 64, left + 128)]);
        }
    }
    let gaps = [
        0, 1, 15, 16, 17, 31, 32, 63, 64, 65, 127, 128, 4095, 4096, 4097, 8191, 16384, 32767, 49031,
    ];
    for a in gaps {
        check::<H>(
            &mut rand,
            a,
            &[(MAX_WORD, a), (H + 1, 1), (2 * H, a), (MAX_WORD, 0)],
        );
    }
    check::<H>(&mut rand, 0, &vec![(H + 1, 0); 32767 / (H + 1) + 256]);
    for i in 1..=256 {
        let mut pairs = Vec::new();
        for _ in 0..1 + (i % 16) {
            let mut bytes = [0; 4];
            fill(&mut rand, &mut bytes);
            let n = H + 1 + usize::from(u16::from_le_bytes([bytes[0], bytes[1]])) % (MAX_WORD - H);
            let g = usize::from(u16::from_le_bytes([bytes[2], bytes[3]])) % 5200;
            pairs.push((n, g));
        }
        check::<H>(&mut rand, i * 31, &pairs);
    }
}
#[test]
fn j129() {
    phases::<128>();
}
#[test]
fn w65() {
    phases::<64>();
}
