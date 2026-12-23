mod columns;

fn main() {
    let check = std::env::args().nth(1).as_deref() == Some("check");
    let mut b = mibz2::RankBench::default();
    let mut n = 0;
    columns::visit(|_, l, p, _| {
        if check || n < 117 {
            b.add(l, p);
            n += 1;
        }
    });
    b.check();
    if check {
        println!("{n} canonical arena pairs identical");
        return;
    }
    assert_eq!(n, 117);
    b.measure::<false>();
    b.measure::<true>();
    println!("round\tarm\tfinish_ns\tindex_ns\tbuild_ns");
    for i in 0..11 {
        for rank in [i % 2 == 1, i % 2 == 0] {
            let [f, s, a] = if rank {
                b.measure::<true>()
            } else {
                b.measure::<false>()
            };
            println!(
                "{i}\t{}\t{f}\t{s}\t{a}",
                if rank { "rank" } else { "control" }
            );
        }
    }
}
