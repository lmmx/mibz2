//! `cfe_lanes::check` with the fast builder of `tables`
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    cfe_lanes::check::run::<cfe_tables_with_lanes::Quick>(&a);
}
