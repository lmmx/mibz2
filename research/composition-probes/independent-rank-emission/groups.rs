#![forbid(unsafe_code)]
mod specimen;
use specimen::blocks;
use std::path::Path;
fn main() {
    println!("root visits heads n0 n1 n2 n3 n4 long_heads distinct");
    for b in blocks(Path::new(&std::env::args().nth(1).unwrap())) {
        let mut x = b.root;
        let mut n = 0;
        let mut groups = [0; 5];
        let mut long = 0;
        let mut seen = [false; 256];
        while n < b.m {
            let code = b.code(x);
            long += usize::from(b.lens[code] == 255);
            x = b.target(x);
            n += 1;
            let mut k = 0;
            while n < b.m && k < 4 && b.code(x) < 256 {
                seen[b.code(x)] = true;
                x = b.target(x);
                n += 1;
                k += 1;
            }
            groups[k] += 1;
        }
        assert_eq!(x, b.root);
        println!(
            "{} {} {} {} {} {} {} {} {long} {}",
            b.root,
            b.m,
            groups.iter().sum::<usize>(),
            groups[0],
            groups[1],
            groups[2],
            groups[3],
            groups[4],
            seen.iter().filter(|&&x| x).count()
        );
    }
}
