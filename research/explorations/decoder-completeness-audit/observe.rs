// Compare committed prefixes and located errors in all three reader paths.
use mibz2::{BzReader, Error};
use std::io::{self, Read};

fn observe(mut r: impl Read) -> (Vec<u8>, Option<Error>) {
    let mut seen = vec![];
    let mut buf = [0u8; 3];
    loop {
        match r.read(&mut buf) {
            Ok(0) => return (seen, None),
            Ok(k) => seen.extend(&buf[..k]),
            Err(e) => {
                let inner = e.get_ref().and_then(|v| v.downcast_ref::<Error>()).unwrap();
                return (seen, Some(inner.clone()));
            }
        }
    }
}

fn main() {
    let mut data = vec![];
    io::stdin().read_to_end(&mut data).unwrap();
    let obs = observe(BzReader::new(&data[..]));
    assert_eq!(
        obs,
        observe(BzReader::parallel(io::Cursor::new(data.clone()), 2))
    );
    assert_eq!(obs, observe(BzReader::parallel_in_memory(data.clone(), 2)));
    match mibz2::decode(&data) {
        Ok(v) => assert_eq!(obs, (v, None)),
        Err(e) => assert_eq!(obs.1.as_ref(), Some(&e)),
    }
    let pos = |x: Option<u64>| x.map_or_else(|| "-".to_string(), |x| x.to_string());
    if let Some(e) = obs.1 {
        println!("{} {} {:?}", pos(e.block), pos(e.bit), e.kind);
    } else {
        println!("ok");
    }
    for b in obs.0 {
        print!("{b:02x}");
    }
    println!();
}
