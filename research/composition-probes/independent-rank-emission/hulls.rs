//! E9 oracle. Treat every final band as the paid decision unit.
#![forbid(unsafe_code)]
#[allow(dead_code)]
mod specimen;
use specimen::{blocks, Block};
use std::path::Path;
fn count(b: &Block) -> [usize; 17] {
    // Offline run ends make all hull predicates exact, even over several bands.
    let mut code_end = vec![b.m; b.m];
    let mut trans_end = vec![b.m; b.m];
    for i in (0..b.m - 1).rev() {
        if b.code(i) == b.code(i + 1) {
            code_end[i] = code_end[i + 1];
            if b.target(i) + 1 == b.target(i + 1) {
                trans_end[i] = trans_end[i + 1];
            } else {
                trans_end[i] = i + 1;
            }
        } else {
            code_end[i] = i + 1;
            trans_end[i] = i + 1;
        }
    }
    let mut s = [0usize; 17];
    s[0] = b.m;
    s[1] = b.bands.len();
    let mut owners = vec![usize::MAX; b.m];
    for (i, &(x, w, _)) in b.bands.iter().enumerate() {
        for owner in &mut owners[x..x + w] {
            assert_eq!(*owner, usize::MAX);
            *owner = i;
        }
    }
    assert!(!owners.contains(&usize::MAX));
    for (i, &(x, w, c)) in b.bands.iter().enumerate() {
        let first = b.target(x);
        let last = b.target(x + w - 1);
        let edited = (x..x + w).any(|z| b.code(z) != c);
        let ordered = (x + 1..x + w).all(|z| b.target(z) > b.target(z - 1));
        let pair = code_end[x] >= x + w && (x..x + w).all(|z| b.code(b.target(z)) == b.code(first));
        let hull = pair && ordered && code_end[first] > last;
        let source = hull && last + 1 == first + w;
        let suffix = hull && trans_end[first] > last;
        let eligible = source || suffix;
        s[2] += w * edited as usize;
        s[3] += w * (!ordered) as usize;
        s[4] += w * pair as usize;
        s[5] += w * hull as usize;
        s[6] += w * source as usize;
        s[7] += w * suffix as usize;
        s[8] += w * eligible as usize;
        s[9] += w * (eligible && w == 1) as usize;
        s[10] += w * (eligible && w >= 4) as usize;
        s[11] += w * (eligible && w >= 8) as usize;
        s[12] += w * (eligible && b.code(x) < 256 && b.code(first) < 256) as usize;
        s[13] += w * (eligible && owners[first] == owners[last]) as usize;
        s[14] += w * (eligible && owners[first] == owners[last] && owners[first] < i) as usize;
        s[15] +=
            w * (eligible && b.word(b.code(x)).len() + b.word(b.code(first)).len() <= 16) as usize;
        s[16] += eligible as usize;
        if eligible {
            for z in x..x + w {
                let y = b.target(z);
                assert!(first <= y && y <= last);
                let actual = b.target(y);
                if source {
                    assert_eq!(actual, b.target(first + z - x));
                }
                if suffix {
                    assert_eq!(actual, b.target(first) + (y - first));
                }
            }
        }
    }
    s
}
fn main() {
    println!("m bands edited_band unordered pair hull source suffix either single wide eight literals same_band earlier inline qualifying_bands");
    for b in blocks(Path::new(&std::env::args().nth(1).unwrap())) {
        println!("{}", count(&b).map(|n| n.to_string()).join(" "));
    }
}
