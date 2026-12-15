use std::io::{BufRead,Write};
static TRACE_COL:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
fn tap(s:&block::SymBuf, at:u64){
    std::hint::black_box(&s.bytes);
    std::hint::black_box(&s.pos256);
    if TRACE_COL.load(std::sync::atomic::Ordering::Relaxed) {
        let mut out=std::io::stdout().lock();
        out.write_all(&at.to_le_bytes()).unwrap();
        out.write_all(&(s.bytes.len() as u64).to_le_bytes()).unwrap();
        out.write_all(&s.bytes).unwrap();
        out.write_all(&(s.pos256.len() as u64).to_le_bytes()).unwrap();
        for x in &s.pos256{out.write_all(&x.to_le_bytes()).unwrap();}
    }
}
#[inline(never)]
fn bill(data:&[u8])->(usize,u64){
    let mut count=0;
    let mut total=0;
    for line in scan(std::hint::black_box(data)){
        let line=line.unwrap();
        count+=1;
        total+=line.end_bit;
    }
    (count,total)
}
fn main(){
    let v=std::env::args().collect::<Vec<_>>();
    let data=std::fs::read(&v[1]).unwrap();
    match v[2].as_str(){
        "dump"=>{
            TRACE_COL.store(true,std::sync::atomic::Ordering::Relaxed);
            eprintln!("{:?}",bill(&data));
        }
        "decode"=> {
            let result=decode(&data).unwrap();
            std::io::stdout().lock().write_all(&result).unwrap();
        }
        "time"=>{
            let expected=bill(&data);
            println!("ready {expected:?}");
            for line in std::io::stdin().lock().lines(){
                let n=line.unwrap().parse::<usize>().unwrap();
                let start=std::time::Instant::now();
                for _ in 0..n {assert_eq!(bill(&data),expected);}
                let elapsed=start.elapsed().as_nanos();
                println!("{elapsed}");
            }
        }
        _=>panic!()
    }
}
