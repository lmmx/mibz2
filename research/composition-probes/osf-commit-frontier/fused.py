from pathlib import Path

def fuse(src,cursor,diagnostic=False):
    here=Path(__file__).resolve().parent
    p=src/"crc.rs"
    p.write_text(p.read_text()+"\n"+(here/"clean.rs").read_text())
    # The initial read of the mask may use three bytes of lookahead, but
    # the address we return always denotes a token boundary. A prefix
    # shorter than one line uses the ordinary tail, even at EOF.
    entry="        let at = self.at;"
    mark="MODE == 7" if diagnostic else "true"
    s=cursor.replace(entry,'''        if ENABLE && *d - self.at >= 131 {
            debug_assert_eq!(self.fed,self.at);
            let (used,reg) = crc::clean_prefix(self.reg, &out[self.at..*d], k);
            self.at += used;
            self.fed += used;
            self.reg = reg;
            if !last && *d - self.at < 67 {
                self.raw = raw;
                self.dest = *d;
                return true;
            }
        }
'''.replace("ENABLE",mark)+entry)
    assert s!=cursor
    assert 'let end = if last { self.at } else { self.at & !16383 };' in s
    return s.replace('let end = if last { self.at } else { self.at & !16383 };',
                     'let end = if last || '+mark+' { self.at } else { self.at & !16383 };')
