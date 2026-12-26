//! `cfe_lanes::check` with the slow builder
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    cfe_lanes::check::run::<cfe_lanes::tree::Plain>(&a);
}
