// A temporary symbol column is read-only after decode_runs returns.
// Ordinary callers keep their owned vector. No lifetime is extended.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Column<'a>(std::borrow::Cow<'a, [u8]>);
impl Column<'_> {
    pub(crate) fn owned(&mut self) -> &mut Vec<u8> {
        self.0.to_mut()
    }
    pub(crate) fn capacity(&self) -> usize {
        match &self.0 {
            std::borrow::Cow::Borrowed(s) => s.len(),
            std::borrow::Cow::Owned(v) => v.capacity(),
        }
    }
    pub(crate) fn as_slice(&self) -> &[u8] {
        self.0.as_ref()
    }
    pub(crate) fn push(&mut self, b: u8) {
        self.owned().push(b);
    }
}
impl std::ops::Deref for Column<'_> {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        self.as_slice()
    }
}
impl std::ops::DerefMut for Column<'_> {
    fn deref_mut(&mut self) -> &mut [u8] {
        self.owned()
    }
}
impl<'b> IntoIterator for &'b Column<'_> {
    type Item = &'b u8;
    type IntoIter = std::slice::Iter<'b, u8>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl From<Vec<u8>> for Column<'static> {
    fn from(x: Vec<u8>) -> Self {
        Self(std::borrow::Cow::Owned(x))
    }
}
impl FromIterator<u8> for Column<'static> {
    fn from_iter<I: IntoIterator<Item = u8>>(xs: I) -> Self {
        Vec::from_iter(xs).into()
    }
}

pub(crate) type SymBuf = Contents<'static>;
impl Contents<'_> {
    // Called only after the last read. There is deliberately no copy of
    // borrowed bytes, even when the block will have to be decoded again.
    pub(crate) fn retire(self) -> SymBuf {
        let bytes = match self.bytes.0 {
            std::borrow::Cow::Borrowed(_) => Column::default(),
            std::borrow::Cow::Owned(v) => Column::from(v),
        };
        SymBuf {
            bytes,
            pos256: self.pos256,
        }
    }
}

impl CompactSymbols<'_> {
    pub(crate) fn retire(self) -> CompactSymbols<'static> {
        CompactSymbols {
            syms: self.syms.retire(),
            crc: self.crc,
            orig_ptr: self.orig_ptr,
            seq_to_unseq: self.seq_to_unseq,
            eob: self.eob,
            max_len: self.max_len,
        }
    }
}

struct FirstUse<'a> {
    raw: &'a mut [u8],
    done: usize,
    pos: Vec<u32>,
}
impl SymSink for FirstUse<'_> {
    #[inline(always)]
    fn append_chunk(&mut self, chunk: &[u8], pos: &[u16]) {
        let start = self.done;
        self.done += chunk.len();
        let dst = &mut self.raw[start..self.done];
        dst.copy_from_slice(chunk);
        for &i in pos {
            dst[i as usize] = 255;
            self.pos.push((start + i as usize) as u32);
        }
    }
    #[inline(always)]
    fn push_end(&mut self, _: u16) {}
}

pub(crate) fn read_in_words<'a>(
    br: &mut Bits,
    level: u32,
    storage: &'a mut [u8],
    pos: Vec<u32>,
    scratch: &mut ScanScratch,
) -> Option<CompactSymbols<'a>> {
    let ParsedHeader::Block {
        crc,
        orig_ptr,
        seq_to_unseq,
        eob,
        max_len,
        n_runs,
        r,
    } = read_block_header(br, level, scratch).ok()?
    else {
        return None;
    };
    let mut target = FirstUse {
        raw: storage,
        done: 0,
        pos,
    };
    target.pos.clear();
    assert!(target.raw.len() >= MAX_SYMS);
    let (result, r) = decode_runs(
        &scratch.tables,
        &scratch.runs[..n_runs],
        r,
        br.parts().0,
        &mut scratch.chunk,
        &mut scratch.patches,
        &mut target,
    );
    br.set(r);
    result.ok()?;
    let syms = Contents {
        bytes: Column(std::borrow::Cow::Borrowed(&target.raw[..target.done])),
        pos256: target.pos,
    };
    Some(CompactSymbols {
        crc,
        orig_ptr,
        seq_to_unseq,
        syms,
        eob,
        max_len,
    })
}
