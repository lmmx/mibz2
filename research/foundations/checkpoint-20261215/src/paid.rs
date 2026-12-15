//! No instrumentation or scratch grants. Link the two clean rlibs into
//! one consumer. Each trial constructs a fresh reader and pool.
use std::{io::BufRead,hint::black_box,time::Instant};
fn main(){
    let args:Vec<String>=std::env::args().collect();
    let copies:usize=args[3].parse().unwrap();
    let workers:usize=args[4].parse().unwrap();
    let input: &'static [u8]=std::fs::read(&args[1]).unwrap().repeat(copies).leak();
    let expected=std::fs::read(&args[2]).unwrap();
    let hook=std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info|{hook(info);std::process::exit(103)}));
    for(i,m) in args[5..].iter().enumerate(){
        let checked=m.starts_with('c');
        let mode=m.trim_start_matches('c').parse::<u64>().unwrap();
        macro_rules! drain {
            ($lib:ident)=>{{
                let start=Instant::now();
                let mut a=$lib::BzReader::parallel_in_memory_as(input,workers+1,Some(workers));
                let(mut at,mut loans)=(0,0);
                loop {
                    let b=a.fill_buf().unwrap();
                    if b.is_empty(){break}
                    if checked{
                        let k=at%expected.len();
                        assert!(b==&expected[k..k+b.len()]);
                    }
                    black_box(b);
                    loans+=1;
                    let count=b.len();
                    at+=count;
                    a.consume(count);
                }
                drop(a);
                let ns=start.elapsed().as_nanos();
                assert_eq!(at,copies*expected.len());
                assert_eq!(loans,copies*431);
                println!("{copies} {workers} {i} {m} {ns} {at} {loans}");
            }};
        }
        match mode{0=>drain!(stock),1=>drain!(eager),_=>unreachable!()}
    }
}

