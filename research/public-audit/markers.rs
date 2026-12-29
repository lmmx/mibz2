use mibz2::{bwt::Plain, parallel::*, *};
use std::io::Read;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let z = std::fs::read("two.bz2")?;
    let raw = std::fs::read("expected")?;
    let starts = [32, 1181];
    let hits = [32, 461, 1181];
    assert_eq!(decode(&z)?, raw);
    assert_eq!(decode_with::<Plain>(&z, Kernels::scalar())?, raw);
    let spans = scan(&z).collect::<Result<Vec<_>, _>>()?;
    println!("scan {:?}", spans.iter().map(|s| (s.start_bit,s.end_bit,s.crc)).collect::<Vec<_>>());
    assert_eq!(spans.iter().map(|s|s.start_bit).collect::<Vec<_>>(),starts);
    assert_eq!(spans[1].end_bit,1471);
    let mut out=vec![];
    for s in spans {
        decode_blocks(&z,s.start_bit,s.end_bit,s.level,Kernels::detect(),&mut out)?;
    }
    assert_eq!(out,raw);
    for t in [1,2,4,10] {
        let markers=pooled::block_magics(&z,t);
        println!("marker search at {t}: {markers:?}");
        assert_eq!(markers,hits);
        assert_eq!(decode_parallel(&z,t)?,raw);
        let mut v=vec![];
        BzReader::parallel_in_memory_as(z.clone(),t,Some(t-1)).read_to_end(&mut v)?;
        assert_eq!(v,raw);
    }
    with_machine(Machine::of(10,2,20<<20), || {
        assert_eq!(decode_parallel(&z,10).unwrap(),raw);
        let mut v=vec![];
        BzReader::parallel_in_memory(z.clone(),10).read_to_end(&mut v).unwrap();
        assert_eq!(v,raw);
    });
    println!("348 expected bytes. Scalar Plain, default, scan and ranges, whole and reader agree.");
    Ok(())
}
