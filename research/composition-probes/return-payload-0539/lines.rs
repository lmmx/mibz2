//! Filter the Lackey trace into changing cache lines at a precise API boundary.
//! An adjacent read followed by a write must remain two records.
#![forbid(unsafe_code)]
use std::io::{self, BufRead, BufWriter, Write};
fn ptr(s: &str) -> u64 {
    u64::from_str_radix(s.strip_prefix("0x").unwrap(), 16).unwrap()
}
fn access(raw: &[u8]) -> (u64, u64) {
    let k = raw.iter().position(|&c| c == b',').unwrap();
    let addr = u64::from_str_radix(std::str::from_utf8(&raw[..k]).unwrap(), 16).unwrap();
    let size = std::str::from_utf8(&raw[k + 1..])
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    assert!(size > 0 && size <= 4096 && addr.checked_add(size).is_some());
    (addr, size)
}
fn main() -> io::Result<()> {
    let mut phase = 0;
    let (mut start, mut end) = (0, 0);
    let mut line = Vec::with_capacity(256);
    let mut input = io::BufReader::with_capacity(1 << 20, io::stdin().lock());
    let mut out = BufWriter::with_capacity(1 << 20, io::stdout().lock());
    let mut last = u64::MAX;
    let mut cnt = [0u64; 6];
    let mut sha = 0xcbf29ce484222325u64;
    let mut printed = 0;
    let mut tap = 0;
    while {
        line.clear();
        input.read_until(b'\n', &mut line)? != 0
    } {
        if line.starts_with(b"I ") {
            if phase == 2 {
                cnt[0] += 1
            }
            continue;
        }
        if line.starts_with(b"begin ") {
            assert_eq!(phase, 0);
            let s = std::str::from_utf8(&line).unwrap();
            let v: Vec<_> = s.split_whitespace().collect();
            assert_eq!(v.len(), 5);
            (start, end) = (ptr(v[1]), ptr(v[2]));
            assert_ne!(start / 64, end / 64);
            eprint!("{s}");
            phase = 1;
            continue;
        }
        if line.starts_with(b"range ") || line.starts_with(b"ok ") {
            assert!(phase == 3 || phase == 4);
            assert_eq!(line.starts_with(b"ok "), phase == 4);
            eprint!("{}", std::str::from_utf8(&line).unwrap());
            phase += 1;
            continue;
        }
        if line.starts_with(b"==") || line.starts_with(b"--") {
            eprint!("{}", String::from_utf8_lossy(&line));
            continue;
        }
        if !(phase == 1 || phase == 2) {
            continue;
        }
        assert!(
            line.len() > 4 && line[0] == 32 && line[2] == 32,
            "unparsed {:?}",
            String::from_utf8_lossy(&line)
        );
        let key = match line[1] {
            b'L' => 1,
            b'S' => 2,
            b'M' => 3,
            _ => panic!("unparsed {:?}", line),
        };
        let (a, n) = access(&line[3..]);
        if key != 1 && (a == start || a == end) {
            assert_eq!(n, 8);
            assert_eq!(phase, if a == start { 1 } else { 2 });
            phase += 1;
            eprintln!("marker {phase} {a:x} {key}");
            continue;
        }
        if phase != 2 {
            continue;
        }
        cnt[key] += 1;
        let write = u64::from(key > 1);
        for l in a / 64..=(a + n - 1) / 64 {
            cnt[4] += 1;
            // A modify reads an old value before writing. If it is
            // the first access this must count as a *read* fill.
            if key == 3 && last / 2 != l {
                out.write_all(&(l * 2).to_le_bytes())?;
                cnt[5] += 1;
                last = l * 2;
            }
            let code = l * 2 + write;
            // First mode plus the first clean->dirty upgrade determines
            // all state in the replay, including the virgin-page test.
            if last / 2 != l || last < code {
                out.write_all(&code.to_le_bytes())?;
                cnt[5] += 1;
                last = code;
            }
            // Fingerprint *before* dropping repeats, including modify.
            sha = (sha ^ (l * 4 + key as u64)).wrapping_mul(0x100000001b3);
        }
        tap += 1;
        if tap == 1 << 20 {
            eprintln!("interval {printed} {cnt:?} {sha:016x}");
            tap = 0;
            printed += 1;
        }
    }
    assert_eq!(phase, 5);
    eprintln!("final {printed} {cnt:?} {sha:016x}");
    out.flush()
}
