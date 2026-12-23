#![forbid(unsafe_code)]
use std::io::{Read, Write};

fn main() {
    let mut input=std::io::stdin().lock();
    let mut out=std::io::stdout().lock();
    let mut h=[0;4];
    let mode=std::env::args().nth(1).unwrap();
    while input.read_exact(&mut h).is_ok() {
        let mut data=vec![0;u32::from_le_bytes(h) as usize];
        input.read_exact(&mut data).unwrap();
        let result=match mode.as_str() {
            "stream" => mibz2::decode_parallel(&data,3).map(|v|(v,false)),
            #[cfg(dispatch)]
            "prefix" | "rescan" => mibz2::pooled::parallel_copy::prefix(&data,3,mode=="prefix"),
            #[cfg(dispatch)]
            "open" => mibz2::open_control(&data,3).map(|v|(v,false)),
            #[cfg(packet)]
            "pair" | "base" => {
                mibz2::pooled::set_packets(mode=="pair");
                mibz2::pooled::parallel_copy::decode(&data,3)
            }
            #[cfg(packetgrid)]
            "base0" => mibz2::pooled::parallel_copy::inline(&data,3),
            #[cfg(packetgrid)]
            "open" | "open0" => mibz2::matched(&data,3,mode=="open0").map(|v|(v,false)),
            _ => panic!("unknown guard mode"),
        };
        let (tag,pool,bytes)=match result {
            Ok((v,pool)) => (b'O',pool,v),
            Err(e) => (b'E',false,format!("{e:?}").into_bytes()),
        };
        out.write_all(&[tag,u8::from(pool)]).unwrap();
        out.write_all(&(bytes.len() as u32).to_le_bytes()).unwrap();
        out.write_all(&bytes).unwrap();
    }
}
