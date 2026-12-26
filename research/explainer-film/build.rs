fn main() {
    // `include_media_dir!` lists the folder at compile time; Cargo does not watch it for a macro.
    println!("cargo::rerun-if-changed=media");
}
