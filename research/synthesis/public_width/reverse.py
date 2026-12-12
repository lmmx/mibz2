def reverse(src):
    def change(before,after):
        nonlocal src
        assert src.count(before)==1
        src=src.replace(before,after)
    change('let mut primary = usize::MAX;', '''let mut primary = usize::MAX;
        let mut in_order=0usize;''')
    change('let j = head[i] as usize;', '''let j = in_order;
            in_order+=1;
            let (f,l)=(l,f);''')
    change('self.broad(n, p, out);','self.broad(n, p, out);\n            out.reverse();')
    return src
