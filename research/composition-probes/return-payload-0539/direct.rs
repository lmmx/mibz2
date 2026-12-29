// Release driver staged with the library. Force only the worker budget when requested.
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let copies: usize = args[3].parse().unwrap();
    let workers: usize = args[4].parse().unwrap();
    let rounds: usize = args[5].parse().unwrap();
    let input = std::fs::read(&args[1]).unwrap().repeat(copies);
    let expected = (args[2] != "-").then(|| std::fs::read(&args[2]).unwrap());
    for round in 0..rounds {
        let t = std::time::Instant::now();
        let attempt = placed::contiguous::budget::attempt_budget(
            &input,
            workers,
            placed::contiguous::MAX_OUTPUT,
        );
        let result = match attempt {
            Some((buf, w)) => Ok((buf, w)),
            None => decode_parallel(&input, workers).map(|v| (v, 0)),
        };
        let ns = t.elapsed().as_nanos();
        match result {
            Err(e) => {
                assert!(expected.is_none());
                println!("err {e:?}");
            }
            Ok((buf, used)) => {
                if let Some(want) = &expected {
                    assert_eq!(buf.len(), want.len() * copies);
                    assert!(buf.chunks(want.len().max(1)).all(|x| x == want));
                }
                let hash = buf.iter().fold(0xcbf29ce484222325u64, |h, b| {
                    (h ^ u64::from(*b)).wrapping_mul(1099511628211)
                });
                println!("ok {round} {used} {ns} {} {hash:016x}", buf.len());
            }
        }
    }
}
