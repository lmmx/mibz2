
// Inject into joined/tests.rs. Caller toggles the first reader for
// the next check. Way::Apart and shipped are independent controls.
impl Pair {
    pub(super) fn bounded_strips(&mut self, restore: bool) {
        let allowed = super::dense::Dense::strip_words(self.level as usize * 100_000);
        for r in &self.ranks[..2] {
            assert_eq!(r.strips.capacity(), allowed, "unplanned strip growth");
        }
        self.fronts[0].dense_way(if restore { Way::Own } else { Way::Plain });
    }
}
