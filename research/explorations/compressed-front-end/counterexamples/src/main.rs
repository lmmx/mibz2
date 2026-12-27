//! usage: cfe-counterexamples DIR : the made blocks as files in DIR, each a stream of its own with no end mark; `../join/tests/made_files.py` sets them between sound ones
//! and has whole decoders compared
use cfe_counterexamples::*;

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("a directory"));
    std::fs::create_dir_all(&dir).unwrap();
    let xyz = *b"xyz";
    let all: Vec<u8> = (0..=255).collect();
    let turns = |n: usize, run: usize| -> Vec<u16> { (0..n).flat_map(|i| std::iter::once(2 + (i & 1) as u16).chain(std::iter::repeat_n(0, run))).collect() };
    let g = &mut Rng(0xCFE0_0011);
    let mut made: Vec<(String, Vec<u8>)> = vec![
        ("deepest".into(), block(&all, &deepest(), &(0..257).chain((0..257).rev()).collect::<Vec<u16>>(), 0, 2, 0).done(0)),
        ("selectors-18050".into(), block(&xyz, &balanced(5), &turns(60, 1), 0, 2, 18_050).done(0)),
        ("strips-one-too-many".into(), block(&xyz, &balanced(5), &[turns(NARROW_STRIPS + 1, 5), vec![2]].concat(), 0, 2, 0).done(0)),
        ("strips-the-most".into(), block(&xyz, &balanced(5), &[turns(NARROW_STRIPS, 5), vec![2]].concat(), 0, 2, 0).done(0)),
    ];
    made.extend((0..8).map(|lead| (format!("steps-{lead}"), steps(lead, 28, 2))));
    made.extend((0..4).map(|k| (format!("tight-{k}"), tight(g, 400))));
    made.extend([0, 65_535, 65_536, 65_567, 65_600].map(|p| {
        let s = [turns(4096, 4), turns(2, 5), turns(10_000, 2)].concat();
        (format!("rows-{p}"), block(&xyz, &balanced(5), &s, p, 2, 0).done(0))
    }));
    let good = block(&xyz, &balanced(5), &turns(20_000, 4), 77, 2, 0);
    // (every file ends in an error, which two decoders must agree on)
    for (name, b) in &made {
        std::fs::write(dir.join(format!("{name}.bz2")), [b"BZh9", &b[..]].concat()).unwrap();
    }
    std::fs::write(dir.join("sound-first.bz2"), [b"BZh9", &good.done(0)[..]].concat()).unwrap();
    println!("{} files", made.len() + 1);
}
