"""Count actual route hits and tape pressure in separate, untimed binaries."""
from pathlib import Path
import shutil
import subprocess as sp
import sys

d=Path(sys.argv[1]).resolve()
w,ref,t,tref=sys.argv[2:6]
for arm in sys.argv[6:]:
    out=d/"counter"/arm
    src=out/"src"
    shutil.copytree(d/"cross"/arm/"src",src,dirs_exist_ok=True)
    f=src/"open/endpoint/out_scratch_flat.rs"
    text=f.read_text()
    if arm in ("stock","fast"):
        call="self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)"
    else:
        call="self.induced_pop(ns, n, thin, stats, most, scratch_out)"
    assert text.count(call)==1
    text=text.replace(call,"""{
            let answer="""+call+""";
            crate::account(0,1);
            crate::account(1,answer.is_none() as usize);
            crate::account(2,n as usize);
            answer
        }""")
    if arm in ("stock","fast"):
        assert text.count("let tape = e.tape;")==1
        text=text.replace("let tape = e.tape;","let tape = e.tape; crate::account(3,tape.stop);")
    else:
        key="let live_nodes_words=4*most;"
        assert text.count(key)==1
        text=text.replace(key,key+"crate::account(3,tape.stop);")
    f.write_text(text)
    with (src/"lib.rs").open("a") as f:
        f.write("""
static COUNTER:[std::sync::atomic::AtomicUsize;4]=[const{std::sync::atomic::AtomicUsize::new(0)};4];
fn account(i:usize,v:usize){COUNTER[i].fetch_add(v,std::sync::atomic::Ordering::Relaxed);}
fn main(){
    use std::io::BufRead;
    let args=std::env::args().collect::<Vec<_>>();
    for i in [1,3]{
        let input:&'static [u8]=std::fs::read(&args[i]).unwrap().leak();
        let reference=std::fs::read(&args[i+1]).unwrap();
        let mut r=BzReader::parallel_in_memory_as(input,5,Some(4));
        let (mut at,mut loans)=(0,0);
        loop{
            let b=r.fill_buf().unwrap();
            if b.is_empty(){break}
            let lo=at%reference.len();
            assert!(b==&reference[lo..lo+b.len()]);
            at+=b.len();loans+=1;
            let len=b.len();
            r.consume(len);
        }
        drop(r);
        assert_eq!(at,if i==1{reference.len()}else{4*reference.len()});
        let counts=COUNTER.each_ref().map(|c|c.swap(0,std::sync::atomic::Ordering::Relaxed));
        println!("{} {at} {loans} {counts:?}", if i==1 {"wiki"}else{"text"});
    }
}
""")
    sp.run(["rustc","--edition","2021","-C","opt-level=2","-C","target-cpu=native",
            "--cfg",'feature="out-scratch-flat"',"--crate-name","mibz2","src/lib.rs","-o","census"],cwd=out,check=True)
    print(arm,flush=True)
    sp.run([out/"census",w,ref,t,tref],check=True)
