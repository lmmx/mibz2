s=engine.read_text()
s=s[:s.index('#[inline(never)]\nfn cold')]+(d/'index_copy.rs').read_text()+'\n'+s[s.index('#[inline(never)]\npub(super) fn meet'):]
s=s.replace('    while left != 0 && !t.failed {', '''    let mut stop=t.stop;
    let data=t.v.first_chunk_mut::<{FLAT_SPACE+32}>()?;
    while left!=0 {''')
s=s.replace('let word = join(t, x.word, y.word);','''let word = join(data,&mut stop,x.word,y.word);
        if word==0 && (x.word|y.word)!=0{
            t.failed=true;
            t.stop=stop;
            return None;
        }''')
s=s.replace('    if t.failed || left != 0 {','    t.stop=stop;\n    if t.failed || left != 0 {')
if mode=='export':
    for target in ('model.tops(x,y,t);','model.replace(x,y,product,t);'):
        s=s.replace(target,target.replace(',t);',',&FlatSlice{v:data,stop,limit:FLAT_SPACE,failed:false});'))
engine.write_text(s)
