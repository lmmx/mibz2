use std::io::Write;
fn main() {
    let a = std::env::args().collect::<Vec<_>>();
    let data = std::fs::read(&a[1]).unwrap();
    let n = a[2].parse::<usize>().unwrap();
    let w = std::time::Instant::now();
    let bytes = if n == 1 {
        decode(&data)
    } else {
        decode_parallel(&data, n)
    }
    .unwrap();
    let length = bytes.len();
    if a.len() > 3 {
        std::io::stdout().lock().write_all(&bytes).unwrap();
    }
    std::hint::black_box(&bytes);
    drop(bytes);
    let ns = w.elapsed().as_nanos();
    if a.len() == 3 {
        println!("{length} {ns}");
    }
}
