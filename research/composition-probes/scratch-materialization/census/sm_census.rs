//! Run exact scratch-materialization census over bzip2 corpora (exact CRC + output length).
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("usage: sm_census OUT.jsonl CORPUS.bz2...");
        std::process::exit(2);
    }
    let mut out_f = std::io::BufWriter::new(std::fs::File::create(&args[1]).unwrap());
    for path in &args[2..] {
        let data = std::fs::read(path).unwrap();
        let (nblocks, decoded, logs) = mibz2::sm_run_census(&data);
        let name = std::path::Path::new(path).file_name().unwrap().to_string_lossy();
        let mut nprog = 0usize;
        let mut nset = 0usize;
        let mut nfb = 0usize;
        for line in &logs {
            if line.contains("\"route\":\"program\"") { nprog += 1; }
            else if line.contains("\"route\":\"settled\"") { nset += 1; }
            else { nfb += 1; }
            // inject corpus name
            writeln!(out_f, "{{\"corpus\":\"{}\",{}", name, &line[1..]).unwrap();
        }
        // verify decode matches standard decode_parallel on small enough files (<100MB decoded)
        if decoded.len() < 300_000_000 {
            let ref_out = mibz2::decode_parallel(&data, 2).expect("decode_parallel ref");
            assert_eq!(decoded, ref_out, "MISMATCH against decode_parallel on {name}!");
        }
        eprintln!("{name}: {nblocks} blocks ({nprog} program, {nset} settled, {nfb} fallback), {} decoded bytes [EXACT]", decoded.len());
    }
}
