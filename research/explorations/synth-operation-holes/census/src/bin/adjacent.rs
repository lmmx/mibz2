#![forbid(unsafe_code)]
//! Copies Open's tour could make without LCPs: how many visits a copy from an adjacent row absorbs.
//!
//! Open visits the retained rows (rows outside strips) in text order; a visit's word runs to the next
//! visit. At visit j (row x), a strand on row x - 1 or x + 1 whose text is already written agrees
//! with this one for as long as the two stay adjacent rows, and the decoder can tell how long that is
//! from the rows alone. Adjacent rows with one last byte lie in one run, so the two strands are retained
//! at the same steps: visits that end inside the copy need no spelling, and the decoder resumes, from a
//! known row, at the visit the copy breaks in. Lanes are ignored.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use synth_holes_census::strips;

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".into());
    let tsv = std::fs::read_to_string("research/cost-map/results/block-costs.tsv").unwrap();
    let open: Vec<bool> = tsv
        .lines()
        .skip(1)
        .map(|r| r.split('\t').nth(1) == Some("1"))
        .collect();
    let data = std::fs::read(path).unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut l, mut counts, mut idx) = (Vec::new(), Vec::new(), [0u32; 256], 0usize);
    // per mode (0: source already written, 1: either side, a ceiling, 2: source processed earlier by the
    // shipped twelve lanes, stepping round robin from anchors m/12 apart): chased visits, spelled visits,
    // copies, bytes copied, copies whose source is within 64 KiB
    let mut r = [[0u64; 5]; 3];
    let (mut blocks, mut n_all, mut visits) = (0u64, 0u64, 0u64);
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut l, &mut counts, k).unwrap();
        if open.get(idx) == Some(&true) {
            blocks += 1;
            let n = l.len();
            n_all += n as u64;
            let p = b.orig_ptr as usize;
            // LF, then row of each text position: T[n-1-s] = L[LF^s(p)]
            let mut c = [0usize; 257];
            for &x in &l {
                c[x as usize + 1] += 1;
            }
            for a in 0..256 {
                c[a + 1] += c[a];
            }
            let mut lf = vec![0u32; n];
            for (i, &x) in l.iter().enumerate() {
                lf[i] = c[x as usize] as u32;
                c[x as usize] += 1;
            }
            let (mut row_at, mut pos) = (vec![0u32; n], vec![0u32; n]);
            let mut i = p;
            for s in 0..n {
                let t = n - 1 - s;
                row_at[t] = i as u32;
                pos[i] = t as u32;
                i = lf[i] as usize;
            }
            assert_eq!(i, p, "one cycle");
            let mut kept = vec![true; n];
            for s in strips(&l, b.orig_ptr) {
                kept[s.from as usize..(s.from + s.w) as usize].fill(false);
            }
            let starts: Vec<u32> = (0..n as u32)
                .filter(|&t| kept[row_at[t as usize] as usize])
                .collect();
            visits += starts.len() as u64;
            // lanes: the visit at each anchor (retained rank root + i m/12) starts a segment; a visit's
            // time is its index in its segment times 12 plus its lane
            let mv = starts.len();
            let mut rank = vec![u32::MAX; n];
            let mut kk = 0u32;
            for x in 0..n {
                if kept[x] {
                    rank[x] = kk;
                    kk += 1;
                }
            }
            let root = rank[row_at[starts[0] as usize] as usize] as usize;
            let mut lane_of = vec![u8::MAX; mv];
            let vis_of_rank: Vec<u32> = {
                let mut v = vec![0u32; mv];
                for (j, &t) in starts.iter().enumerate() {
                    v[rank[row_at[t as usize] as usize] as usize] = j as u32;
                }
                v
            };
            for i in 0..12 {
                lane_of[vis_of_rank[(root + i * mv / 12) % mv] as usize] = i as u8;
            }
            let mut time = vec![0u64; mv];
            let (mut lane, mut local) = (0u8, 0u64);
            for j in 0..mv {
                if lane_of[j] != u8::MAX {
                    (lane, local) = (lane_of[j], 0);
                }
                time[j] = local * 12 + u64::from(lane);
                local += 1;
            }
            let mut vis_at = vec![u32::MAX; n];
            for (j, &t) in starts.iter().enumerate() {
                vis_at[t as usize] = j as u32;
            }
            for (mode, r) in r.iter_mut().enumerate() {
                let mut j = 0;
                while j < starts.len() {
                    let t0 = starts[j] as usize;
                    let x = row_at[t0] as usize;
                    r[0] += 1;
                    let (mut best, mut far) = (0usize, 0usize);
                    for y in [x.wrapping_sub(1), x + 1] {
                        if y >= n {
                            continue;
                        }
                        let q = pos[y] as usize;
                        if mode == 0 && q >= t0 {
                            continue;
                        }
                        // a lane copies only what has been processed before its own step
                        let now = time[j];
                        // adjacent rows with equal bytes, step by step; no overlap with the target
                        let mut len = 0;
                        while t0 + len < n && q + len < n && (q + len < t0 || q >= t0 + len + 1) {
                            let (a, b2) = (row_at[t0 + len] as usize, row_at[q + len] as usize);
                            if a.abs_diff(b2) != 1 || l[a] != l[b2] {
                                break;
                            }
                            if mode == 2
                                && vis_at[q + len] != u32::MAX
                                && time[vis_at[q + len] as usize] >= now
                            {
                                break;
                            }
                            len += 1;
                        }
                        if len > best {
                            (best, far) = (len, t0.abs_diff(q));
                        }
                    }
                    // visits whose words end inside the copy are not spelled; all but the first are not
                    // chased either, and the visit the copy breaks in is chased and spelled from its row
                    let end = t0 + best;
                    let mut k2 = j;
                    while k2 + 1 < starts.len() && (starts[k2 + 1] as usize) <= end {
                        k2 += 1;
                    }
                    if k2 > j {
                        r[2] += 1;
                        r[3] += (starts[k2] - starts[j]) as u64;
                        r[4] += u64::from(far <= 1 << 16);
                        j = k2;
                    } else {
                        r[1] += 1;
                        j += 1;
                    }
                }
            }
        }
        idx += 1;
        syms = b.syms;
    }
    println!(
        "blocks {blocks} bytes {n_all} visits {visits} ({:.2} bytes a visit)",
        n_all as f64 / visits as f64
    );
    for (mode, r) in [
        "source written",
        "either side (ceiling)",
        "twelve shipped lanes",
    ]
    .iter()
    .zip(r)
    {
        println!("{mode}: chased {} ({:.4}) spelled {} ({:.4}) copies {} bytes copied {} ({:.4}) copies within 64 KiB {:.4}",
                 r[0], r[0] as f64 / visits as f64, r[1], r[1] as f64 / visits as f64, r[2], r[3], r[3] as f64 / n_all as f64, r[4] as f64 / r[2].max(1) as f64);
    }
}
