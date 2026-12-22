fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&args[2]).expect("read corpus");
    let out = match args[1].as_str() {
        "prog" => mibz2::kernel_bench_capture_prog(&data),
        other => panic!("unknown mode {other}"),
    };
    eprintln!("captured: {} decoded bytes", out.len());
}
