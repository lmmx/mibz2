fn main(){
    let data=std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let blocks=scan(&data).map(Result::unwrap).count();
    eprintln!("blocks {blocks}");
    block::report();
}
