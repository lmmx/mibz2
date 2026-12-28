"""Run in a disposable copy of the repaired tree. For one test, single harness thread."""
from pathlib import Path
root = Path("src/placed/contiguous")
def change(p, old, new):
    s = p.read_text()
    assert s.count(old) == 1, old
    p.write_text(s.replace(old, new))
change(root/"frames.rs", "if let Some(slab) = self.owner.take() {", """if let Some(slab) = self.owner.take() {
            super::STARTS.fetch_add(1, super::Relaxed);""")
p = root.with_suffix(".rs")
change(p, "        let (was, filled) = lent.last;", """        REQUESTS.fetch_add(1, Relaxed);
        let (was, filled) = lent.last;""")
change(p, "        lent.spare.extend(tape.drain", """        if n > 0 { TAPES.fetch_add(1, Relaxed); }
        lent.spare.extend(tape.drain""")
change(p, "        let run = |decoder: &mut Decoder<'f>| {", """        let run = |decoder: &mut Decoder<'f>| {
            ACTIVE.fetch_add(1, Relaxed);""")
change(p, "        std::thread::scope(|scope| {", """        std::thread::scope(|scope| {""")
change(p, "        };\n        std::thread::scope", """            ACTIVE.fetch_sub(1, Relaxed);
        };
        std::thread::scope""")
change(p, "        let st = pool.state.into_inner().ok()?;", """        assert_eq!(ACTIVE.load(Relaxed), 0);
        EPOCH_COUNT.fetch_add(1, Relaxed);
        let st = pool.state.into_inner().ok()?;
        if st.need != 0 && st.pending.iter().flatten().any(|b| !b.tape.is_empty()) {
            HELD.fetch_add(1, Relaxed);
        }""")
change(root/"budget.rs","    let mut dst = first(shape.capacity.min(limit))?;", """    eprintln!("shape {} {} {}", bits.len(), shape.workers, shape.capacity);
    let mut dst = first(shape.capacity.min(limit))?;""")
with p.open("a") as f:
    for name in "STARTS REQUESTS TAPES ACTIVE EPOCH_COUNT HELD".split():
        print(f"static {name}: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);",file=f)
    print("""
#[test]
fn demand_census() {
    for spec in std::env::var("CASES").unwrap().split(';') {
        let (name,path) = spec.split_once('=').unwrap();
        let z = std::fs::read(path).unwrap();
        for mode in if name=="h06" {0..5} else {0..1} {
            for c in [&STARTS,&REQUESTS,&TAPES,&EPOCH_COUNT,&HELD] { c.store(0,Relaxed); }
            FRAMES.with(|c| c.set((mode==2).then_some(usize::MAX)));
            UNTAPED.with(|c| c.set(mode==3));
            let mut data=z.clone();
            if mode==4 { data[10]^=1; }
            let result=decode_direct_within(&data,10,if mode==1 {1} else {usize::MAX},usize::MAX);
            assert_eq!(ACTIVE.load(Relaxed),0);
            let [starts,req,tapes,epochs,held]=[&STARTS,&REQUESTS,&TAPES,&EPOCH_COUNT,&HELD].map(|x|x.load(Relaxed));
            eprintln!("census {name} {mode} starts={starts} requests={req} tapes={tapes} epochs={epochs} pending_tape_epochs={held}");
            assert_eq!(starts,usize::from(req!=0));
            if mode==1 { assert!(held>0 && tapes>0); }
            if mode==2 || mode==3 {assert!(req>0 && tapes==0);}
            if mode==4 {assert!(result.is_err() && starts==1);}
            else { assert!(!result.as_ref().unwrap().1); }
            assert!(result.map(|x|x.0)==crate::decode_parallel(&data,10));
        }
    }
}
""",file=f)
