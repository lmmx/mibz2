//! usage: price TOOLS OUT PROGRAM ARGS...
//! Steps through the marked parts of a program and prices them by the simulator's present rules, in one go. TOOLS is
//! where tracer/build.sh put the tool. OUT gets a row a stage; a warm-up's stages are its own plus 100. KEEP=FILE
//! keeps the trace for `sim` as well.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let t = cfe_sim::pipe::record(&a[2..], &a[0], 200_000_000);
    if let Some(f) = std::env::var_os("KEEP") {
        t.save(f.to_str().unwrap()).unwrap();
    }
    let r = cfe_sim::model::run(&t, &cfe_sim::model::Config::default());
    if !r.unknown.is_empty() {
        eprintln!("no measured form: {}", r.unknown.join("; "));
    }
    let mut s = String::from("stage\tcycles\tinstructions\tslots\tmispredicts\tl1_misses\tl2_misses\tbytes_in\tbytes_out\trep_bytes\n");
    for (k, r) in &r.regions {
        s += &format!("{k}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", r.cycles, r.insts, r.slots, r.missed, r.miss1, r.miss2, 64 * r.lines_in, 64 * r.lines_out, r.reps);
    }
    std::fs::write(&a[1], s).unwrap();
    println!("{} instructions", t.ids.len());
}
