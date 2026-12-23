fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let out = mibz2::decode(&data).unwrap();
    eprintln!("{} bytes", out.len());
}
