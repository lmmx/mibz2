#![forbid(unsafe_code)]
#![allow(dead_code)]
mod cells;
mod ribbon;
mod schedule;
use cells::{render, Adjacent, Input, Units};
use mibz2::Sheet;
use ribbon::Ribbon;

fn verify<T: Input>(s: &T, a: &[u8], guard: usize) {
    let mut o = vec![111u8; guard];
    o.resize(a.len() + guard + 120, 53);
    let r = render::<_, true>(s, &mut o, guard).unwrap();
    assert_eq!(r, !mibz2::crc::update_bytewise(!0, a));
    assert_eq!(o[guard..], *a);
    assert!(o[..guard].iter().all(|&x| x == 111));
    o.truncate(guard);
    assert!(render::<_, false>(s, &mut o, guard).is_none());
    assert_eq!(o[guard..], *a);
}
fn main() {
    let mut state = 12121055u32;
    let mut draw = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as usize
    };
    let mut checks = 0;
    for n in (0usize..1500).chain([8191, 8192, 8193, 65535, 900000, 2097152]) {
        let a: Vec<u8> = (0..n).map(|_| draw() as u8).collect();
        let mut bank = a.clone();
        bank.resize(n.div_ceil(32) * 32, 0);
        let u = Units {
            n,
            ops: (0..n.div_ceil(32)).map(|i| i as u16).collect(),
            cut: 0,
            bank,
        };
        verify(&u, &a, draw() % 65);
        let z = Adjacent {
            n,
            ops: (0..n.div_ceil(32))
                .map(|j| {
                    let off = if j == 0 {
                        0
                    } else {
                        draw() % 32.min(n - 32 * j)
                    };
                    (((j * 32 + 32) << 5) | off) as u32
                })
                .collect(),
            bank: {
                let mut v = vec![0; 32];
                v.extend_from_slice(&a);
                v.resize(32 + n + 64, 0);
                v
            },
        };
        verify(&z, &a, draw() % 65);
        checks += 2;
    }
    let mut sum = 0;
    for _ in 0..5000 {
        let mut c = Sheet {
            ids: vec![],
            slots: vec![],
            lens: vec![],
            raw: vec![],
            n: 0,
        };
        let codes = 1 + draw() % 22;
        for _ in 0..codes {
            let n = if draw() % 5 == 0 {
                draw() % 17
            } else {
                draw() % 160
            };
            let mut x = [0u8; 16];
            if n < 17 {
                for a in &mut x[..n] {
                    *a = draw() as u8;
                }
                c.lens.push(n as u8);
            } else {
                let i = c.raw.len() as u32;
                c.raw.extend((0..n).map(|_| draw() as u8));
                x[..4].copy_from_slice(&i.to_le_bytes());
                x[4..8].copy_from_slice(&(i + n as u32).to_le_bytes());
                c.lens.push(255);
            }
            c.slots.push(x);
        }
        let mut refbytes = vec![];
        for _ in 0..draw() % 130 {
            let id = draw() % codes;
            refbytes.extend_from_slice(c.lookup(id));
            c.ids.push(id as u16);
        }
        c.n = refbytes.len();
        let u = Units::new(&c);
        let (r, _) = Ribbon::new(&c, 32, 64, false);
        let z = Adjacent::new(&r);
        verify(&u, &refbytes, draw() % 49);
        verify(&z, &refbytes, draw() % 49);
        checks += 2;
        sum += refbytes.len();
    }
    println!("{checks} fused and separate render checks including 5000 grammars ({sum} bytes), CRC bytewise");
}
