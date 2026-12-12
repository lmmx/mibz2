mod cursor;
mod lap;
mod tape;
use cursor::Cursor;
use lap::Lap;
use std::io::{BufWriter,Write};
use tape::Tape;

fn build(input:&[u8], path:&str) {
    let mut out=BufWriter::new(std::fs::File::create(path).unwrap());
    let mut blocks=0;
    lap::scan(input, |b| {
        let l=Lap::new(b);
        let mut t=Tape::from(&l,2,0);
        let cuts=Cursor::classify(&l.bytes);
        let c=Cursor::attach(&mut t,&cuts);
        let mut stream=vec![];
        c.direct(&t,&mut stream);
        for v in [t.n, t.pool.len(), t.ops.len(), c.stops.len(), stream.len()]{
            out.write_all(&(v as u32).to_le_bytes()).unwrap();
        }
        out.write_all(&t.pool).unwrap();
        for x in t.ops{out.write_all(&x.to_le_bytes()).unwrap();}
        for (i,j) in c.stops{
            out.write_all(&i.to_le_bytes()).unwrap();
            out.write_all(&j.to_le_bytes()).unwrap();
        }
        out.write_all(&stream).unwrap();
        blocks+=1;
    }, |_|{});
    assert_eq!(blocks,431);
    out.flush().unwrap();
}
fn main(){
    let args:Vec<_>=std::env::args().collect();
    assert_eq!(args.len(),3);
    build(&std::fs::read(&args[1]).unwrap(),&args[2]);
}
