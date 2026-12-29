assert arm in ('fhm','fh3')
priced=arm=='fh3'
if priced:
    exec((d/'chart_patch.py').read_text())
# Same actual context and explicit pricing boundary on both arms.
s=op.read_text()
sig="pub(crate) fn try_program_ranks<'f>("
head=s.index(sig)
start=s.index('crate::stamp(1);' if mode in ('probe','export') else 'shelf.build(&mut self.open.edges);',head)
end=s.index('let captured = if shelf.wired(',start)
body=s[start:end]
f=s[head:start].replace('pub(crate) fn try_program_ranks','fn construction_through_edit').replace('Option<usize>', 'Option<(usize,u32,u32,usize)>')
# The measuring boundary and the first caller both see the same mutable loans.
s=s[:head]+'''#[inline(never)]
    '''+f+body+'''Some((m,root,bits,end))
    }
    #[cfg(all(feature = "front-ranks", target_arch = "x86_64"))]
    '''+s[head:start]+'''let (m,root,bits,end)=self.construction_through_edit(ranks,n,lent,tape,scratch,plan,k,shelf)?;
        '''+('crate::stamp(7);\n' if mode in ('probe','export') else '')+('''plan.address.rollback(&mut self.open,m,bits);
        ''' if priced else '')+s[end:]
op.write_text(s)
if mode in ('probe','export'):change(tour,'crate::stamp(7);','')
