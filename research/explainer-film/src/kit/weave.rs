//! The row map without a dock: one line from each letter's sorted place to the same letter in the
//! last column, the walk over those lines, and how equal neighbours' lines close up into ribbons.

use super::look::{GOLD, INK, hue};
use super::rails::Rails;
use super::ribbon::{Point, band, curve, follow, outline, stroke, threads};
use super::time::{ease, lerp};
use crate::trace::Miniature;
use fframes::Svgr;

#[derive(Debug)]
pub struct Weave {
    pub n: usize,
    pub first: Vec<u8>,
    pub last: Vec<u8>,
    /// The row a line leads to, by the row it starts from.
    pub psi: Vec<usize>,
    /// The rows in the order of the walk.
    pub walk: Vec<usize>,
    pub kept: Vec<usize>,
    /// (row where it lands, width, letter, row where it leaves) of each long run.
    pub strips: Vec<(usize, usize, u8, usize)>,
}

/// How each part is drawn. `line`, `fuse` and `light` are asked for every row on the upper rail,
/// the row a line starts from.
#[derive(Clone, Copy)]
pub struct WeaveLook<'f> {
    /// How much of the line is drawn, from the top down.
    pub line: &'f dyn Fn(usize) -> f32,
    /// How far a long run's lines have closed up into its ribbon.
    pub fuse: &'f dyn Fn(usize) -> f32,
    /// How strongly a line or ribbon shows, 0 to 1.
    pub light: &'f dyn Fn(usize) -> f32,
    /// How far the kept rows, and the lines into them, have turned gold.
    pub gold: f32,
    /// Opacity of the upper cells, the tiles and the row numbers.
    pub upper: f32,
    pub lower: f32,
    pub numbers: f32,
    /// How far the kept rows' tiles have moved to the dock. The rails must be open.
    pub dock: f32,
    /// How far the dock's own lines have come down, each to the row where its walk starts. The tiles
    /// must have left those rows.
    pub starts: f32,
}

impl WeaveLook<'_> {
    pub const LINES: WeaveLook<'static> = WeaveLook {
        line: &|_| 1.0,
        fuse: &|_| 0.0,
        light: &|_| 1.0,
        gold: 0.0,
        upper: 1.0,
        lower: 1.0,
        numbers: 1.0,
        dock: 0.0,
        starts: 0.0,
    };

    pub const RIBBONS: WeaveLook<'static> = WeaveLook { fuse: &|_| 1.0, gold: 1.0, ..Self::LINES };
}

impl Weave {
    pub fn new(t: &Miniature) -> Self {
        Self {
            n: t.n,
            first: t.first.clone(),
            last: t.last.clone(),
            psi: t.psi.clone(),
            walk: t.walk.clone(),
            kept: t.open.retained.clone(),
            strips: t.open.strips.iter().map(|s| (s.row, s.width, s.byte, s.from)).collect(),
        }
    }

    pub fn is_kept(&self, row: usize) -> bool {
        self.kept.binary_search(&row).is_ok()
    }

    /// The dock slot of kept row `row`: arrivals keep the order in which they leave the upper rail.
    fn slot(&self, row: usize) -> usize {
        (0..self.n).filter(|&f| self.is_kept(self.psi[f])).position(|f| self.psi[f] == row).expect("a kept row")
    }

    /// Centre of `row`'s tile, on its way to the dock.
    fn tile_at(&self, rails: &Rails, row: usize, dock: f32) -> Point {
        let (x, y) = (rails.row(row) + rails.col / 2.0, rails.floor - rails.tile / 2.0);
        if dock <= 0.0 || !self.is_kept(row) {
            return (x, y);
        }
        let slot = self.slot(row);
        let to = rails.x + (slot as f32 + 0.5) * rails.col;
        // A tile that has to pass others goes over them
        let passed = self.kept.iter().filter(|&&r| r < row && self.slot(r) > slot).count();
        let up = ease(dock, 0.0, 0.3) * (1.0 - ease(dock, 0.7, 1.0));
        (lerp(x, to, dock), y - 25.0 * passed as f32 * up)
    }

    /// Ends of the line that starts at `row`.
    pub fn ends(&self, rails: &Rails, row: usize, dock: f32) -> (Point, Point) {
        let (x, y) = self.tile_at(rails, self.psi[row], dock);
        ((rails.row(row) + rails.col / 2.0, rails.upper_edge()), (x, y - rails.tile / 2.0))
    }

