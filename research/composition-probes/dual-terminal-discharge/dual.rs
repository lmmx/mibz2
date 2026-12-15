// A side with a real interval has a pair of half-word links. A terminal
// has all future information except its word. In the top tag bits 27..30
// are the epoch, 19..26 the appended literal and 0..18 the source rank
// offset within the fixed flat queue. A bottom tag contains a destination.
type Face = [u32; 4];
const SOLVED: u32 = 1 << 31;
const LOW: u32 = 65535;
const START: u32 = (1 << 19) - 1;

fn split_faces(
    raw: &[u32], order: &[u32], n: u32, at: &mut [Face],
    thin: &[u32;256], starts:&[u32;256], cuts:&[[u32;256]],
) -> Option<(usize,usize,usize)> {
    let s=order.len();
    if s*2+2 > at.len() || cuts.len()>14 { return None; }
    at[0]=[0;4];
    let (mut x, mut next)=(0usize,s);
    let (mut base, mut pos,mut widest)=(0,0,0u32);
    for (i, sw) in raw.chunks_exact(3).enumerate() {
        let t=Strip::unpack(sw);
        if pos<t.from {
            let w=t.from-pos;
            next+=1;
            at[next]=[x as u32,SOLVED+base,w,0];
            at[x][0]|=(next as u32)<<16;
            x=next;
            widest=widest.max(w);
            base+=w;
        }
        let j=i+1;
        at[j]=[x as u32,0,t.width,flat_atom(t.byte)];
        at[x][0]|=(j as u32)<<16;
        x=j;
        pos=t.from+t.width;
        widest=widest.max(t.width);
    }
    if pos<n {
        next+=1;
        at[next]=[x as u32,SOLVED+base,n-pos,0];
        at[x][0]|=(next as u32)<<16;
        x=next;
        widest=widest.max(n-pos);
    }

    let mut y=0usize;
    let (mut a,mut epoch,mut rank,mut limit)=(0usize,0usize,0u32,0u32);
    pos=0;
    for i in 0..=s {
        let (id,to,end)=if i==s{(0,n,n)}else{
            let z=order[i] as usize;
            let sw=&raw[3*z..3*z+3];
            (z+1,sw[1],sw[1]+(sw[2]>>8))
        };
        let mut remaining=to-pos;
        while remaining!=0 {
            while limit==rank {
                if rank==thin[a] {
                    a+=1;
                    rank=0;
                    epoch=0;
                }else if limit!=0 {
                    epoch+=1;
                }
                while a<256 && thin[a]==0 {a+=1;}
                if a==256 { return None; }
                limit=cuts.get(epoch).map_or(thin[a],|c|c[a]);
                while limit==rank {
                    epoch+=1;
                    limit=cuts.get(epoch).map_or(thin[a],|c|c[a]);
                }
            }
            let w=remaining.min(limit-rank);
            let tag=SOLVED|((epoch as u32)<<27)|((a as u32)<<19)|((starts[a]>>1)+rank);
            next+=1;
            *at.get_mut(next)?=[tag,y as u32,w,0];
            at[y][1]|=(next as u32)<<16;
            y=next;
            rank+=w;
            widest=widest.max(w);
            remaining-=w;
        }
        if id!=0 {
            at[id][1]=y as u32;
            at[y][1]|=(id as u32)<<16;
            y=id;
        }
        pos=end;
    }
    (widest<=CERTIFIED_WIDTH).then_some((x,y,next))
}

fn release_faces(
    a:&mut [Face],mut x:usize, mut y:usize, mut n:u32, tape:&mut FlatSlice<'_>
) -> Option<usize> {
    let mut taken=0;
    while n!=0 && !tape.failed {
        let [xp,l,u,wx]=a[x];
        let [t,yp,v,wy]=a[y];
        let px=(xp&LOW) as usize;
        let py=(yp&LOW) as usize;
        let w=u.min(v);
        assert!(w>0 && w<=n);
        n-=w;
        taken+=1;
        if x==y {
            x=px;
            y=py;
            continue;
        }
        let word=tape.put(wx,wy);
        if u>v {
            let rest=u-v;
            a[x][2]=rest;
            a[y][3]=word;
            if l>=SOLVED {
                a[y][1]=l+rest;
                y=py;
            } else {
                let after=(l>>16) as usize;
                a[after][1]=(a[after][1]&!LOW)|y as u32;
                a[x][1]=(l&LOW)|(y as u32)<<16;
                a[y][1]=(l&!LOW)|x as u32;
                y=if py==x{y}else{py};
            }
        }else{
            let rest=v-u;
            a[x][3]=word;
            a[y][2]=rest;
            if t>=SOLVED {
                a[x][0]=t+rest;
                x=px;
            } else {
                let prev=if u==v{(t&LOW) as usize}else{y};
                let after=(t>>16) as usize;
                a[after][0]=(a[after][0]&!LOW)|x as u32;
                a[prev][0]=(a[prev][0]&LOW)|(x as u32)<<16;
                a[x][0]=(t&!LOW)|prev as u32;
                x=if px==y{x}else{px};
            }
            y=if u==v{py}else{y};
        }
    }
    if tape.failed {return None;}
    assert_eq!((x,y),(0,0));
    Some(taken)
}

impl Kernel {
    pub(in crate::open) fn discharge(
        &mut self, ns:usize,n:u32,m:u32,bits:u32,thin:&[u32;256],
        stats:&mut Counts,heads:&crate::open::outq::Heads,
        queue:&[u8], scratch:&mut [u8],
    )-> Option<()> {
        if ns<256 || !heads.flat || queue.len()>1<<20 {return None;}
        let mut tape=FlatSlice::create(scratch)?;
        let Kernel{bands,spelling,edges,inline16,lens,spill,..}=self;
        let (hdr,arena)=edges.split_at_mut(4*ns);
        let (raw,order)=hdr.split_at_mut(3*ns);
        let (a,_)=arena.as_chunks_mut::<4>();
        let keep=a.len().min(32768);
        let (x,y,count)=split_faces(raw,order,n,&mut a[..keep],thin,&heads.flat_starts,&spill.cuts)?;
        stats.open_nodes=count;
        stats.spirals=false;
        stats.steps=release_faces(a,x,y,n,&mut tape)?;
        let mut total=0u32;
        for &[top,bot,width,word] in &a[1..=count] {
            if top&bot&SOLVED!=0 {
                total+=width;
                bands.push(Band(((top as u64)<<32)|(bot-SOLVED) as u64));
                bands.push(Band(((width as u64)<<32)|word as u64));
            }
        }
        assert_eq!(total,m);
        let spans=bands.len()/2;
        if !crate::open::lanes::fits(false,256+spans,m,bits){return None;}
        stats.bands=spans;
        let long_table=&mut [0u32;1024][..];
        const LONG_TABLE:usize=1024;
        begin_inline_reset(if n>=65536{2048}else{0},inline16,lens);
        for pair in bands.chunks_exact(2) {
            let tag=(pair[0].0>>32) as u32;
            let dst=pair[0].0 as u32 as usize;
            let a=(tag>>19)&255;
            let width=(pair[1].0>>32) as usize;
            let node_word=pair[1].0 as u32;
            // INSERT-SEAL
            let src=((tag&START)<<1) as usize;
            let epoch=(tag>>27)&15;
            let packed=code<<bits | epoch<<16;
            crate::open::outq::fill_fwd_overlap(&mut edges[dst..dst+width],&queue[src..src+2*width],packed);
        }
        self.extra.clear();
        self.predecessor=None;
        stats.table_bytes=4*m as usize;
        Some(())
    }
}
