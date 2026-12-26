fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let len: usize = a[2].parse().unwrap();
    let mut dst = mibz2_zero(len + (4 << 20));
    println!("DST {} {}", dst.as_ptr() as usize, dst.len());
    println!("MARK {}", mibz2::placed::contiguous::MARKS.as_ptr() as usize);
    let n = mibz2::placed::contiguous::try_decode_into(&data, &mut dst, 1).expect("direct route");
    assert_eq!(n, len);
    for v in mibz2::placed::contiguous::JOBS.lock().unwrap().iter() { println!("JOB {}", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ")); }
}
fn mibz2_zero(n: usize) -> Vec<u8> { vec![0u8; n] }
