#!/bin/bash
# Run after owned.py in disposable dir. The measured working tree stays untouched.
set -euo pipefail
src=$1; dst=$2
mkdir -p "$dst"
cp -a "$src/src" "$dst/"
git -C "$(git rev-parse --show-toplevel)" archive 6fc36e598d4880237ea034b8c90ccd219718fa9b Cargo.toml Cargo.lock tests examples benches | tar -x -C "$dst"
cat >>"$dst/src/pooled/parallel_copy/tests.rs" <<'RS'

#[test]
fn inverse_fresh_assembly() {
    let a=random(339_765,255);
    let b=b"the same whole bytes across successive epochs".repeat(34_567);
    let z=vec![0u8;2_810_005];
    let input=[encode(&a,1),encode(&[],3),encode(&z,9),encode(&b,5)].concat();
    let want=[a,z,b].concat();
    for copy in [0,1,2,4]{
        assert_eq!(super::force(&input,4,copy),want);
        let mut shape=whole::Shape::for_input(input.len());
        shape.copiers=copy;
        for cut in [0,5,input.len()/2,input.len()-7]{
            let x=&input[..cut];
            let test=candidates(x,4).and_then(|v|assemble(x,4,v,shape));
            if let Some(out)=test { assert_eq!(Ok(out),decode_parallel(x,4)); }
        }
    }
}
RS
cd "$dst"
taskset -c 0-3 cargo test --release --offline --locked --lib pooled::parallel_copy::tests -- --test-threads=2
GLIBC_TUNABLES=glibc.malloc.hugetlb=1 taskset -c 0-3 cargo test --release --offline --locked --lib pooled::parallel_copy::tests -- --test-threads=2
