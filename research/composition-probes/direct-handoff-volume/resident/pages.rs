//! Linux test only. Read the two status bits for this process's own Vec.
#![forbid(unsafe_code)]
#[cfg(not(all(target_os = "linux", target_endian = "little")))]
compile_error!("This reader expects Linux and little endian pagemap entries");

use std::fs::File;
use std::io::Write;
use std::os::unix::fs::FileExt;

const PAGE: usize = 4096;
const BATCH: usize = 512;

pub(super) fn record(tag: &str, bytes: &[u8]) {
    if bytes.is_empty() {
        assert!(matches!(tag, "initial" | "entry" | "freed"));
        return;
    }
    let file = File::open("/proc/self/pagemap").unwrap();
    let mut log = File::options()
        .create_new(true)
        .write(true)
        .open(match tag {
            "reserved" => "../reserved",
            "work" => "../work",
            "carry" => "../carry",
            "shrunk" => "../shrunk",
            "returned" => "../returned",
            "verified" => "../verified",
            _ => unreachable!(),
        })
        .unwrap();

    let addr = bytes.as_ptr() as usize;
    let first = addr / PAGE;
    let pages = (addr % PAGE + bytes.len()).div_ceil(PAGE);
    let mut buf = [0u8; BATCH * 8];
    let mut flags = [0u8; BATCH];
    for used in (0..pages).step_by(BATCH) {
        let n = BATCH.min(pages - used);
        let batch = &mut buf[..n * 8];
        file.read_exact_at(batch, ((first + used) * 8) as u64)
            .unwrap();
        for (i, entry) in batch.chunks_exact(8).enumerate() {
            // Bits 63 and 62, in that order. Ignore every other bit.
            flags[i] = entry[7] >> 6;
        }
        log.write_all(&flags[..n]).unwrap();
    }
}
