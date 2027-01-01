// Appended only to the dense LF reader from geometry.rs by questions.sh.
// Export independently known questions for a lookup microbenchmark. Never timed.
fn emit(c: Column, trace: &[u8], name: &Path) {
    let n = c.l.len();
    let mut hist = [0; 256];
    for &x in &c.l {
        hist[x as usize] += 1;
    }
    assert_eq!(c.max_occ, *hist.iter().max().unwrap());
    let mut sum = 0;
    let mut bases: Vec<_> = hist
        .iter()
        .map(|&h| {
            let v = sum;
            sum += h;
            v
        })
        .collect();
    let mut names = HashMap::new();
    let mut entry: Vec<_> = (0..n).collect();
    let mut tag: Vec<_> = c.l.iter().map(|x| *x as usize).collect();
    let mut visits = 0;
    assert_eq!(trace.len() % 40, 0);
    for (j, rec) in trace.chunks_exact(40).enumerate() {
        let mut it = rec.chunks_exact(4);
        let [i, e, z, d, _, id, _, _, _, fresh]: [usize; 10] = std::array::from_fn(|_| {
            u32::from_le_bytes(it.next().unwrap().try_into().unwrap()) as usize
        });
        assert_eq!(j, i);
        let before = names.len();
        for k in 0..d {
            assert!(c.b[e + k] && !c.b[z + k] && c.thick[z + k] == 0 && c.thick[e + k] != 0);
            assert_eq!(entry[z + k], z + k);
            entry[z + k] = e + k;
            let a = tag[z + k];
            tag[z + k] = *names.entry((id, a)).or_insert_with(|| {
                bases.push(bases[a]);
                bases.len() - 1
            });
        }
        assert_eq!(names.len() - before, fresh);
        visits += d;
    }
    assert_eq!(visits, c.doors);
    assert_eq!(names.len() + 256, bases.len());
    let ok = c.max_occ <= 1 << 19 && bases.len() <= 8191;
    println!(
        "{}\t{}\t{}\t{}\t{}\t{}",
        c.id,
        c.m,
        c.doors,
        names.len(),
        c.max_occ,
        usize::from(ok)
    );
    if !ok {
        return;
    }
    let thin: Vec<_> = (0..n).filter(|&x| c.thick[x] == 0).collect();
    let mut rank = vec![usize::MAX; n];
    for (j, &z) in thin.iter().enumerate() {
        let a = entry[z];
        assert!(c.b[a] && rank[a] == usize::MAX);
        rank[a] = j;
    }
    let mut data = Vec::with_capacity(4 * (4 + bases.len() + c.m * 5));
    let mut push = |x| data.extend_from_slice(&u32::try_from(x).unwrap().to_le_bytes());
    for x in [c.id, c.m, rank[entry[c.p]], bases.len()] {
        push(x)
    }
    for &x in &bases {
        push(x)
    }
    let mut check = [0; 256];
    for x in 0..n {
        let ch = c.l[x] as usize;
        let dest = c.lf[x];
        assert_eq!(dest - bases[ch], check[ch]);
        if c.thick[x] == 0 {
            let j = rank[dest];
            assert!(j < c.m && entry[thin[j]] == dest && bases[tag[x]] == bases[ch]);
            for a in [entry[x], j, tag[x], dest, check[ch]] {
                push(a)
            }
        }
        check[ch] += 1;
    }
    assert_eq!(check, hist);
    fs::write(name, data).unwrap();
}

fn main() {
    let argv: Vec<_> = env::args_os().collect();
    assert_eq!(argv.len(), 4);
    let mut paths: Vec<_> = fs::read_dir(&argv[1])
        .unwrap()
        .map(|x| x.unwrap().path())
        .filter(|p| p.extension().unwrap() == "ranks")
        .collect();
    paths.sort();
    let root = Path::new(&argv[3]);
    fs::create_dir(root).unwrap();
    println!("place\tm\tK\tpairs\tmax_occ\teligible");
    for p in paths {
        let name = p.file_name().unwrap();
        let t = fs::read(Path::new(&argv[2]).join(name).with_extension("bin")).unwrap();
        emit(load(&p), &t, &root.join(name).with_extension("q"));
    }
    std::io::stdout().flush().unwrap();
}
