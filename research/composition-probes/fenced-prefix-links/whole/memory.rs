//! One process, one fresh attempt. Separate from every wall sample.
#![forbid(unsafe_code)]
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let data = std::fs::read(&args[1]).unwrap();
    let n = args[3].parse().unwrap();
    let (bytes, workers) = if args[2] == "stock" {
        let (x, w) = stock::priced_call(&data, n);
        (x.unwrap(), w)
    } else {
        let (x, w) = trial::priced_call(&data, n);
        (x.unwrap(), w)
    };
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let kb = |k: &str| {
        status
            .lines()
            .find(|s| s.starts_with(k))
            .unwrap()
            .split_whitespace()
            .nth(1)
            .unwrap()
            .parse::<u64>()
            .unwrap()
    };
    println!(
        "{} {} {} {} {} {} {} {}",
        args[2],
        n,
        workers,
        data.len(),
        bytes.len(),
        kb("VmHWM:"),
        kb("VmRSS:"),
        kb("VmPeak:")
    );
    std::hint::black_box((&bytes, &data));
}
