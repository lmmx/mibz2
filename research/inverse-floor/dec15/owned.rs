#![forbid(unsafe_code)]
use std::io::Write;
use std::time::Instant;
fn stats()->[u64;4]{
    let raw=std::fs::read_to_string("/proc/self/stat").unwrap();
    let v=raw.split_ascii_whitespace().collect::<Vec<_>>();
    [9,11,13,14].map(|i|v[i].parse().unwrap())
}
fn huge()->u64{
    std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default().lines().find(|l|l.starts_with("AnonHugePages")).and_then(|l|l.split_ascii_whitespace().nth(1)?.parse().ok()).unwrap_or(0)
}
fn run(data:&[u8],reference:Option<&[u8]>,mode:usize,threads:usize)->(usize,u64){
    let p=stats();
    let t=Instant::now();
    let out=match mode{
        0=>mibz2::decode_parallel(data,threads).unwrap(),
        #[cfg(not(stock))]
        1..=5=>mibz2::shaped(data,threads,mode-1),
        #[cfg(not(stock))]
        _=>mibz2::pooled::parallel_copy::force(data,mode/10,mode%10),
        #[cfg(stock)]
        _=>unreachable!(),
    };
    let api=t.elapsed().as_nanos();
    let n=out.len();
    let mut words=std::hint::black_box(&out).chunks_exact(8);
    let mut sum=0u64;
    for c in &mut words{sum=sum.wrapping_add(u64::from_le_bytes(c.try_into().unwrap()));}
    for &c in words.remainder(){sum=sum.wrapping_add(c as u64);}
    let wall=t.elapsed().as_nanos();
    let q=stats();
    #[cfg(meter)] let times=mibz2::totals();
    if let Some(w)=reference{
        assert!(n>0 && n%w.len()==0 && out.chunks(w.len()).all(|x|x==w));
    } else {
        #[cfg(meter)] eprintln!("phase {} {} {} {:?}",std::env::var("GLIBC_TUNABLES").unwrap_or_else(|_|"default".to_string()),mode,api,times);
        println!("{mode} {api} {wall} {n} {sum} {} {} {} {} {}",q[0]-p[0],q[1]-p[1],q[2]-p[2],q[3]-p[3],huge());
        std::io::stdout().flush().unwrap();
    }
    (n,sum)
}
fn main(){
    let a=std::env::args().collect::<Vec<_>>();
    let input=std::fs::read(&a[1]).unwrap();
    let raw=std::fs::read(&a[2]).unwrap();
    let threads=a[3].parse().unwrap();
    let mut want=None;
    for m in a[4..].iter(){
        let res=run(&input,Some(&raw),m.parse().unwrap(),threads);
        assert_eq!(res.0,raw.len()*4);
        assert_eq!(*want.get_or_insert(res),res);
    }
    drop(raw);
    println!("ok");
    std::io::stdout().flush().unwrap();
    for line in std::io::stdin().lines(){
        assert_eq!(run(&input,None,line.unwrap().parse().unwrap(),threads),want.unwrap());
    }
}
