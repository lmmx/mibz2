//! usage: cfe-counterexamples DIR : the made blocks as files in DIR, each a stream of its own with no end mark; `../join/tests/made_files.py` sets them between sound ones
//! and has whole decoders compared
use cfe_counterexamples::*;

/// The block with the least origin from 0 on with which nothing is wrong but its checksum
fn sound(block: impl Fn(u32) -> Vec<u8>) -> Vec<u8> {
    let whole = |b: &[u8]| [b"BZh9", b, &[0; 16]].concat();
    let fits = |p: &u32| mibz2::decode_parallel(&whole(&block(*p)), 1).is_err_and(|e| matches!(e.kind, mibz2::ErrorKind::BlockCrc { .. }));
    block((0..200).find(fits).expect("an origin"))
}

fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("a directory"));
    std::fs::create_dir_all(&dir).unwrap();
    let xyz = *b"xyz";
    let all: Vec<u8> = (0..=255).collect();
    let turns = |n: usize, run: usize| -> Vec<u16> { (0..n).flat_map(|i| std::iter::once(2 + (i & 1) as u16).chain(std::iter::repeat_n(0, run))).collect() };
    let g = &mut Rng(0xCFE0_0011);
    let mut made: Vec<(String, Vec<u8>)> = vec![
        ("deepest".into(), block(&all, &deepest(256), &(0..257).chain((0..257).rev()).collect::<Vec<u16>>(), 0, 2, 0).done(0)),
        // (long enough for a lane to be given it, and an origin from which its bytes are in order)
        ("deepest-255".into(), sound(|p| block(&all[..255], &deepest(255), &(0..256).chain((0..256).rev()).collect::<Vec<u16>>().repeat(12), p, 2, 0).done(0))),
        ("selectors-18050".into(), block(&xyz, &balanced(5), &turns(60, 1), 0, 2, 18_050).done(0)),
        ("strips-one-too-many".into(), block(&xyz, &balanced(5), &[turns(NARROW_STRIPS + 1, 5), vec![2]].concat(), 0, 2, 0).done(0)),
        ("strips-the-most".into(), block(&xyz, &balanced(5), &[turns(NARROW_STRIPS, 5), vec![2]].concat(), 0, 2, 0).done(0)),
    ];
    made.extend((0..8).map(|lead| (format!("steps-{lead}"), steps(lead, 28, 2))));
    made.extend((0..4).map(|k| (format!("tight-{k}"), tight(g, 256, 400))));
    made.extend((0..4).map(|k| (format!("tight-255-{k}"), tight(g, 255, 400))));
    made.extend([0, 65_535, 65_536, 65_567, 65_600].map(|p| {
        let s = [turns(4096, 4), turns(2, 5), turns(10_000, 2)].concat();
        (format!("rows-{p}"), block(&xyz, &balanced(5), &s, p, 2, 0).done(0))
    }));
    // the same about the 65,536th row, with so few runs for its rows, and so many symbols, that the dense front takes the block
    made.extend([0, 65_535, 65_536, 65_567, 65_600].map(|p| {
        let s = [turns(4096, 4), turns(2, 5), turns(3_200, 4)].concat();
        (format!("rows-taken-{p}"), sound(|more| block(&xyz, &balanced(5), &s, p + more, 2, 0).done(0)))
    }));
    // 65,535, 65,536 and 65,537 rows in all, by codes so long that the block is a full one. From 65,536 on the constructor is asked. In a file of level 1:
    // in one of level 9 no block of so few rows has the symbols that the front asks for
    made.extend([65_535usize, 65_536, 65_537].map(|n| {
        let s = [turns(4095, 4), vec![3; n - 4095 * 16]].concat();
        (format!("rows-in-all-{n}"), sound(|p| block(&xyz, &[4; 5], &s, p, 2, 0).done(0)))
    }));
    let good = block(&xyz, &balanced(5), &turns(20_000, 4), 77, 2, 0);
    // (every file ends in an error, which two decoders must agree on)
    for (name, b) in &made {
        let level = if name.starts_with("rows-in-all") { b"BZh1" } else { b"BZh9" };
        std::fs::write(dir.join(format!("{name}.bz2")), [level, &b[..]].concat()).unwrap();
    }
    std::fs::write(dir.join("sound-first.bz2"), [b"BZh9", &good.done(0)[..]].concat()).unwrap();
    println!("{} files", made.len() + 1);
}
