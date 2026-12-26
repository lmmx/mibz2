//! Untimed Linux test reader for the process that owns the allocation.
#![forbid(unsafe_code)]
use std::fs::File;
use std::io::{Read, Write};

fn counts() -> (u64, u64) {
    let mut stat = [0u8; 4096];
    let n = File::open("/proc/self/stat")
        .unwrap()
        .read(&mut stat)
        .unwrap();
    assert!(n < stat.len());
    let stat = std::str::from_utf8(&stat[..n]).unwrap();
    // The part after the final ')' begins with field 3. Skip children.
    let mut fields = stat.rsplit_once(')').unwrap().1.split_ascii_whitespace();
    let minor = fields.nth(7).unwrap().parse().unwrap(); // field 10
    let major = fields.nth(1).unwrap().parse().unwrap(); // field 12
    (minor, major)
}

#[inline(never)]
pub fn sample(name: &str, bytes: &[u8], capacity: usize) {
    let (minor, major) = counts();
    let mut log = File::options()
        .create_new(true)
        .write(true)
        .open(name)
        .unwrap();
    // The pointer is a coordinate only. Do not touch a destination page to
    // observe it. File is private to one untimed process and is not exported.
    writeln!(
        log,
        "begin {name} {} {} {capacity} {minor} {major}",
        bytes.as_ptr() as usize,
        bytes.len(),
    )
    .unwrap();
    let mut file = File::open("/proc/self/smaps").unwrap();
    let mut buf = [0u8; 16_384];
    loop {
        let n = file.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        log.write_all(&buf[..n]).unwrap();
    }
    let (minor, major) = counts();
    writeln!(log, "end {name} {minor} {major}").unwrap();
}
