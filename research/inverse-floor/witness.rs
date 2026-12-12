// Two paths of the actual unchanged public decoder, offline validity only.
#![forbid(unsafe_code)]
use mibz2::BzReader;
use std::io::{Cursor,Read};
fn main(){
    let mut args=std::env::args().skip(1);
    let data=std::fs::read(args.next().unwrap()).unwrap();
    let raw=std::fs::read(args.next().unwrap()).unwrap();
    assert_eq!(raw.len(),209700196);
    let mut out=vec![];
    BzReader::new(&data[..]).read_to_end(&mut out).unwrap();
    assert_eq!(out.len(),raw.len());
    assert!(out==raw);
    out.clear();
    BzReader::parallel(Cursor::new(data),4).read_to_end(&mut out).unwrap();
    assert!(out==raw);
    println!("BzReader sequential and parallel(4) agree on all {} bytes",out.len());
}
