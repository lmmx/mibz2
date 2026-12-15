use bwt::pages::{paged_walk, Pages};
struct Case {
    rows: Vec<u32>,
    pages: Pages,
    p: u32,
}
fn check(t: &mut bwt::TVector, p: u32) -> Case {
    let rows = t.0.clone();
    let mut pages = Pages::from_lf(&rows);
    let original = pages.clone();
    let k = Kernels::detect();
    let mut s = bwt::SegScratch::default();
    let (mut a, mut b) = (Vec::new(), Vec::new());
    bwt::walk_back(t, p, &mut a);
    bwt::walk_back_room_with_kernels(t, p, &mut b, &mut s, k);
    assert_eq!(t.0, rows);
    assert!(a == b, "stock output");
    bwt::ramp_walk(t, p, &mut b, &mut s, k);
    assert_eq!(t.0, rows);
    assert!(a == b, "ramp output");
    paged_walk(&mut pages, p, &mut b, &mut s);
    assert!(pages == original, "pages restoration");
    assert!(a == b, "pages output");
    Case { rows, pages, p }
}
fn edges() {
    let mut ncases = 0;
    for n in [131072usize, 131073, 163839, 163840, 600001, 900000] {
        for c in [0u8, 255] {
            // One letter gives a fixed point at every row.
            let mut t = bwt::TVector::new();
            t.0 = (0..n as u32).map(|r| (r << 8) | u32::from(c)).collect();
            for p in [0, 1, 32767, 32768, n / 2, n - 1] {
                check(&mut t, p as u32);
                ncases += 1;
            }
        }
        let mut t = bwt::TVector::new();
        let mut cnt = [0; 256];
        let ll: Vec<_> = (0..n)
            .map(|r| {
                let c = if r % 32768 < 255 {
                    (r % 32768) as u8
                } else {
                    255
                };
                cnt[c as usize] += 1;
                c
            })
            .collect();
        assert!(bwt::build_lf(&ll, &cnt, &mut t));
        for p in [0, 255, n / 2, n - 1] {
            check(&mut t, p as u32);
            ncases += 1;
        }
    }
    eprintln!("{ncases} edge tables verified");
}

#[inline(never)]
fn trial(cases: &[Case], arm: usize) -> (u64, u64) {
    let k = Kernels::detect();
    let mut t = bwt::TVector::new();
    let mut pages = Pages::default();
    let mut s = bwt::SegScratch::default();
    let mut out = Vec::new();
    let (mut cpu, mut wall) = (0, 0);
    for _ in 0..3 {
        for q in opaque(cases) {
            if arm == 2 {
                pages.clone_from(&q.pages);
            } else {
                t.0.clone_from(&q.rows);
            }
            let start = std::time::Instant::now();
            let stamp = thread_cpu_ns();
            match arm {
                0 => bwt::walk_back_room_with_kernels(&mut t, q.p, &mut out, &mut s, k),
                1 => bwt::ramp_walk(&mut t, q.p, &mut out, &mut s, k),
                2 => paged_walk(&mut pages, q.p, &mut out, &mut s),
                _ => unreachable!(),
            }
            opaque((&out, &t, &s, &pages));
            cpu += thread_cpu_ns().checked_sub(stamp).unwrap();
            wall += start.elapsed().as_nanos() as u64;
        }
    }
    (cpu, wall)
}

fn main() {
    let path = std::env::args().nth(1).unwrap();
    if path == "edges" {
        return edges();
    }
    let data = std::fs::read(path).unwrap();
    let k = Kernels::detect();
    let mut cases = Vec::new();
    for q in load_dense(&data, 5) {
        let (mut ll, mut cnt) = (Vec::new(), [0; 256]);
        mtf::mtf_compact(&q, &mut ll, &mut cnt, k).unwrap();
        if ll.len() < 131072 {
            continue;
        }
        let mut t = bwt::TVector::new();
        assert!(bwt::build_lf(&ll, &cnt, &mut t));
        cases.push(check(&mut t, q.orig_ptr));
        if cases.len() == 4 {
            break;
        }
    }
    assert_eq!(cases.len(), 4);
    let rows: usize = cases.iter().map(|q| q.rows.len()).sum();
    let space: usize = cases
        .iter()
        .map(|q| q.pages.words.len() * 2 + q.pages.base.len() * 4)
        .sum();
    eprintln!(
        "{} blocks, {rows} entries, {space} table bytes, all verified",
        cases.len()
    );
    for r in 0..=9 {
        for j in 0..3 {
            let arm = if r == 0 {
                j
            } else {
                (r - 1 + if (r - 1) / 3 == 1 { 2 - j } else { j }) % 3
            };
            let (cpu, wall) = trial(&cases, arm);
            println!("{r} {arm} {cpu} {wall}");
        }
    }
}
