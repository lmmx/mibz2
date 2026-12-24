#![forbid(unsafe_code)]
mod window;
include!("input.rs");
use window::{multioracle::Oracle, Product};
fn main() {
    let args: Vec<_> = env::args().collect();
    let k = Kernels::detect();
    let blocks = load("external", &args[1], &args[2], k);
    let mut oracle = Oracle::default();
    let (mut a, mut b, mut c, mut d) = (
        Product::<16>::default(),
        Product::<32>::default(),
        Product::<64>::default(),
        Product::<128>::default(),
    );
    Oracle::header();
    for x in blocks {
        let r = x.r.records();
        oracle.base(r, x.n as u32, x.p);
        macro_rules! run {
            ($v:ident) => {{
                assert!($v.build::<false>(r, x.n as u32, x.p));
                oracle.compare(&$v, x.id);
            }};
        }
        run!(a);
        run!(b);
        run!(c);
        run!(d);
    }
}
