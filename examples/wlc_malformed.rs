//! Research (wide-lane-chase): `wlc_malformed FILE SEED COUNT` prints, for COUNT mutants of
//! FILE (truncated, bit-flipped, stored-CRC-corrupted, chosen from SEED), the outcome of the
//! direct deferred-tour route (refused, or output length and digest) and of `decode_parallel`
//! (error class, or output length and digest), one line per mutant. Two builds agree on
//! malformed input when their lines are identical.
fn digest(b: &[u8]) -> u32 {
    let mut h: u64 = 0xcbf29ce484222325;
    for c in b.chunks(8) {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        h = (h ^ u64::from_le_bytes(w)).wrapping_mul(0x100000001b3);
    }
    (h ^ (h >> 32)) as u32 ^ b.len() as u32
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let mut s: u64 = a[2].parse().unwrap();
    let count: usize = a[3].parse().unwrap();
    let mut rnd = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    for i in 0..count {
        let mut m = data.clone();
        let kind = i % 3;
        let what = match kind {
            0 => {
                let at = 10 + (rnd() as usize) % (m.len() - 10);
                m.truncate(at);
                format!("truncate@{at}")
            }
            1 => {
                let at = 4 + (rnd() as usize) % (m.len() - 4);
                let bit = rnd() % 8;
                m[at] ^= 1 << bit;
                format!("flip@{at}.{bit}")
            }
            _ => {
                // the first block's stored CRC follows the 4-byte stream header and 6-byte magic
                let at = 10 + (rnd() as usize) % 4;
                m[at] ^= 0x5a;
                format!("crc@{at}")
            }
        };
        let direct = match mibz2::wlc_stats::direct(&m, 4) {
            Some(v) => format!("ok:{}:{:08x}", v.len(), digest(&v)),
            None => "refused".into(),
        };
        let public = match mibz2::decode_parallel(&m, 4) {
            Ok(v) => format!("ok:{}:{:08x}", v.len(), digest(&v)),
            Err(e) => format!("err:{e:?}"),
        };
        println!("{i} {what} direct={direct} public={public}");
    }
}
