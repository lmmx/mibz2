change(ret,'    tape.stop = saved;', '    tape.stop = saved;\n    tape.failed=false;')
change(ret,'    let mut ndrop=0;', '    let mut ndrop=0;\n    let mut spare=ns;')
s=ret.read_text()
i=s.index('        while at_x < ns')
j=s.index('        entry[1] = end;',i)
s=s[:i]+(d/'fold.rs').read_text()+s[j:]
s=s.replace('        a[j+1]=b;', '        a[j+1]=b;\n        a[i+2]=(id<<16)|(a[i+2]&65535);')
cut=(d/'cut.rs').read_text()
if mode=='export':
    cut+=(d/'check_cut.rs').read_text()
else:
    cut=cut.replace('    let mut folded=0;','').replace('        folded+=1;','')
i=s.index('    let images = Images {',s.index('fn project_gaps('))
ret.write_text(s[:i]+cut+s[i:])
