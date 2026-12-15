    let p=b.orig_ptr;
    t.mark=p;
    t.rows=0;
    t.records=t.thin.len()+t.strips.len();
    t.runs=t.records;
    let mut cut=None;
    for (i,&[x,k,wc]) in t.strips.iter().enumerate(){
        let w=wc>>8;
        t.rows+=w;
        t.records+=((w-1)/127) as usize;
        if x+w<=p { t.mark-=w; }
        else if x<=p {
            cut=Some((i,x,k,w,wc&255));
            t.mark-=p-x;
            t.rows-=1;
            t.records-=1;
            t.runs-=1;
        }
    }
    if let Some((i,x,k,w,c))=cut{
        let l=p-x;
        let r=w-l-1;
        if l>0 {t.strips[i]=[x,k,(l<<8)|c];}
        if r>0 {
            let piece=[p+1,k+l+1,(r<<8)|c];
            if l==0 {t.strips[i]=piece;} else {t.strips.insert(i+1,piece);}
        }
    }
