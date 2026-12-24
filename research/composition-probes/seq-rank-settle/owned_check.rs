// This example runs in two separate crates, at the pinned master and in the overlay.
use mibz2::BzReader;
use std::fs;
use std::io::{self, BufRead, Read, Write};

fn exact(data: &[u8], want: &[u8]) {
    let mut reader = BzReader::new(data);
    let mut offset = 0;
    let mut buf = [0; 65536];
    loop {
        let n = reader.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        assert!(want[offset..].starts_with(&buf[..n]));
        offset += n;
    }
    assert_eq!(offset, want.len());
    assert!(reader.fill_buf().unwrap().is_empty());
    assert!(reader.fill_buf().unwrap().is_empty());
    assert_eq!(reader.read(&mut buf).unwrap(), 0);
    if want.len() < 300_000_000 {
        let mut reader = BzReader::new(data);
        let mut offset = 0;
        for size in [1, 13, 7, 4093, 31, 8192] {
            let n = reader.read(&mut buf[..size]).unwrap();
            assert!(want[offset..].starts_with(&buf[..n]));
            offset += n;
        }
        for _ in 0..3 {
            let page = reader.fill_buf().unwrap();
            let n = page.len();
            assert!(want[offset..].starts_with(page));
            reader.consume(n);
            offset += n;
        }
        let mut v = vec![11, 12];
        reader.read_to_end(&mut v).unwrap();
        assert!(v[..2] == [11, 12] && v[2..] == want[offset..]);
    }
}
struct Fault<'a> {
    first: &'a [u8],
    second: &'a [u8],
    fired: bool,
}
impl Read for Fault<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if !self.first.is_empty() {
            return self.first.read(buf);
        }
        if !self.fired {
            self.fired = true;
            return Err(io::Error::other("source fault"));
        }
        self.second.read(buf)
    }
}
// A length-delimited record for each read, including two reads after the first
// terminal event. Comparing the transcripts checks prefix content and error metadata.
fn record(src: impl Read, out: &mut impl Write) {
    let mut r = BzReader::new(src);
    let mut terminal = 0;
    let mut buf = [0; 4093];
    while terminal < 3 {
        match r.read(&mut buf) {
            Ok(n) => {
                out.write_all(&(n as u64).to_le_bytes()).unwrap();
                out.write_all(&buf[..n]).unwrap();
                terminal += usize::from(n == 0);
            }
            Err(e) => {
                let msg = format!("{e:?}");
                out.write_all(&u64::MAX.to_le_bytes()).unwrap();
                out.write_all(&(msg.len() as u64).to_le_bytes()).unwrap();
                out.write_all(msg.as_bytes()).unwrap();
                terminal += 1;
            }
        }
    }
}
fn main() {
    let a: Vec<_> = std::env::args().collect();
    let data = fs::read(&a[1]).unwrap();
    if a[2] != "mutate" {
        exact(&data, &fs::read(&a[2]).unwrap());
        println!("{} exact", a[1]);
        return;
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    record(
        Fault {
            first: &data,
            second: &data,
            fired: false,
        },
        &mut out,
    );
    let mut seed = 1234567u64;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed as usize
    };
    for i in 0..1024 {
        let mut d = data.clone();
        match i % 5 {
            0 => d[4 + next() % 14] ^= 1 << (next() % 8),
            1 => d.truncate(next() % d.len()),
            2 => {
                let j = d.len() - 1 - next() % 10;
                d[j] ^= 1 << (next() % 8);
            }
            _ => d[next() % data.len()] ^= 1 << (next() % 8),
        }
        if i % 17 == 0 {
            d = [&data[..], &d[..]].concat();
        }
        record(&d[..], &mut out);
    }
    out.flush().unwrap();
}
