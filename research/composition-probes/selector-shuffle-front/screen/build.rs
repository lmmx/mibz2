//! The reference is the tree's own `src/block.rs`: its tests dropped, its inner attributes
//! lifted out (an `include!` cannot hold them) and `read_selectors` made visible, nothing else.
use std::{env, fs, path::Path};
fn main() {
    for (from, to) in [("../../../../src/block.rs", "ref_block.rs"), ("src/cand_block.rs", "cand_block.rs")] {
        println!("cargo:rerun-if-changed={from}");
        let s = fs::read_to_string(from).unwrap();
        let s = s.split("#[cfg(test)]\nmod tests {").next().unwrap();
        let s: String = s
            .lines()
            .filter(|l| !l.starts_with("#![") && !l.starts_with("//!"))
            .map(|l| format!("{l}\n"))
            .collect();
        let s = s.replace("\nfn read_selectors(", "\npub(crate) fn read_selectors(");
        fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join(to), s).unwrap();
    }
}
