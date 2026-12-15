#![forbid(unsafe_code)]
use mibz2::block::{BLOCK_MAGIC,END_MAGIC};
use mibz2::pooled::parallel_copy::prefix;
use std::{fs, hint::black_box, path::PathBuf,time::Instant};

// INSERT FINDER
// INSERT PREFIX

fn compare(label: &str, data: &[u8], valid: bool, admitted: bool) {
    let want=mibz2::decode_parallel(data,3);
    assert_eq!(want.is_ok(),valid,"{label}");
    let trial=prefix(data,3,true);
    match (want,trial) {
        (Ok(w),Ok((v,used))) => {
            assert!(v==w,"{label} mismatched bytes");
            assert_eq!(used,admitted,"{label} route");
            println!("ok {label} {} {used}",v.len());
        }
        (Err(x),Err(y)) => {
            assert_eq!(format!("{x:?}"),format!("{y:?}"),"{label}");
            println!("error {label} {x:?}");
        }
        _ => panic!("unexpected outcome for {label}"),
    }
}

fn main() {
    let target=PathBuf::from(std::env::args().nth(1).unwrap());
    for name in ["train","guards/pattern","guards/runs","guards/onebyte","guards/random",
                 "guards/records","guards/text","guards/textx8"] {
        let data=fs::read(target.join(format!("{name}.bz2"))).unwrap();
        let mut t=Vec::new();
        let accepted=probe(&data,3).is_some();
        for _ in 0..100 {
            let start=Instant::now();
            let got=probe(black_box(&data),3);
            t.push(start.elapsed().as_nanos());
            assert_eq!(black_box(got).is_some(),accepted);
        }
        t.sort();
        println!("prefix {name} {accepted} median_ns {} p95_ns {}",(t[49]+t[50])/2,t[94]);
    }
    let train=fs::read(target.join("train.bz2")).unwrap();
    let all=mibz2::pooled::block_magics(&train,3);
    for delta in [-4,0,4] {
        let mut test=fs::read(target.join(format!("pad{delta}.bz2"))).unwrap();
        let q=4*((all[19]+test.len() as u64*8)/32+1);
        assert_eq!(q as i64,(512<<10)+delta);
        test.extend_from_slice(&train);
        compare(&format!("q{delta}"),&test,true,true);
    }
    let mut more=train.clone();
    more.extend(fs::read(target.join("guards/pattern.bz2")).unwrap());
    compare("mixed",&more,true,true);
    more.push(0xed);
    compare("trailing",&more,false,false);
    for (name,cut) in [("truncate-early",2<<20),("truncate-mid",train.len()/2),
                       ("truncate-final",train.len()-1)] {
        let data=&train[..cut];
        assert!(probe(data,3).is_some());
        compare(name,data,false,false);
    }
    for (name,bit) in [
        ("mid-block-crc",all[all.len()/2]+48),
        ("last-block-crc",all[all.len()-1]+48),
        ("late-table",all[all.len()-3]+116),
        ("last-magic",all[all.len()-1]+3),
        ("combined-crc",train.len() as u64*8-10),
    ] {
        let mut bad=train.clone();
        bad[bit as usize/8]^=1<<(7-bit%8);
        assert!(probe(&bad,3).is_some());
        compare(name,&bad,false,false);
    }
    // Ensure a region full of false candidates is declined with bounded
    // metadata, both when proposing the route and late in the suffix.
    let junk=BLOCK_MAGIC.to_be_bytes()[2..].repeat(64*1024);
    for (i,name) in [(512,"many-first"),(2<<20,"many-late")] {
        let mut bad=train.clone();
        bad[i..i+junk.len()].copy_from_slice(&junk);
        assert_eq!(probe(&bad,3).is_some(),i>512);
        compare(name,&bad,false,false);
    }
}
