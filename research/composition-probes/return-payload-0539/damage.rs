// Direct and public paths, including all bytes and exact error on fallback.
fn asu(x: &mut &[u8]) -> usize {
    let (a, b) = x.split_at(4);
    *x = b;
    u32::from_le_bytes(a.try_into().unwrap()) as usize
}
fn main() {
    use std::io::Write;
    let args: Vec<_> = std::env::args().collect();
    let w = std::path::PathBuf::from(&args[1]);
    let mut dest = std::io::BufWriter::new(std::fs::File::create_new(w.join(&args[2])).unwrap());
    let raw = std::fs::read(w.join("damage.bin")).unwrap();
    let expected = std::fs::read(w.join("clean.bin")).unwrap();
    let mut want = expected.as_slice();
    let mut data = raw.as_slice();
    let mut n = 0;
    let mut good = 0;
    let mut checked = 0;
    println!("id,n,w,status,bytes,trace");
    while !data.is_empty() {
        let id = asu(&mut data);
        assert_eq!(id, n);
        let len = asu(&mut data);
        let (z, rest) = data.split_at(len);
        data = rest;
        let verify = if !want.is_empty() && asu(&mut &*want) == id {
            asu(&mut want);
            let size = asu(&mut want);
            let (b, rem) = want.split_at(size);
            want = rem;
            checked += 1;
            Some(b)
        } else {
            None
        };
        for workers in [1, 4] {
            let direct = placed::contiguous::budget::attempt_budget(
                z,
                workers,
                placed::contiguous::MAX_OUTPUT,
            );
            let public = decode_parallel(z, workers);
            let used = match &direct {
                Some((bytes, k)) => {
                    assert!(
                        public.as_ref().is_ok_and(|x| x == bytes),
                        "wrong direct {id} {workers}"
                    );
                    *k
                }
                None => 0,
            };
            if let Some(bytes) = verify {
                assert!(
                    public.as_ref().is_ok_and(|x| x == bytes),
                    "oracle {id} {workers}"
                );
            }
            match public {
                Ok(out) => {
                    let hash = out.iter().fold(0xcbf29ce484222325u64, |a, &x| {
                        (a ^ u64::from(x)).wrapping_mul(0x100000001b3)
                    });
                    println!("{id},{workers},{used},ok,{},{hash:016x}", out.len());
                    for x in [id, workers, used, out.len()] {
                        dest.write_all(&(x as u64).to_le_bytes()).unwrap();
                    }
                    dest.write_all(&out).unwrap();
                    good += 1;
                }
                Err(err) => {
                    let message = format!("{err:?}");
                    println!("{id},{workers},0,err,0,{}", message.replace(',', "|"));
                    for x in [id, workers, 0, usize::MAX, message.len()] {
                        dest.write_all(&(x as u64).to_le_bytes()).unwrap();
                    }
                    dest.write_all(message.as_bytes()).unwrap();
                }
            }
        }
        n += 1;
    }
    dest.flush().unwrap();
    assert!(want.is_empty() && checked == 32 && n == 1639);
    eprintln!(
        "cases {n} calls {} good {good} errors {} clean {}",
        n * 2,
        n * 2 - good,
        2 * checked
    );
    // REVIEW_BYTES
}
