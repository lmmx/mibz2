//! Extra wrong-prediction checks. Concatenating valid streams tests a late fallback.
#![forbid(unsafe_code)]
use mibz2::advance;
use std::{
    io::Write,
    process::{Command, Stdio},
};

fn bz(b: &[u8]) -> Vec<u8> {
    let mut q = Command::new("bzip2")
        .arg("-1c")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = q.stdin.take().unwrap();
    let data = b.to_vec();
    let run = std::thread::spawn(move || stdin.write_all(&data).unwrap());
    let o = q.wait_with_output().unwrap();
    run.join().unwrap();
    assert!(o.status.success());
    o.stdout
}
fn main() {
    let mut z = 0x99fd1237u64;
    let mut raw = vec![0u8; 100014];
    for j in 1..raw.len() {
        z ^= z << 13;
        z ^= z >> 7;
        z ^= z << 17;
        let v = z as u8;
        raw[j] = v.wrapping_add(u8::from(v == raw[j - 1]));
    }
    let base = bz(&raw[..100000]);
    let mut n = 0;
    let mut f = 0;
    for i in 99988..=raw.len() {
        let mut stream = base.clone();
        stream.extend(bz(&raw[..i]));
        stream.extend_from_slice(&base);
        let want = mibz2::decode_parallel(&stream, 4).unwrap();
        assert_eq!(want.len(), 200000 + i);
        for r in 0..4 {
            let mut acc = vec![];
            let q = advance::decode_with(&stream, r + 2, r + 1, 131072, true, &[], |x| {
                acc.extend_from_slice(x)
            })
            .unwrap();
            assert_eq!(acc, want);
            assert_eq!(q.fallback, i != 100000);
            assert_eq!(q.offset_wait_ns, 0);
            assert_eq!(q.previews, 0);
            if i == 100000 {
                assert_eq!(q.placed, 6);
            }
            n += 1;
            f += usize::from(q.fallback);
        }
    }
    println!("exact or miss at offsets -12 through 14, cases {n}, intended valid fallbacks {f}");
}
