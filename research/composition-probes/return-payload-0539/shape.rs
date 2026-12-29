#![forbid(unsafe_code)]
mod hbook;
use hbook::Book;
use std::{fs, hint::black_box, time::Instant};
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> &'a [u8] {
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        a
    }
    fn num(&mut self) -> usize {
        u32::from_le_bytes(self.bytes(4).try_into().unwrap()) as usize
    }
}
fn check<const D: usize>(r: &mut Reader<'_>, i: usize, book: &mut Book) {
    let [m, root, bits, size, num] = std::array::from_fn(|_| r.num());
    let edge: Vec<usize> = (0..m).map(|_| r.num()).collect();
    let words: Vec<_> = (0..num)
        .map(|_| {
            let n = r.num();
            r.bytes(n)
        })
        .collect();
    let marker = r.num();
    assert_eq!(marker & !(1 << 30), 96);
    let stop = 65535.min((u32::MAX >> bits) as usize);
    let base = 17 * words.len()
        + words
            .iter()
            .filter(|w| w.len() > 16)
            .map(|w| w.len())
            .sum::<usize>();
    let mut lap = [0; 11];
    for t in &mut lap {
        let start = Instant::now();
        book.clear();
        for &w in black_box(&words) {
            book.add::<D>(w, None);
        }
        black_box(&book);
        *t = start.elapsed().as_nanos();
    }
    let mut aliases = vec![false; book.top + 1];
    for (j, &word) in words.iter().enumerate() {
        let key = book.to[j];
        if j < 256 {
            assert_eq!(key, 16 * j + 1);
        }
        assert!(!std::mem::replace(&mut aliases[key], true));
        assert_eq!(book.view::<D>(key), word);
    }
    let mut z = root;
    let mut seen = vec![false; m];
    let (mut count, mut bytes, mut short, mut big) = (0, 0, 0, 0);
    let admit = book.top < stop;
    for _ in 0..96 {
        loop {
            let page = r.num();
            if page == 65535 {
                break;
            }
            let len = r.num();
            for x in r.bytes(len * 2).chunks_exact(2) {
                let o = u16::from_le_bytes(x.try_into().unwrap()) as usize;
                let key = book.to[o];
                let e = edge[z];
                assert_eq!(o, e >> bits);
                let next = e & ((1 << bits) - 1);
                if admit {
                    let v = ((key << bits) | next) as u32;
                    assert_eq!((v >> bits) as usize, key);
                    assert_eq!(v as usize & ((1 << bits) - 1), next);
                }
                assert!(!std::mem::replace(&mut seen[z], true));
                z = next;
                let w = book.view::<D>(key);
                assert!(w == words[o]);
                count += 1;
                bytes += w.len();
                if key & 15 == 0 {
                    big += 1;
                } else {
                    short += 1;
                }
            }
        }
    }
    assert_eq!((count, bytes, z), (m, size, root));
    let small = book.small.len();
    let large = book.body.len() + 8 * book.pairs.len();
    let used = words.iter().map(|w| w.len()).sum::<usize>();
    let map = book.to.len() * std::mem::size_of::<usize>();
    let k = book.top;
    let far = book.far;
    let ok = usize::from(admit);
    for (j, t) in lap.into_iter().enumerate() {
        println!("{i},{D},{j},{ok},{m},{bits},{num},{size},{short},{big},{used},{base},{small},{large},{map},{far},{k},{stop},{t}");
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data = fs::read(&args[1]).unwrap();
    let mut r = Reader(&data);
    let mut book = Book::default();
    println!(
        "id,arm,round,admit,m,bits,nwords,size,short,big,used,base,small,large,map,far,top,stop,ns"
    );
    let mut i = 0;
    while !r.0.is_empty() {
        match args[2].as_str() {
            "1" => check::<1>(&mut r, i, &mut book),
            "2" => check::<2>(&mut r, i, &mut book),
            "3" => check::<3>(&mut r, i, &mut book),
            _ => panic!(),
        };
        i += 1;
    }
    assert_eq!(i, 117);
}
