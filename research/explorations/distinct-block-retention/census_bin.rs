use mibz2::dbr_census as d;
use mibz2::stream::{Event, Scanner, SliceSource};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let k = mibz2::Kernels::detect();
    let mut ctx = d::Ctx::default();
    println!("sample\tfile\tblock\ttakes_runs\troute\tok\tn\tout_bytes\thuff_syms\tmtf_runs\trecords\tm\tm_kernel\tstrips\tsteps\tbands\twords\tthick_area\tunit_work\tlongest\topen_nodes\tcopies\tthin_runs_1\tthin_runs_2\tthin_runs_3_4\tthin_runs_5_8\tthin_runs_9_16\tthin_rows_1\tthin_rows_2\tthin_rows_3_4\tthin_rows_5_8\tthin_rows_9_16\tthick_runs_17_32\tthick_runs_33_127\tthick_runs_128_1023\tthick_runs_1024\tthick_rows_17_32\tthick_rows_33_127\tthick_rows_128_1023\tthick_rows_1024\tw1\tw2\tw3_4\tw5_8\tw9_16\tw17\twb1\twb2\twb3_4\twb5_8\twb9_16\twb17\tsucc_w1\tnonascii\tdigits");
    let fields_path = std::env::var("DBR_FIELDS").unwrap_or("/dev/null".into());
    let mut ff = std::io::BufWriter::new(std::fs::File::create(&fields_path).unwrap());
    use std::io::Write;
    writeln!(ff, "sample\tfile\tblock\troute\tfield\tbytes\tretained\tliteral").unwrap();
    for spec in &a[1..] {
        let (sample, path) = spec.split_once('=').unwrap();
        let data = std::fs::read(path).unwrap();
        let file = std::path::Path::new(path).file_name().unwrap().to_string_lossy().to_string();
        let mut sc = Scanner::new(SliceSource(&data));
        let mut syms = Vec::new();
        let mut id = 0;
        while let Ok(Event::Block { symbols: b, .. }) = sc.next(std::mem::take(&mut syms)) {
            if let Some(x) = d::block(&b, k, &mut ctx) {
                let c = &x.kc;
                let j = |v: &[u64]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("\t");
                println!("{sample}\t{file}\t{id}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    u8::from(x.takes_runs), x.route, u8::from(x.ok), x.n, x.out_bytes, x.huff_syms, x.mtf_runs, x.records,
                    x.m, c.retained, x.strips, c.steps, c.bands, c.words, c.thick_area, c.unit_work, c.longest, c.open_nodes, c.copies,
                    j(&x.thin_runs), j(&x.thin_rows), j(&x.thick_runs), j(&x.thick_rows), j(&x.word_rows), j(&x.word_bytes),
                    x.succ_w1, x.nonascii, x.digits);
                for (f, v) in &x.fields {
                    writeln!(ff, "{sample}\t{file}\t{id}\t{}\t{f}\t{}\t{}\t{}", x.route, v[0], v[1], v[2]).unwrap();
                }
            }
            id += 1;
            syms = b.syms;
        }
        eprintln!("{sample} {file}: {id} blocks");
    }
}
