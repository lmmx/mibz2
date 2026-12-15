"""Separate instrumented diagnostic. Times cannot be mixed with the main screen."""
def detail(code,once):
    for label,begin,join,release,end in [
        ("stock","fn induced_out_scratch_flat_with<L: Links>", "let (mut remaining, mut steps) = (n, 0);", "e.assign_bottom(stats.retained as u32);", "let live_nodes_words = L::STRIDE"),
        ("pop","fn induced_pop(", "let x=reduce_pop(", next(x for x in ("assert_eq!(x,0); let head=","a[x][0]&=MASK; let head=","let head=release_pop(a,x);") if x in code), "let live_nodes_words=4*most;"),
        ("gap","fn induced_hole(", "let (x, y, h) = hole_reduce(", "let head = hole_release(", "let live_nodes_words = 4 *")
    ]:
        i=code.index(begin)
        k=code.index("        Some(cursors)",i)
        m=code[i:k]
        for var,key in [("t0","let tape = FlatSlice::create(scratch_out)?;"),("t1",join),("t2",release),("t3",end)]:
            m=once(m,key,f"let {var}=std::time::Instant::now();\n        "+key)
        m+="""
        let t4=std::time::Instant::now();
        let ts=[t0,t1,t2,t3,t4];
        let v:[u64;4]=std::array::from_fn(|i|(ts[i+1]-ts[i]).as_nanos() as u64);
        PARTS.with(|s|s.set(v));
"""
        code=code[:i]+m+code[k:]
    code=once(code,'let elapsed = now.elapsed().as_nanos();','''let elapsed = now.elapsed().as_nanos();
                if pass>0{
                    let [f,r,q,s]=PARTS.with(|v|v.get());
                    eprintln!("{block} {pass} {arm} {f} {r} {q} {s}");
                }''')
    return code+"\nthread_local!{static PARTS: std::cell::Cell<[u64;4]>=const{std::cell::Cell::new([0;4])};}\n"
