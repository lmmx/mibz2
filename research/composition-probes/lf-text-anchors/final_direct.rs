mod landing;
struct Snapshot {
    base: Runs,
    table: Jump<32>,
    ids: Vec<u32>,
    supplied: landing::Plan,
}
static TABLES: Mutex<BTreeMap<u64, Arc<Snapshot>>> = Mutex::new(BTreeMap::new());
pub(crate) struct Pages {
    data: Arc<Snapshot>,
    actual: Option<landing::Plan>,
}
impl Pages {
    fn plan(&self) -> &landing::Plan {
        self.actual.as_ref().unwrap_or(&self.data.supplied)
    }
    pub(crate) fn bytes(&self) -> usize {
        self.plan().bytes
    }
    #[inline(never)]
    pub(crate) fn finish(&self, dst: &mut [u8], k: crate::Kernels) -> Option<u32> {
        if dst.len() != self.bytes() {
            return None;
        }
        self.plan()
            .write(&self.data.table.words, &self.data.ids, dst);
        Some(crate::crc::crc32(dst, k))
    }
}
#[inline(never)]
pub(crate) fn prepare(rec: &[u16], n: usize, ptr: u32, bit: u64, arm: usize) -> Option<Pages> {
    hit();
    match arm {
        9 | 12 => {
            let base = Runs::new(rec, n);
            let table = Jump::<32>::make(&base);
            let ids = table.sample(ptr, n);
            let supplied = landing::Plan::make(&base, &table, &ids, n)?;
            let data = Arc::new(Snapshot {
                base,
                table,
                ids,
                supplied,
            });
            if arm == 9 {
                TABLES.lock().unwrap().insert(bit % period(), data.clone());
            }
            Some(Pages { data, actual: None })
        }
        10 | 11 => {
            let data = TABLES.lock().unwrap().get(&(bit % period()))?.clone();
            let actual = if arm == 10 {
                Some(landing::Plan::make(&data.base, &data.table, &data.ids, n)?)
            } else {
                None
            };
            Some(Pages { data, actual })
        }
        _ => None,
    }
}
