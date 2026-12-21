fn main() {
    println!("cargo::rustc-check-cfg=cfg(has_ref_libs)");
    println!("cargo::rerun-if-env-changed=BWT_REF_DIR");
    if let Ok(dir) = std::env::var("BWT_REF_DIR") {
        let p = std::path::Path::new(&dir);
        if p.join("liblibsais_2123.a").exists()
            && p.join("liblibsais_2123_timed.a").exists()
            && p.join("libbsc_libsais_2122.a").exists()
        {
            println!("cargo::rustc-link-search=native={dir}");
            println!("cargo::rustc-link-lib=static=libsais_2123");
            println!("cargo::rustc-link-lib=static=libsais_2123_timed");
            println!("cargo::rustc-link-lib=static=bsc_libsais_2122");
            println!("cargo::rustc-cfg=has_ref_libs");
        }
    }
}
