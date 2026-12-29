// The subject is copied from the measured safe module. The reference
// expands every *unit*, follows the explicit permutation to its first
// return and then reverses the encountered labels. No interval edits.
fn case(
    v: &mut [u32],
    t: &mut FlatSlice<'_>,
    perm: &[usize],
    widths: &[usize],
    totals: &mut [u64; 7],
) {
    let n: usize = widths.iter().sum();
    let mut to = vec![usize::MAX; n];
    let mut label = vec![0; n];
    let mut start = vec![0; perm.len()];
    let mut last = 0;
    let mut top = vec![0; n + 1];
    let mut bottom = top.clone();
    for (i, &w) in widths.iter().enumerate() {
        start[i] = last;
        label[last..last + w].fill((i + 1) as u8);
        last += w;
        top[last] = 1;
    }
    last = 0;
    for &i in perm {
        let w = widths[i];
        for j in 0..w {
            to[start[i] + j] = last + j;
        }
        last += w;
        bottom[last] = 1;
    }
    totals[0] += 1;
    for m in 1..n {
        if top[m] * bottom[m] == 0 {
            continue;
        }
        t.stop = 256;
        t.failed = false;
        v[..4].fill(0);
        let mut prev = 0;
        for &i in perm {
            let a = i + 1;
            let off = a * 4;
            v[off..off + 4].copy_from_slice(&[
                a as u32,
                (a | (widths[i] << 16)) as u32,
                (i | (prev << 16)) as u32,
                flat_atom(a as u8),
            ]);
            prev = a;
        }
        v[2] = (perm.len() | (prev << 16)) as u32;
        let outcome = indexed::meet(v, t, (n - m) as u32, m as u32);
        if outcome.is_none() {
            println!(
                "declined {perm:?} {widths:?} m={m} n={n} stop={} failed={}",
                t.stop, t.failed
            );
            assert!(
                t.failed && n > 32768 && m == 1 && perm == [0, 2, 1] && widths == [1, 32768, 1]
            );
            // With the short side of width one, merge sizes are 2,3,... .
            // Allow the failed write only at the exact flat tape boundary.
            let mut used = 256;
            for j in 2..=32769 {
                let next = used + j + 4 * usize::from(j >= 8191);
                if next > FLAT_SPACE {
                    break;
                }
                used = next;
            }
            assert_eq!(used, t.stop);
            continue;
        }
        let steps = outcome.unwrap();
        totals[1] += 1;
        totals[2] += steps as u64;
        let mut seen = vec![false; n];
        let mut slot = (v[0] >> 16) as usize;
        let mut at = 0;
        while slot != 0 {
            let [link, dest, w, z]: [u32; 4] = v[4 * slot..4 * slot + 4].try_into().unwrap();
            assert!(w > 0);
            let (p, l) = t.get(z);
            let word = &t.v[p..p + l];
            for j in 0..w as usize {
                let mut here = at;
                let mut length = 0;
                assert!(at < m);
                loop {
                    assert!(!std::mem::replace(&mut seen[here], true));
                    length += 1;
                    assert!(length <= word.len());
                    assert_eq!(word[l - length], label[here]);
                    here = to[here];
                    if here < m {
                        break;
                    }
                }
                assert_eq!(length, l);
                assert_eq!(here, dest as usize + j);
                totals[3] += 1;
                totals[4] += length as u64;
                at += 1;
            }
            slot = (link >> 16) as usize;
        }
        assert_eq!(at, m);
        let missing = seen.iter().filter(|&&x| !x).count() as u64;
        totals[5] += missing;
        totals[6] += u64::from(missing != 0);
    }
}
fn recurse(v: &mut [u32], t: &mut FlatSlice<'_>, p: &mut [usize], a: usize, totals: &mut [u64; 7]) {
    if a == p.len() {
        for mask in 0..(1 << p.len()) {
            let widths: Vec<usize> = (0..p.len()).map(|i| 1 + ((mask >> i) & 1)).collect();
            case(v, t, p, &widths, totals);
        }
        return;
    }
    for i in a..p.len() {
        p.swap(a, i);
        recurse(v, t, p, a + 1, totals);
        p.swap(i, a);
    }
}
fn main() {
    let mut data = vec![0x7e; FLAT_SPACE + 32];
    let mut t = FlatSlice::create(&mut data).unwrap();
    let mut v = vec![0xfeedface; 4 * 16384];
    println!("slots arrangements checks steps retained covered unreachable disconnected");
    for n in 2..=7 {
        let mut total = [0u64; 7];
        recurse(
            &mut v,
            &mut t,
            &mut (0..n).collect::<Vec<_>>(),
            0,
            &mut total,
        );
        println!(
            "{n} {} {} {} {} {} {} {}",
            total[0], total[1], total[2], total[3], total[4], total[5], total[6]
        );
    }
    let mut total = [0u64; 7];
    for (p, w) in [
        (vec![1, 0], vec![32768, 32768]),
        (vec![0, 2, 1], vec![1, 32768, 1]),
        (vec![1, 2, 0], vec![32768, 32767, 1]),
        ((1..254).chain([0]).collect(), vec![1; 254]),
    ] {
        case(&mut v, &mut t, &p, &w, &mut total);
    }
    println!("wide/cold {total:?}");
}
