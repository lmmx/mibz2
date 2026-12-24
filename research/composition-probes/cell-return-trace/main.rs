#![forbid(unsafe_code)]
fn main() {
    let mut args = std::env::args().skip(1);
    let mode = match args.next().unwrap().as_str() {
        "audit" => 1,
        "measure" => 2,
        _ => panic!("expected audit or measure"),
    };
    let bytes = std::fs::read(args.next().unwrap()).unwrap();
    assert!(args.next().is_none());
    mibz2::cell_trial(&bytes, mode);
}
