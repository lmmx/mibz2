// Common, untimed column extraction. Identify Open blocks by the published cost
// table, then check admission independently in the combined decoder.
use mibz2::stream::{Event, Scanner, SliceSource};
use std::fs;

pub fn visit(mut f: impl FnMut(usize, &[u8], usize, &[usize])) {
    let compressed = fs::read("corpora/wikidata.bz2").unwrap();
    let table = fs::read_to_string("research/cost-map/results/block-costs.tsv").unwrap();
    let mut rows = table.lines().skip(1);
    let mut input = Scanner::new(SliceSource(&compressed));
    let mut column = Vec::new();
    let (mut total, mut admitted) = (0, 0);
    while let Event::Block { index, symbols, .. } = input.next(Vec::new()).unwrap() {
        let cost: Vec<usize> = rows
            .next()
            .unwrap()
            .split('\t')
            .take(10)
            .map(|field| field.parse().unwrap())
            .collect();
        assert_eq!(cost[0], index as usize);
        total += 1;
        if cost[1] == 0 {
            continue;
        }
        let n = mibz2::mtf::mtf_scalar(&symbols, &mut column, &mut [0; 256]).unwrap();
        assert_eq!(n, cost[2]);
        assert_eq!(column.len(), n);
        f(cost[0], &column, symbols.orig_ptr as usize, &cost);
        admitted += 1;
    }
    assert_eq!((total, admitted), (431, 233));
    assert!(rows.next().is_none());
}
