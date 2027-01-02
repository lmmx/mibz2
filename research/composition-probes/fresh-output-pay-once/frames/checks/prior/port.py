p='s3987/src/placed/contiguous.rs'; s=open(p).read()
def r(a,b,n=1):
    global s
    assert s.count(a)>=1,(a,s.count(a)); s=s.replace(a,b,n)
r('''        let s = &mut self.scratch;
        #[cfg(feature = "out-scratch-flat")]
        if let Some(prog) = buf.program.as_mut() {
            prog.reset();
        }
        let ptr = b.orig_ptr;
        buf.settled_crc = None;
''','''        let mut recycled = Some(recycled);
        let mut queue = |n: usize| {
            if n < QUEUED_WHOLE_BELOW {
                return Buffer::default();
            }
            let mut buf = recycled.take().map(|f| f()).unwrap_or_default();
            #[cfg(feature = "out-scratch-flat")]
            if let Some(prog) = buf.program.as_mut() {
                prog.reset();
            }
            buf.settled_crc = None;
            buf
        };
        let s = &mut self.scratch;
        let ptr = b.orig_ptr;
        let mut buf;
        let mut had: Option<Buffer> = None;
''')
r('''                    if n >= 65_536 {
                        let program =''','''                    if n >= 65_536 {
                        buf = queue(n);
                        let program =''')
r('''                            self.syms = b.syms;
                            return Some(Plan {
                                end: br.bit_pos(),
                                level,
                                len,
                                crc: b.crc,
                            });
                        }
''','''                            self.syms = b.syms;
                            return Some((Plan {
                                end: br.bit_pos(),
                                level,
                                len,
                                crc: b.crc,
                            }, buf));
                        }
                        had = Some(buf);
''')
r('''            if ptr as usize >= n {
                return None;
            }
            #[cfg(feature = "out-scratch-flat")]
            if n >= 65_536 {
''','''            if ptr as usize >= n {
                return None;
            }
            buf = had.take().unwrap_or_else(|| queue(n));
            #[cfg(feature = "out-scratch-flat")]
            if n >= 65_536 {
''')
r('''                    self.syms = b.syms;
                    return Some(Plan {
                        end: br.bit_pos(),
                        level,
                        len,
                        crc: b.crc,
                    });
''','''                    self.syms = b.syms;
                    return Some((Plan {
                        end: br.bit_pos(),
                        level,
                        len,
                        crc: b.crc,
                    }, buf));
''')
open(p,'w').write(s)
p='s3987/src/runs/ranks.rs'; s=open(p).read()
r('''        dst.resize(b.max_len + 16 + SPARE, 0);''','''        if dst.capacity() < b.max_len + 16 + SPARE {
            *dst = crate::demand_zero::try_zeroed(b.max_len + 16 + SPARE)?;
        } else {
            dst.resize(b.max_len + 16 + SPARE, 0);
        }''')
open(p,'w').write(s)
