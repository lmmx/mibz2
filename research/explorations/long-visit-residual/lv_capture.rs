fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).expect("read");
    let out = mibz2::kernel_bench_capture_prog(&data);
    eprintln!("captured {} decoded bytes", out.len());
}
