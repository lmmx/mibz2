use crate::{
    block::{CompactSymbols as B, SymBuf},
    bwt::{InverseBwt, OpenCells},
    runs, Kernels, Scratch,
};
fn clone_block(b: &B) -> B {
    B {
        crc: b.crc,
        orig_ptr: b.orig_ptr,
        seq_to_unseq: b.seq_to_unseq,
        syms: b.syms.clone(),
        eob: b.eob,
        max_len: b.max_len,
    }
}

pub fn check() {
    let mut base = Scratch::<OpenCells>::default();
    let mut test = Scratch::<OpenCells>::default();
    let mut r = runs::Runs::default();
    let mut t = runs::Runs::default();
    let mut x = Vec::new();
    let mut y = Vec::new();
    let k = Kernels::detect();
    let mut counts = [0usize; 5];
    let mut pair = |b: &B| {
        let a = crate::control_owned(&mut clone_block(b), k, &mut base, |_, _| Vec::new());
        let z = crate::decode_owned(&mut clone_block(b), k, &mut test, |_, _| Vec::new());
        assert!(a == z, "output/error mismatch at {:?}", counts);
        counts[0] += 1;
        counts[1] += usize::from(a.is_err());
        if let Err(crate::ErrorKind::BlockCrc { computed, .. }) = a {
            let mut ok = clone_block(b);
            ok.crc = computed;
            let a = crate::control_owned(&mut clone_block(&ok), k, &mut base, |_, _| Vec::new())
                .unwrap();
            let z = crate::decode_owned(&mut ok, k, &mut test, |_, _| Vec::new()).unwrap();
            assert!(a == z);
            counts[4] += 1;
        }
        if let Some(n) = runs::ordinal_front(b, &mut t, k) {
            counts[2] += 1;
            assert_eq!(runs::front_compact(b, &mut r, k), Ok(n));
            let p = b.orig_ptr;
            x.clear();
            y.clear();
            assert!(base.inverse.invert_runs(&r, n, p, &mut x, k));
            test.inverse.apply_ordinal(&t, n, p, &mut y);
            assert!(x == y, "inverse mismatch at {:?}", counts);
            counts[3] += n;
        }
    };
    let mut state = 17u64;
    let mut rnd = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state as usize
    };
    let mut b = B {
        crc: 0,
        orig_ptr: 0,
        seq_to_unseq: std::array::from_fn(|i| i as u8),
        syms: SymBuf::default(),
        eob: 65,
        max_len: 900000,
    };
    // Literal 2 exchanges the first two symbols. Exercise seams, exact
    // powers, cap splitting, thick primary, short cycles and invalid marks.
    for i in 0..2100 {
        let mut n = 0;
        b.syms.clear();
        let size = match i {
            0..30 => 76000 + i,
            30..360 => 2400 + rnd() % 1050,
            _ => 20 + rnd() % 350,
        };
        for j in 0..size {
            let mut w = if j % 20 == 0 {
                [16, 17, 126, 127, 128, 254, 255, 256][rnd() % 8]
            } else {
                1 + rnd() % 3
            };
            n += w;
            b.syms.bytes.push(if i % 4 == 0 {
                2
            } else {
                2 + (rnd() % 63) as u8
            });
            while w > 1 {
                b.syms.bytes.push((w & 1) as u8);
                w >>= 1;
            }
        }
        for p in [0, 1, n / 2, n - 1, n] {
            b.orig_ptr = p as u32;
            pair(&b);
        }
    }
    // Put one marked strip on either side of two 16-bit epoch cuts.
    // Every literal is rank 1. There are two distinct active bytes.
    for boundary in [65_536usize, 131_072usize] {
        for before in boundary - 2..=boundary + 2 {
            for w in [17usize, 127, 128, 299_000] {
                b.syms.clear();
                b.syms.bytes.resize(before, 2);
                b.syms.bytes.push(2);
                let mut left = w;
                while left > 1 {
                    b.syms.bytes.push((left & 1) as u8);
                    left >>= 1;
                }
                // A second strip brings record density into the outright band.
                let mut more = 890_000 - before - w - 200;
                b.syms.bytes.extend(std::iter::repeat_n(2, 201));
                while more > 1 {
                    b.syms.bytes.push((more & 1) as u8);
                    more >>= 1;
                }
                for p in [before - 1, before, before + 1, before + w - 1, before + w] {
                    b.orig_ptr = p as u32;
                    pair(&b);
                }
            }
        }
    }
    for i in 0..2400 {
        b.syms.clear();
        b.orig_ptr = (rnd() % 100) as u32;
        b.max_len = [99, 100000, 900000][i % 3];
        b.seq_to_unseq[1] = u8::from(i % 7 != 0);
        let n = rnd() % 450;
        for _ in 0..n {
            b.syms.bytes.push(if rnd() % 4 == 0 {
                2 + (rnd() % 63) as u8
            } else {
                (rnd() & 1) as u8
            });
        }
        if i % 5 == 0 {
            b.syms.bytes.extend(std::iter::repeat_n(0, 23));
        }
        pair(&b);
    }
    println!("cases errors accepted raw-rows positive-rechecks {counts:?}");
    assert!(counts[2] > 1400);
}
