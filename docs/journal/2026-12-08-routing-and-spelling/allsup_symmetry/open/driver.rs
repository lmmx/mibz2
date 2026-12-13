// Usage: price_open <u16le records> <row count> <primary index> <output file>
fn main() {
    let args:Vec<_>=std::env::args().collect();
    let n:usize = args[2].parse().unwrap();
    let p:u32 = args[3].parse().unwrap();
    let b=std::fs::read(&args[1]).unwrap();
    let r:Vec<u16>=b.chunks_exact(2).map(|a|u16::from_le_bytes([a[0],a[1]])).collect();
    assert_eq!(b.len(),2*r.len());
    assert_eq!(r.len(),r.capacity());
    drop(b);
    mibz2::open::price_open_column(&r,n,p,&args[4]);
}
