fn main() {
    let data = std::fs::read("corpora/wikidata.bz2").unwrap();
    let costs = std::fs::read_to_string("research/cost-map/results/block-costs.tsv").unwrap();
    mibz2::rank_test::run(&data, &costs);
}
