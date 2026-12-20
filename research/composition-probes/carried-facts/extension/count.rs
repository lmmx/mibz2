//! Extra census only. No change to any decision of the pinned worker.
pub const SCHEMA: [&str; 6] = [
    "snap_capture snap_usable outer slow hint_outer hint_slow jumps",
    "tested second both cold",
    "queues queued ramps ramp_rows ramp_records",
    "singletons claimed remaining",
    "crc_tail_bytes",
    "pairs pending combined promoted old1 old2 old3 old4 old5 old6 old7 old8 old9 old10 old11 old12 old13 old14 old15 old16 old17 old18 old19 old20 old21 old22 old23 old24 old25 old26 old27 old28 old29 old30 old31 old32 old33 old34 old35 old36 old37 old38 old39 old40 old41 old42 old43 old44 old45 old46 old47 old48 old49 old50 old51 old52 old53 old54 old55 old56 old57 old58 old59 old60 old61 old62 old63 old64 fresh1 fresh2 fresh3 fresh4 fresh5 fresh6 fresh7 fresh8 fresh9 fresh10 fresh11 fresh12 fresh13 fresh14 fresh15 fresh16 fresh17 fresh18 fresh19 fresh20 fresh21 fresh22 fresh23 fresh24 fresh25 fresh26 fresh27 fresh28 fresh29 fresh30 fresh31 fresh32 fresh33 fresh34 fresh35 fresh36 fresh37 fresh38 fresh39 fresh40 fresh41 fresh42 fresh43 fresh44 fresh45 fresh46 fresh47 fresh48 fresh49 fresh50 fresh51 fresh52 fresh53 fresh54 fresh55 fresh56 fresh57 fresh58 fresh59 fresh60 fresh61 fresh62 fresh63 fresh64",
];

fn dispatch(ws: &[usize], ends: &[usize; 16]) -> [usize; 3] {
    let (mut i, mut m, mut epoch) = (0, 0, 0);
    let (mut outer, mut slow, mut used) = (0, 0, 0);
    while i < ws.len() {
        outer += 1;
        let next = (epoch + 1) * 65536;
        let safe = (next - m) / 16;
        let stop = if ends[epoch] > i {
            used += 1;
            ends[epoch]
        } else if safe >= 16 {
            (i + safe).min(ws.len())
        } else {
            m += ws[i] & 31;
            i += 1;
            slow += 1;
            epoch += usize::from(m >= next);
            continue;
        };
        m += ws[i..stop].iter().map(|w| w & 31).sum::<usize>();
        assert!(m <= next);
        i = stop;
    }
    [outer, slow, used]
}

fn sparse(v: &[usize]) -> Vec<usize> {
    let ws = &v[2..];
    let mut ends = [0usize; 16];
    let [a, b, _] = dispatch(ws, &ends);
    if v[0] == 0 {
        let mut m = 0;
        for (i, &w) in ws.iter().enumerate() {
            let n = w & 31;
            assert!((1..=16).contains(&n));
            m += n;
            if w & 32 != 0 || i + 1 == ws.len() {
                ends[(m - 1) >> 16] = i + 1;
            }
        }
    }
    let [x, y, z] = dispatch(ws, &ends);
    vec![v[1], if v[0] == 0 { v[1] } else { 0 }, a, b, x, y, z]
}

fn bias(p: usize) -> usize {
    assert!(p >= 1 << 19);
    if p >> 19 == 8191 {
        p
    } else {
        p - (1 << 19)
    }
}

pub fn counts(tag: usize, v: &[usize]) -> Vec<usize> {
    let result = match tag {
        14 => sparse(v),
        15 => {
            let mut c = vec![0; 4];
            for t in v[v[0] + 1..].chunks_exact(7) {
                let (l, r) = (t[4], t[5]);
                if t[0] == t[1] || l == 0 || r == 0 {
                    continue;
                }
                c[0] += 1;
                c[1] += usize::from((l >> 19) <= 16);
                c[if bias(l) | bias(r) < 1 << 23 { 2 } else { 3 }] += 1;
            }
            c
        }
        16 => {
            let q = &v[2..];
            assert!(q.windows(2).all(|p| p[0] < p[1]));
            let ramp = usize::from(v[0] == 0 && q.last().unwrap() + 1 - q[0] == q.len());
            vec![1, v[1], ramp, ramp * q.len(), ramp * v[1]]
        }
        17 => {
            let m = v[0];
            assert!((96..=900000).contains(&m));
            let scale = (96usize << 40).div_ceil(m);
            let mut mask = 0u128;
            for &d in &v[1..] {
                assert!(d < m);
                mask |= 1u128 << ((scale * d) >> 40);
            }
            let old = mask.count_ones() as usize;
            vec![v.len() - 2, old - 1, 96 - old]
        }
        18 => {
            let n = v.len() - 2 - v[0];
            let clean = n >= 129 && !v[2..].windows(4).any(|w| w[1..] == w[..3]);
            vec![if clean { n - 64 * ((n - 1) >> 6) } else { 0 }]
        }
        19 => {
            let mut c = vec![0; 132];
            c[0] = 1;
            c[1] = usize::from(v[0] > 0);
            if v[0].min(v[1]) != 0 {
                c[2] = 1;
                let sum = v[0] + v[1];
                c[3] = usize::from(sum > 64);
                c[3 + v[0]] += 1;
                c[3 + v[1]] += 1;
                let length = sum - 64 * c[3];
                c[67 + length] = 1;
            }
            c
        }
        _ => unreachable!(),
    };
    assert_eq!(result.len(), SCHEMA[tag - 14].split_whitespace().count());
    result
}