    pub fn draw<'a>(&self, rails: &Rails, look: WeaveLook) -> Svgr<'a> {
        // The kept rows' lines go over the ribbons, as they do in the exchange
        let (mut under, mut over): (Vec<Svgr<'a>>, Vec<Svgr<'a>>) = (Vec::new(), Vec::new());
        for row in 0..self.n {
            let kept = self.is_kept(self.psi[row]);
            let (shown, light) = ((look.line)(row).clamp(0.0, 1.0), (look.light)(row).clamp(0.0, 1.0));
            let fuse = if kept { 0.0 } else { (look.fuse)(row).clamp(0.0, 1.0) };
            if shown <= 0.0 || light <= 0.0 || fuse >= 1.0 {
                continue;
            }
            let (a, b) = self.ends(rails, row, look.dock);
            if kept && look.gold > 0.0 {
                over.push(threads(a, b, rails.col, rails.tile_w(), 1, look.gold * light * shown, 0.12));
            }
            if kept && look.gold >= 1.0 {
                continue;
            }
            let fill = hue(self.first[row]);
            let plain = if kept { 1.0 - look.gold } else { 1.0 };
            let pile = if kept { &mut over } else { &mut under };
            pile.push(if fuse > 0.0 {
                // The line itself widens, so nothing changes at the first instant
                let d = outline(|s| curve(a, b, s), rails.col / 2.0 * fuse, 0.0, shown);
                fframes::svgr!(<path d={d} fill={fill} stroke={fill} stroke-width={3.0 * (1.0 - fuse)} stroke-linejoin="round"
                    opacity={lerp(1.0, 0.46, fuse) * light} />)
            } else {
                let d = stroke(|s| curve(a, b, s), 0.0, shown, &[]);
                fframes::svgr!(<path d={d} fill="none" stroke={fill} stroke-width="3" opacity={light * plain} />)
            });
        }
        for &(row, width, byte, from) in &self.strips {
            if (look.fuse)(from) >= 1.0 {
                let (a, b) = (rails.row(from), rails.row(row));
                let mid = width as f32 * rails.col / 2.0;
                let ends = ((a + mid, rails.upper_edge()), (b + mid, rails.lower_edge(1)));
                under.push(band(ends.0, ends.1, mid - 1.8, hue(byte), 0.46 * (look.light)(from).clamp(0.0, 1.0), 1.0));
            }
        }
        // The lines by which the dock sends the kept rows on their way
        if look.starts > 0.0 {
            for (k, &row) in self.kept.iter().enumerate() {
                let from = (rails.slot(k) + rails.col / 2.0, rails.upper_edge());
                let to = (rails.row(row) + rails.col / 2.0, rails.floor - super::rails::PLATE);
                over.push(if look.starts < 1.0 {
                    let d = stroke(|s| curve(from, to, s), 0.0, look.starts, &[]);
                    fframes::svgr!(<path d={d} fill="none" stroke={GOLD} stroke-width="3" />)
                } else {
                    threads(from, to, rails.col, rails.tile_w(), 1, 1.0, 0.12)
                });
            }
        }
        fframes::svgr!(<g>{under}{over}{self.cells(rails, look)}</g>)
    }

    fn cells<'a>(&self, rails: &Rails, look: WeaveLook) -> Svgr<'a> {
        let w = rails.tile_w();
        let each: Vec<Svgr<'a>> = (0..self.n)
            .map(|r| {
                let x = rails.row(r) + rails.col / 2.0;
                let kept = self.is_kept(r);
                let gold = if kept { look.gold } else { 0.0 };
                let head = |kept: bool, o: f32| {
                    fframes::svgr!(<g opacity={o}>
                        <g opacity={look.numbers}>{rails.number(x, r, kept)}</g>
                        <g opacity={look.upper}>{rails.socket(x, self.first[r], kept)}</g>
                    </g>)
                };
                let (tx, ty) = self.tile_at(rails, r, look.dock);
                let at = (rails.floor - ty) / rails.tile - 0.5;
                let start = (kept && look.starts > 0.9).then(|| rails.plate(x, 0.0));
                fframes::svgr!(<g>
                    {(gold < 1.0).then(|| head(false, 1.0))}
                    {(gold > 0.0).then(|| head(true, gold))}
                    <rect x={x - w / 2.0} y={rails.floor + 2.0} width={w} height="2" fill={INK} opacity={0.55 * look.lower} />
                    <rect x={x - w / 2.0} y={rails.floor + 1.0} width={w} height="7" fill={GOLD} opacity={gold * (1.0 - look.dock) * look.lower} />
                    {start}
                    <g opacity={look.lower}>{rails.stand(tx, at, self.last[r])}</g>
                </g>)
            })
            .collect();
        fframes::svgr!(<g>{each}</g>)
    }

    /// Hops `from..hops` of the walk from the marked row, as a path: down a line to the same
    /// letter, straight up to that row's first letter, and on. Also where its head is.
    pub fn walked(&self, rails: &Rails, from: f32, hops: f32) -> (String, Point) {
        let mut d = String::new();
        let mut head = (0.0, 0.0);
        for hop in from.floor() as usize..hops.ceil() as usize {
            let row = self.walk[hop % self.n];
            let (a, b) = self.ends(rails, row, 0.0);
            let done = (hops - hop as f32).min(1.0);
            let skip = (from - hop as f32).max(0.0);
            // Three quarters of a hop go down the line, the rest up the column
            let point = |u: f32| if u < 0.75 { curve(a, b, u / 0.75) } else { (b.0, lerp(b.1, a.1, (u - 0.75) / 0.25)) };
            follow(&mut d, point, skip, done, &[0.75]);
            head = point(done);
        }
        (d, head)
    }

    /// A walk drawn in ink over the lines.
    pub fn trail<'a>(&self, rails: &Rails, from: f32, hops: f32, opacity: f32) -> Svgr<'a> {
        if hops <= from || opacity <= 0.0 {
            return Svgr::empty();
        }
        let (d, (x, y)) = self.walked(rails, from, hops);
        fframes::svgr!(<g opacity={opacity}>
            <path d={d.clone()} fill="none" stroke="#FFFFFF" stroke-width="8" stroke-linejoin="round" />
            <path d={d} fill="none" stroke={INK} stroke-width="4" stroke-linejoin="round" />
            <circle cx={x} cy={y} r="11" fill={INK} stroke="#FFFFFF" stroke-width="3" />
        </g>)
    }
}
