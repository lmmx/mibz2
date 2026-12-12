mod actual;
struct Check {
    t: actual::Reader,
    a: Vec<u8>,
    count: usize,
    short: usize,
}
impl Check {
    fn test(&mut self, l: &[u8], p: usize) {
        let mut recs = Vec::<u16>::new();
        for &c in l {
            if let Some(r) = recs.last_mut() {
                if (*r >> 8) as u8 == c && *r & 255 < 127 {
                    *r += 1;
                    continue;
                }
            }
            recs.push((u16::from(c) << 8) + 1);
        }
        let mut order: Vec<_> = (0..l.len()).collect();
        order.sort_by_key(|&x| l[x]);
        let mut x = p;
        let mut g = vec![];
        let mut first = 0;
        for i in 0..l.len() {
            x = order[x];
            g.push(l[x]);
            if first == 0 && x == p {
                first = i + 1;
            }
        }
        for k in 0..3 {
            let mut run = |t: &mut actual::Reader| match k {
                0 => t.run::<0>(&recs, l.len() as u32, p as u32, &mut self.a),
                1 => t.run::<1>(&recs, l.len() as u32, p as u32, &mut self.a),
                _ => t.run::<2>(&recs, l.len() as u32, p as u32, &mut self.a),
            };
            let lap = run(&mut self.t);
            assert!(lap == first && self.a == g, "{k} {p} {}", l.len());
            self.count += 1;
            self.short += usize::from(first < l.len());
        }
    }
}
fn main() {
    let mut c = Check {
        t: actual::Reader::default(),
        a: vec![],
        count: 0,
        short: 0,
    };
    for (a, h) in [(2usize, 13), (3, 9)] {
        for m in 1..=h {
            for mut j in 0..a.pow(m) {
                let l: Vec<u8> = (0..m)
                    .map(|_| {
                        let v = j % a;
                        j /= a;
                        (v * 255 / (a - 1)) as u8
                    })
                    .collect();
                for i in 0..l.len() {
                    c.test(&l, i);
                }
            }
        }
    }
    println!("small {} short {}", c.count, c.short);
    let mut seed = 0x89abe907ab1cdff3u64;
    let mut u = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for f in 0..3000 {
        let n = (u() as usize % 4000) + 1;
        let mut l = Vec::new();
        let a = 2 + u() % 255;
        while l.len() < n {
            let v = (u() % a) as u8;
            let w = 1 + (u() % (1u64 << (f % 11))) as usize;
            l.resize(n.min(l.len() + w), v);
        }
        c.test(&l, u() as usize % n);
    }
    for n in [126, 127, 128, 254, 255, 256, 4096, 65535, 899981, 900000] {
        let mut l = vec![0; n];
        for i in [0, 1, n / 3, n - 2, n - 1] {
            l[i] = 1;
            c.test(&l, i);
        }
    }
    println!("total {} short {}", c.count, c.short);
}
