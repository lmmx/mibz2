//! Compare every valid byte to a file made by lbzip2. For malformed inputs,
//! emit the actual bytes delivered before error as well as the detailed error.
use mibz2::{parallel, BzReader};
use std::io::{Cursor, Read, Write};

fn reader(mut r: impl Read) -> (Vec<u8>, String) {
    let mut buf = Vec::new();
    let result = r.read_to_end(&mut buf);
    (buf, format!("{result:?}"))
}

fn whole(r: Result<Vec<u8>, mibz2::Error>) -> (Vec<u8>, String) {
    match r {
        Ok(b) => (b, "ok".into()),
        Err(e) => (Vec::new(), format!("{e:?}")),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().unwrap();
    let check = mode == "valid";
    let mut out = std::io::stdout().lock();
    for path in args {
        let b = std::fs::read(&path).unwrap();
        let data: &'static [u8] = b.leak();
        let gold = check.then(|| std::fs::read(format!("{path}.out")).unwrap());
        for api in ["one", "whole", "direct", "seq", "stream", "memory", "range"] {
            let (bytes, result) = match api {
                "one" => whole(mibz2::decode(data)),
                "whole" => whole(mibz2::decode_parallel(data, 4)),
                "direct" => parallel::with_machine(parallel::Machine::of(4, 2, 20 << 20), || {
                    parallel::with_general_from(1, || whole(mibz2::decode_parallel(data, 4)))
                }),
                "seq" => reader(BzReader::new(Cursor::new(data))),
                "stream" => reader(BzReader::parallel(Cursor::new(data), 4)),
                "memory" => reader(BzReader::parallel_in_memory(data, 4)),
                _ => {
                    let mut bytes = Vec::new();
                    let result = mibz2::scan(data).try_for_each(|span| {
                        let span = span?;
                        mibz2::decode_blocks(
                            data,
                            span.start_bit,
                            span.end_bit,
                            span.level,
                            mibz2::Kernels::detect(),
                            &mut bytes,
                        )
                        .map(|_| ())
                    });
                    (bytes, format!("{result:?}"))
                }
            };
            writeln!(out, "{api}\t{}\t{result}", bytes.len()).unwrap();
            if let Some(gold) = gold.as_ref() {
                assert!(
                    !result.contains("Err") && bytes == *gold,
                    "{path} {api} {result}"
                );
            } else {
                out.write_all(&bytes).unwrap();
            }
        }
    }
}
