#![forbid(unsafe_code)]
#![allow(dead_code, unused_imports)]
mod affine;
include!("input.rs");
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let expected = fs::read_to_string(format!("G3a/counts-{}.csv", args[2])).unwrap();
    let mut rows = expected.lines().skip(1);
    let mut kernel = affine::Product::default();
    println!("id,n,m,sources,records,literal,one,pages,occupied,interior,used,visits,hits1,const,linear,two,many,vconst,vlinear,vtwo,vmany");
    for b in blocks {
        let a: Vec<_> = rows
            .next()
            .unwrap()
            .split(',')
            .map(|v| v.parse::<usize>().unwrap())
            .collect();
        assert_eq!(b.id, a[0]);
        assert!(kernel.build(b.r.records(), b.n as u32, b.p));
        kernel.masks(b.id, a[10])
    }
}
