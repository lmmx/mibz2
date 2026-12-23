//! Malformed single-block members. bzip2recover gives every member its own stream header.
use mibz2::pooled::par_fused::decode_into;

fn reject(i: usize, case: &str, d: &[u8]) {
    let mut emitted = 0;
    let err = decode_into(d, 4, |chunk| emitted += chunk.len()).unwrap_err();
    assert_eq!(emitted, 0);
    let text = format!("{err:?}");
    if case == "crc" {
        assert!(text.contains("BlockCrc"), "{text}");
    } else if case == "invalid" {
        assert!(text.contains("BadOrigPtr"), "{text}");
    }
    println!("{i}\t{case}\t{text}");
}

fn primary(d: &mut [u8], p: usize) {
    assert_eq!(d[14] & 128, 0);
    d[14] = (p >> 17) as u8;
    d[15] = (p >> 9) as u8;
    d[16] = (p >> 1) as u8;
    d[17] = (d[17] & 127) | ((p as u8) << 7);
}

fn main() {
    let mut count = 0;
    for i in 0..431 {
        let mut d = std::fs::read(format!("rec{:05}w.bz2", i + 1)).unwrap();
        assert_eq!(&d[..10], b"BZh91AY&SY");
        let rows = mibz2::split_flatq_queue_census(&d).unwrap();
        assert_eq!(rows.len(), 1);
        let r = rows[0];
        if !r.admitted {
            continue;
        }
        count += 1;
        assert!(r.ns * 3 + 3 <= 65536);
        let p = (u32::from_be_bytes(d[14..18].try_into().unwrap()) >> 7) as usize;
        assert!(p < r.n);
        println!("{i}\tadmit\t{}\t{}\t{}\t{p}", r.n, r.m, r.ns);
        d[10] ^= 128;
        reject(i, "crc", &d);
        d[10] ^= 128;
        for (case, pos) in [
            ("invalid", r.n),
            ("first", 0),
            ("middle", r.n / 2),
            ("last", r.n - 1),
        ] {
            primary(&mut d, if pos == p { p ^ 1 } else { pos });
            reject(i, case, &d);
        }
    }
    assert_eq!(count, 233);
}
