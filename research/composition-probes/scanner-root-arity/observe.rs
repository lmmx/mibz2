#![forbid(unsafe_code)]
use std::{fs::File, io};

fn main() -> io::Result<()> {
    let f = File::open("corpora/wikidata.bz2")?;
    let mut reader = mibz2::BzReader::parallel(f, 10);
    assert_eq!(
        io::copy(&mut reader, &mut io::stdout().lock())?,
        209_700_196
    );
    Ok(())
}
