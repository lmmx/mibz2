// One copier owns each aligned extent. Only the first and last can be partial.
// The decoder can share a block across extents. Every consumed buffer makes
// exactly one return trip, no matter which task drops its last reference.
type Part=(Arc<Vec<u8>>,usize,usize);
fn tiled(
    spare:&mut [MaybeUninit<u8>],
    next:&mut dyn FnMut(Vec<u8>)->Option<Result<Vec<u8>,Error>>,
    a:&mut Asm,
    shape:Shape,
    mode:usize,
)->usize{
    type Job<'a>=(&'a mut [MaybeUninit<u8>],Vec<Part>);
    let extent=2<<20;
    let (tx,rx)=sync_channel::<Job<'_>>(shape.copiers);
    let rx=Mutex::new(rx);
    let rx=&rx;
    let (ret,done)=channel::<Vec<Vec<u8>>>();
    let mut carved=0;
    std::thread::scope(|scope|{
        for _ in 0..shape.copiers{
            let ret=ret.clone();
            scope.spawn(move||loop{
                let job=rx.lock().unwrap_or_else(|e|e.into_inner()).recv();
                let Ok((dst,parts))=job else{return};
                if mode&1!=0 {populate(dst);}
                let mut free=Vec::new();
                let mut at=0;
                for (b,i,count) in parts {
                    copy_range(&mut dst[at..at+count],&b[i..i+count],mode);
                    at+=count;
                    if let Some(v)=Arc::into_inner(b){free.push(v);}
                }
                assert_eq!(at,dst.len());
                if ret.send(free).is_err(){return;}
            });
        }
        let mut rest=spare;
        let mut outstanding=0;
        while !rest.is_empty() {
            for buffers in done.try_iter(){
                outstanding-=1;
                for b in buffers{a.back(b);}
            }
            while a.held>shape.inflight && outstanding>0{
                let buffers=done.recv().unwrap();
                outstanding-=1;
                for b in buffers{a.back(b);}
            }
            let left=rest.as_ptr().align_offset(extent);
            let limit=rest.len().min(if left==0{extent}else{left});
            let mut parts=Vec::with_capacity(4);
            let mut used=0;
            while used<limit && parts.len()<256 {
                let (b,at)=if let Some(c)=a.carry.take(){c}else{
                    match next(a.free.pop().unwrap_or_default()){
                        None=>{a.end=Some(Ok(()));break;}
                        Some(Err(e))=>{a.end=Some(Err(e));break;}
                        Some(Ok(b))=>{
                            if b.is_empty(){a.back(b);continue;}
                            a.held+=b.len();
                            (Arc::new(b),0)
                        }
                    }
                };
                let count=(b.len()-at).min(limit-used);
                used+=count;
                if at+count<b.len(){a.carry=Some((b.clone(),at+count));}
                parts.push((b,at,count));
            }
            if used>0{
                let (dst,remaining)=rest.split_at_mut(used);
                rest=remaining;
                tx.send((dst,parts)).unwrap();
                outstanding+=1;
                carved+=used;
            }
            if a.end.is_some(){break;}
        }
        drop(tx);
    });
    for b in done.try_iter().flatten(){a.back(b);}
    carved
}
