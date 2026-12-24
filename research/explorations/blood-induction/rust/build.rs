fn main() {
    let work = std::fs::canonicalize("../work").unwrap();
    println!("cargo:rustc-link-search=native={}", work.display());
    println!("cargo:rustc-link-lib=static=induct");
    println!("cargo:rerun-if-changed=../work/libinduct.a");
}
