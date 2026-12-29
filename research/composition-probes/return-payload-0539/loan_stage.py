assert arm=='fj1'
append(lib,(d/'loan_check.rs').read_text())
append(cont,(d/'loan_inside.rs').read_text())
before(cont,'let away=initial && !shelf.refused.load(Relaxed);','if crate::refused(4){shelf.refused.store(true,Relaxed);}')
change(cont,'b=b.retire();','''let from=b.syms.bytes.as_ptr();
                            b=b.retire();
                            assert_eq!(from,self.bank.as_ptr().cast::<u8>());
                            crate::TAKEN.with(|s|s.set(s.get()+1));''')
before(cont,'(b,br)=read(b.syms.retire(),&mut self.scan)?;','crate::REFRESH.with(|s|s.set(s.get()+1));')
for i,at in enumerate(['shelf.build(&mut self.open.edges);','// (the strips are read where the front left them)','let end = Program::edit::<true, _>(&mut self.open, n, m, root, bits, Some(queues))?;'],1):
    after(op,at,'if crate::refuse_now('+str(i)+',&mut self.open.edges){return None;}')
