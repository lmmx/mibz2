#![forbid(unsafe_code)]
#[path = "../island-loans-i9/cursor.rs"]
mod cursor;
#[path = "../island-loans-i9/lap.rs"]
mod lap;
mod layout;
mod price;
mod priority;
#[path = "../island-loans-i9/tape.rs"]
mod tape;

fn main() {
    let data = std::fs::read("corpora/wikidata.bz2").unwrap();
    let mut sums = priority::Totals::default();
    let mut blocks = 0;
    let prices = [
        (1, 0),
        (4, 1),
        (2, 1),
        (1, 1),
        (3, 4),
        (1, 2),
        (2, 5),
        (1, 3),
        (1, 4),
        (1, 8),
        (0, 1),
    ];
    let mut score = [0i64; 11];
    let (mut early, mut total, mut table, mut whole, mut tails, mut cross) = (0, 0, 0, 0, 0, 0);
    let mut max = 0;
    priority::scan(
        &data,
        |b, active| {
            let l = lap::Lap::new(b);
            let d = priority::Partition::select(b, active, &l.bytes, &mut sums);
            let mut pos = 0;
            for &(n, yes) in &d.expanded {
                if yes {
                    early += n;
                }
                if pos % 8 != 0 {
                    cross += 1;
                }
                table += price::table(n);
                pos += n;
            }
            total += pos;
            whole += price::table(pos);
            tails += pos % 8;
            for (&(p, q), v) in prices.iter().zip(&mut score) {
                *v += price::best(&d.expanded, p, q);
            }
            let layout = d.layout(priority::Storage::Row);
            max = max.max(layout.spans.len());
            blocks += 1;
        },
        |_| {},
    );
    println!("blocks={blocks} max_pieces={max} {sums:?}");
    println!("expanded={total} early={early} table={table} whole={whole} tails_whole={tails} unaligned={cross}");
    for ((p, q), v) in prices.into_iter().zip(score) {
        println!("p={p} q={q} best={v}");
    }
    assert_eq!(total, 209700196);
    assert_eq!(score[0], -(whole as i64));
    assert_eq!(score[10], early as i64);
    assert_eq!(
        (
            blocks,
            sums.selectors,
            sums.picked,
            sums.links,
            sums.mass,
            sums.spans
        ),
        (431, 501448, 250613, 185062748, 125153425, 2162434)
    );
}
