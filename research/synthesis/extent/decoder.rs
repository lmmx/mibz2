use std::fs::read;
use std::io::Read;
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(std::env::args_os().nth(1).unwrap());
    let mut payload = Vec::new();
    let mut expected = Vec::new();
    for stem in ["a", "b", "both"] {
        if stem != "both" {
            payload.extend(read(dir.join(format!("{stem}.bz2"))).unwrap());
            expected.extend(read(dir.join(format!("{stem}.raw"))).unwrap());
        }
        let range = if stem == "b" { 264.. } else { 0.. };
        let start = if stem == "b" { 872 } else { 0 };
        let source = &payload[range];
        assert_eq!(mibz2::decode(source).unwrap(), expected[start..]);
        let mut answer = Vec::new();
        mibz2::BzReader::new(source)
            .read_to_end(&mut answer)
            .unwrap();
        assert_eq!(answer, expected[start..]);
        println!("{} {} {}", stem, source.len(), answer.len());
    }
}
