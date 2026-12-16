// Nested inside huff so the comparator can enable and disable only the
// certificate, on the same concrete LUT and input slice.
use super::*;
use crate::bits::Bits;

fn random(v: &mut u64) -> u64 {
    *v ^= *v << 13;
    *v ^= *v >> 7;
    *v ^= *v << 17;
    *v
}

#[test]
fn lane_boundaries() {
    // Each lane sees either carry from the right. Try every admissible
    // interval, operand and position. A conservative early stop is OK.
    let mut n = 0;
    for a in 0..=32u64 {
        for b in a + 96..=128u64 {
            for j in 0..8 {
                let shift = 57 - 7 * j;
                let low = (1u64 << shift) - 1;
                for v in 0..128 {
                    for tail in [0, low] {
                        let w = (v << shift) | tail;
                        let flagged = abnormal(w, ONE * a, ONE * (128 - b)) >> (shift + 6) & 1;
                        if !(a..b).contains(&v) {
                            assert_eq!(flagged, 1, "{a} {b} {j} {v} {tail}");
                        } else if v > a && v + 1 < b {
                            assert_eq!(flagged, 0);
                        }
                        n += 1;
                    }
                }
            }
        }
    }
    assert_eq!(n, 561 * 8 * 128 * 2);
}

#[test]
fn concrete_certificates() {
    // Changing only one suffix invalidates that whole code and its right
    // neighbours. Also exclude lengths, counts and special slow entries.
    let mut h = Huff::default();
    let plain = (1 << CNT_SH) | (23 << SYM1) | 7;
    h.lut.fill(plain);
    assert_eq!(h.certify(), Some((0, 0)));
    for i in 0..128 {
        for k in 0..8 {
            for bad in [
                0,
                plain - 1,
                plain + 1,
                plain + (1 << SYM1),
                plain + (1 << CNT_SH),
            ] {
                h.lut[i * 8 + k] = bad;
                if let Some((below, above)) = h.certify() {
                    let r = below / ONE..(128 - above / ONE);
                    assert!(!r.contains(&(i as u64)));
                }
                h.lut[i * 8 + k] = plain;
            }
        }
    }
    h.build_into(&[7; 128], true, true);
    assert!(h.sevens.is_some());
    h.build_into(&[3; 8], true, true);
    assert!(h.sevens.is_none());
    h.build_into(&[7; 128], false, false);
    assert!(h.sevens.is_some());
    h.build_into(&[8; 256], false, false);
    assert!(h.sevens.is_none());
}

type Decoded = (Result<bool, ErrorKind>, u64, Vec<u16>);
fn run(h: &Huff, data: &[u8], start: u64, mut at: usize, count: usize) -> Decoded {
    let mut r = Bits::at(data, start).parts().1;
    let mut syms = Vec::<u16>::new();
    let mut chunk = [0x42; CHUNK_LEN];
    let mut patches = Patches::default();
    if at > 0 {
        chunk[at - 1] = 0;
        patches.push(at - 1);
    }
    let code = h.decode_run(
        &mut r,
        data,
        &mut chunk,
        &mut patches,
        &mut at,
        &mut syms,
        count,
    );
    match code {
        Ok(false) => patches.flush(&chunk[..at], &mut syms),
        Ok(true) => assert_eq!(at, 0),
        Err(_) => syms.clear(), // the caller discards the entire block on an error
    }
    (code, r.bit_pos(), syms)
}

#[test]
fn same_table_paths() {
    let mut v = 0x9c449d61324027;
    let mut h = Huff::default();
    let mut cases = 0;
    let mut endings = [0usize; 3];
    let mut patches = 0;
    let mut overrun = 0;
    let mut active = 0;
    let mut data = [0; 2048];
    for c in 0..1600 {
        let mut lens = match c % 8 {
            0 => vec![7; 128],
            1 => vec![7; 107],
            2 => vec![7; 258], // oversubscribed
            3 => {
                // 126 seven-bit codes and 132 long codes, including
                // symbol 256 and EOB. Code 127 is deliberately incomplete.
                let mut a = vec![7; 126];
                a.resize(258, 15);
                a
            }
            4 => {
                let mut a = vec![6; 12];
                a.resize(116, 7);
                a
            }
            5 => vec![8; 258],
            _ => {
                let n = 96 + random(&mut v) as usize % 36;
                let mut a = vec![7; n];
                while a.len() < 258 {
                    a.push(6 + (random(&mut v) % 15) as u8);
                }
                a
            }
        };
        if c % 8 >= 6 {
            for i in 0..lens.len() {
                let j = random(&mut v) as usize % lens.len();
                lens.swap(i, j);
            }
        }
        h.build_into(&lens, c % 3 != 0, c % 4 != 0);
        let cert = h.sevens;
        active += usize::from(cert.is_some());
        for trial in 0..21 {
            for d in data.chunks_exact_mut(8) {
                d.copy_from_slice(&random(&mut v).to_ne_bytes());
            }
            let start = random(&mut v) % 8;
            let size = match trial {
                0..=9 => trial,
                10..=14 => 40 + trial - 10,
                15 => {
                    data.fill(0);
                    0x800
                }
                16 => {
                    data.fill(255);
                    0x800
                }
                17 => {
                    data.fill(0x55);
                    0x800
                }
                _ => 0x800,
            };
            let at = [0, 1, 991, 995, 996, 997, 998, 999, 1000][(c + trial) % 9];
            let target = [50, 100, 150, 1000, 1650][trial % 5];
            let buf = &data[..size];
            let actual = run(&h, buf, start, at, target);
            h.sevens = None;
            let stock = run(&h, buf, start, at, target);
            h.sevens = cert;
            assert_eq!(actual.0, stock.0, "error {c}/{trial}");
            assert_eq!(actual.1, stock.1, "bit {c}/{trial}");
            assert_eq!(actual.2, stock.2, "payload {c}/{trial}");
            if cert.is_some() {
                endings[match actual.0 {
                    Ok(false) => 0,
                    Ok(true) => 1,
                    Err(_) => 2,
                }] += 1;
                patches += actual.2.iter().skip(at).filter(|&&s| s == 256).count();
                overrun += usize::from(actual.1 > (size * 8) as u64);
            }
            cases += 1;
        }
    }
    eprintln!("{active} certified tables, {cases} runs, certified normal/EOB/error {endings:?}, {patches} patches, {overrun} overruns");
    assert!(active > 800 && endings.into_iter().all(|n| n > 10) && patches > 0 && overrun > 100);
}
