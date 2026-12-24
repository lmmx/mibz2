//! The exchange: every ribbon of the constructor's state, before and during each of its joins.
//!
//! A ribbon's word stands where the ribbon lands, one copy for each of its rows: a block of tiles
//! as wide as the ribbon and as tall as the word. A join takes the block on the last rows and sets
//! it down where the ribbon that leaves those rows lands.
//!
//! The state is replayed from the fixture's ribbons and steps by the rule the constructor uses.
//! Nothing here decides a step; the fixture says which, and the tests check that the replay ends
//! where the fixture does.

use super::line::TextLine;
use super::look::{Anchor, GOLD, INK, PAPER, RED, hue, mono};
use super::rails::{PLATE, Rails};
use super::ribbon::{Point, band, curve, stroke, threads};
use super::time::{ease, lerp, linear};
use crate::trace::{Miniature, Step};
use fframes::Svgr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ribbon {
    pub id: usize,
    pub width: usize,
    /// First column on the upper rail, where the ribbon leaves.
    pub up: usize,
    /// First column on the lower rail, where it lands.
    pub down: usize,
    pub word: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct State {
    /// Columns that are left, dock included.
    pub size: usize,
    /// In the order they leave.
    pub ribbons: Vec<Ribbon>,
}

/// Where one join happens.
#[derive(Debug, Clone, Copy)]
pub struct Splice {
    /// First of the rows that go, as a column, and how many.
    pub rows: usize,
    pub width: usize,
    /// First upper column of the block's own ribbon (the part that moves).
    pub from: usize,
    /// First lower column of the place it goes to.
    pub to: usize,
    /// Tiles in the block, and tiles already standing where it goes.
    pub block: usize,
    pub under: usize,
}

/// One letter of the text, standing in a finished tower.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    /// Its place in the text.
    pub at: usize,
    /// Its tower's column, and how many tiles are below it.
    pub slot: usize,
    pub high: usize,
    /// The kept row, by rank, whose word it is in.
    pub rank: usize,
}

#[derive(Debug)]
pub struct Exchange {
    pub n: usize,
    pub m: usize,
    first: Vec<u8>,
    kept: Vec<usize>,
    /// The letter by which each dock slot is reached.
    pub arrivals: Vec<u8>,
    /// `states[k]` is what join `k` finds; the last one is what is left.
    pub states: Vec<State>,
    pub steps: Vec<Step>,
}

/// Opacity of a ribbon at rest.
const SASH: f32 = 0.46;
/// The part of the way onward that goes up the rows.
const UP: f32 = 0.42;

/// How much of a join is shown. All zero is the state before it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Moment {
    /// The rows are outlined, everything else steps back.
    pub focus: f32,
    /// A line leads from the block, up the rows and down the next ribbon.
    pub guide: f32,
    /// The wider of the two is slit.
    pub cut: f32,
    /// The block travels.
    pub go: f32,
    /// The empty columns go.
    pub leave: f32,
    /// The guide leads one column first, then the others.
    pub lead: bool,
}

impl Moment {
    /// How far the stops have closed: they do as the block lands.
    pub fn closed(&self) -> f32 {
        ease(self.go, 0.8, 1.0)
    }
}

/// One join's schedule inside a scene, in seconds.
#[derive(Debug, Clone, Copy)]
pub struct Play {
    pub start: f32,
    pub look: f32,
    /// Outlined and still: time to see what is about to happen.
    pub wait: f32,
    pub guide: f32,
    pub lead: bool,
    pub cut: f32,
    pub go: f32,
    pub leave: f32,
}

impl Play {
    /// Every part in proportion, for joins that need no telling.
    pub fn quick(start: f32, seconds: f32) -> Self {
        let (look, go, leave) = (0.24 * seconds, 0.52 * seconds, 0.2 * seconds);
        Self { start, look, wait: 0.0, guide: 0.0, lead: false, cut: 0.0, go, leave }
    }

    pub fn goes(&self) -> f32 {
        self.start + self.look + self.wait + self.guide + self.cut
    }

    pub fn lands(&self) -> f32 {
        self.goes() + self.go
    }

    pub fn ends(&self) -> f32 {
        self.lands() + self.leave
    }

    pub fn moment(&self, t: f32) -> Moment {
        let guided = self.start + self.look + self.wait + self.guide;
        Moment {
            focus: ease(t, self.start, self.start + self.look.clamp(0.1, 0.6)) * (1.0 - ease(t, self.lands(), self.ends())),
            guide: if self.guide > 0.0 { linear(t, guided - self.guide, guided) } else { 0.0 },
            cut: if self.cut > 0.0 { ease(t, guided, self.goes()) } else { ease(t, self.start, self.goes()) },
            go: linear(t, self.goes(), self.lands()),
            leave: ease(t, self.lands(), self.ends()),
            lead: self.lead,
        }
    }
}

/// The join that `plays` is at, and the moment within it.
pub fn playing(plays: &[Play], first: usize, t: f32) -> (usize, Moment) {
    let i = plays.iter().take_while(|p| t >= p.start).count().saturating_sub(1);
    if t >= plays[i].ends() { (first + i + 1, Moment::default()) } else { (first + i, plays[i].moment(t)) }
}

impl Exchange {
    pub fn new(t: &Miniature) -> Self {
        let o = &t.open;
        let mut width: Vec<usize> = o.ribbons.iter().map(|r| r.width).collect();
        let mut word: Vec<Vec<u8>> = o.ribbons.iter().map(|r| r.word.clone()).collect();
        let (mut lands, mut leaves) = (o.lands.clone(), o.leaves.clone());
        let snapshot = |lands: &[usize], leaves: &[usize], width: &[usize], word: &[Vec<u8>]| {
            let mut down = vec![0; width.len()];
            let mut at = 0;
            for &id in lands {
                down[id] = at;
                at += width[id];
            }
            let (mut up, mut ribbons) = (0, Vec::new());
            for &id in leaves {
                ribbons.push(Ribbon { id, width: width[id], up, down: down[id], word: word[id].clone() });
                up += width[id];
            }
            State { size: up, ribbons }
        };
        let mut states = vec![snapshot(&lands, &leaves, &width, &word)];
        for s in &o.steps {
            let (x, y, w) = (s.into, s.out, s.rows);
            if x == y {
                lands.pop();
                leaves.pop();
            } else if s.into_width <= s.out_width {
                lands.pop();
                let at = lands.iter().position(|&i| i == y).expect("the ribbon lands somewhere");
                lands.insert(at + 1, x);
                word[x] = s.joined.clone();
                width[y] -= w;
                if width[y] == 0 {
                    lands.remove(at);
                    leaves.pop();
                }
            } else {
                leaves.pop();
                let at = leaves.iter().position(|&i| i == x).expect("the ribbon leaves somewhere");
                leaves.insert(at + 1, y);
                word[y] = s.joined.clone();
                width[x] -= w;
            }
            states.push(snapshot(&lands, &leaves, &width, &word));
        }
        let mut arrivals: Vec<u8> = o.retained.iter().map(|&r| t.last[r]).collect();
        arrivals.sort_unstable();
        Self {
            n: t.n,
            m: o.m,
            first: t.first.clone(),
            kept: o.retained.clone(),
            arrivals,
            states,
            steps: o.steps.clone(),
        }
    }

    pub fn is_kept(&self, row: usize) -> bool {
        self.kept.binary_search(&row).is_ok()
    }

    /// Kept row number `k`.
    pub fn kept(&self, k: usize) -> usize {
        self.kept[k]
    }

    /// The letters that stand where column `j` of a ribbon lands, from the top down. In the dock
    /// the last one is the letter by which the kept row is reached.
    pub fn tower(&self, r: &Ribbon, j: usize) -> Vec<u8> {
        let mut w = r.word.clone();
        if r.down < self.m {
            w.push(self.arrivals[r.down + j]);
        }
        w
    }

    fn height(&self, r: &Ribbon) -> usize {
        r.word.len() + usize::from(r.down < self.m)
    }

    /// Where the ribbon ends: on top of its tower, or on the start mark there.
    fn landing(&self, rails: &Rails, r: &Ribbon) -> f32 {
        rails.lower_edge(self.height(r)) - if r.up < self.m { PLATE } else { 0.0 }
    }

    fn ribbon<'q>(&'q self, k: usize, id: usize) -> &'q Ribbon {
        self.states[k].ribbons.iter().find(|r| r.id == id).expect("a live ribbon")
    }

    pub fn splice(&self, k: usize) -> Splice {
        let s = &self.steps[k];
        let (x, y) = (self.ribbon(k, s.into), self.ribbon(k, s.out));
        Splice {
            rows: self.states[k].size - s.rows,
            width: s.rows,
            from: x.up + x.width - s.rows,
            to: y.down + y.width - s.rows,
            block: self.height(x),
            under: self.height(y),
        }
    }

    /// How far the block of join `k` has moved from the rows that go: right and down.
    fn carry(&self, rails: &Rails, k: usize, go: f32) -> Point {
        let c = self.splice(k);
        let across = rails.column(c.to) - rails.column(c.rows);
        let set_down = -(c.under as f32) * rails.tile;
        // Over whatever stands in between, as far as the picture allows
        let between = self.states[k]
            .ribbons
            .iter()
            .filter(|r| r.down + r.width > c.to + c.width && r.down < c.rows)
            .map(|r| self.height(r))
            .max()
            .unwrap_or(0)
            .max(c.under);
        let room = rails.floor - rails.upper_edge() - 64.0 - c.block as f32 * rails.tile;
        let over = -(between as f32 * rails.tile + 26.0).min(room);
        let over = over.min(set_down - 12.0);
        let y = lerp(over * ease(go, 0.0, 0.42), set_down, ease(go, 0.7, 1.0));
        (across * ease(go, 0.14, 0.84), y)
    }

    /// Up the rows that go and, from `UP` on, down the ribbon that leaves them, for the block's column `j`.
    fn onward(&self, rails: &Rails, k: usize, j: usize) -> impl Fn(f32) -> Point + use<> {
        let c = self.splice(k);
        let half = rails.col / 2.0;
        let start = (rails.column(c.rows + j) + half, rails.lower_edge(c.block));
        let up = (start.0, rails.upper_edge());
        let down = (rails.column(c.to + j) + half, rails.lower_edge(c.under));
        move |s: f32| {
            if s < UP { (start.0, lerp(start.1, up.1, s / UP)) } else { curve(up, down, (s - UP) / (1.0 - UP)) }
        }
    }

    /// The whole diagram at a moment of join `k`. `k` may be the number of joins: what is left.
    pub fn draw<'a>(&self, rails: &Rails, k: usize, now: Moment) -> Svgr<'a> {
        let q = &self.states[k];
        let step = self.steps.get(k).filter(|_| now != Moment::default());
        let Some(s) = step else {
            let towers: Vec<Svgr<'a>> = q.ribbons.iter().map(|r| self.block(rails, r, 0..r.width)).collect();
            return fframes::svgr!(<g>{self.bare(rails, k)}{towers}</g>);
        };

        let c = self.splice(k);
        let (x, y) = (self.ribbon(k, s.into), self.ribbon(k, s.out));
        let (quiet, dim) = (lerp(1.0, 0.22, now.focus), lerp(1.0, 0.4, now.focus));
        let others = || q.ribbons.iter().filter(|r| r.id != x.id && r.id != y.id);
        let towers: Vec<Svgr<'a>> = others().map(|r| self.block(rails, r, 0..r.width)).collect();
        // Every ribbon with its identity, so that the order they are painted in never changes
        let mut flows: Vec<(usize, Svgr<'a>)> =
            others().map(|r| (r.id, self.flow(rails, r, 0..r.width, quiet, 1.0))).collect();
        let mut blocks: Vec<Svgr<'a>> = Vec::new();
        let strong = lerp(1.0, 1.7, now.focus);
        if x.id == y.id {
            // Nobody who starts on a kept row ever gets here: the loop falls out of the picture
            let away = ease(now.go, 0.0, 1.0);
            flows.push((x.id, self.flow(rails, x, 0..x.width, strong * (1.0 - away), 1.0)));
            let b = self.block(rails, x, 0..x.width);
            blocks.push(fframes::svgr!(<g opacity={1.0 - away} transform={format!("translate(0 {:.1})", 90.0 * away)}>{b}</g>));
        } else {
            // What the slit leaves behind. Until it is through, the wider ribbon is one piece, and
            // the part that takes part is laid over it.
            let whole = now.go <= 0.0 && now.cut < 1.0;
            for r in [x, y] {
                let left = r.width - s.rows;
                if left > 0 {
                    let shown = if whole { r.width } else { left };
                    flows.push((r.id, self.flow(rails, r, 0..shown, lerp(strong, quiet, now.cut), 1.0)));
                    blocks.push(self.block(rails, r, 0..left));
                }
            }
            let over = {
                let shade = |s: f32| (SASH * s).min(1.0);
                (1.0 - (1.0 - shade(strong)) / (1.0 - shade(lerp(strong, quiet, now.cut)))) / SASH
            };
            let strength = |r: &Ribbon| if whole && r.width > s.rows { over } else { strong };
            let edge = |r: &Ribbon| if whole && r.width > s.rows { now.cut } else { 1.0 };
            // The ribbon that leaves the rows shows the way, and is used up
            let used = ease(now.go, 0.35, 0.95);
            flows.push((y.id, self.flow(rails, y, y.width - s.rows..y.width, strength(y) * (1.0 - used), edge(y))));
            blocks.push(self.block(rails, y, y.width - s.rows..y.width));
            // The block and its own ribbon
            let (dx, dy) = self.carry(rails, k, now.go);
            let part = x.width - s.rows..x.width;
            let mid = rails.mid(c.rows, s.rows) + dx;
            let from = (rails.mid(c.from, s.rows), rails.upper_edge());
            let to = (mid, self.landing(rails, x) + dy);
            let becomes_gold = x.up < self.m || c.to < self.m;
            let gold = if x.up < self.m { 1.0 } else if becomes_gold { ease(now.go, 0.5, 1.0) } else { 0.0 };
            if gold < 1.0 {
                let hue = x.word.first().copied();
                flows.push((x.id, self.sash(rails, from, to, s.rows, hue, strength(x) * (1.0 - gold), edge(x))));
            }
            if gold > 0.0 {
                flows.push((x.id, self.sash(rails, from, to, s.rows, None, strength(x) * gold, edge(x))));
            }
            let b = self.block(rails, x, part);
            blocks.push(fframes::svgr!(<g transform={format!("translate({dx:.1} {dy:.1})")}>{b}</g>));
        }
        flows.sort_by_key(|(id, _)| *id);
        let flows: Vec<Svgr<'a>> = flows.into_iter().map(|(_, drawn)| drawn).collect();

        let slit = (s.into_width != s.out_width && now.cut > 0.0).then(|| self.slit(rails, k, now));
        let going = self.going(rails, k, now);
        let guide = (now.guide > 0.0 && now.go < 1.0).then(|| {
            let shown = |j: usize| match (now.lead, j + 1 == s.rows) {
                (false, _) => now.guide,
                (true, true) => linear(now.guide, 0.0, 0.42),
                (true, false) => linear(now.guide, 0.62, 1.0),
            };
            let lines: String = (0..s.rows).map(|j| stroke(self.onward(rails, k, j), 0.0, shown(j), &[UP])).collect();
            let gone = 1.0 - ease(now.go, 0.0, 0.5);
            // The one that leads is heavier until the others join it
            let lead = if now.lead { 1.0 - linear(now.guide, 0.62, 0.8) } else { 0.0 };
            let (thick, halo) = (lerp(3.6, 5.5, lead), lerp(6.5, 10.0, lead));
            fframes::svgr!(<g opacity={gone}>
                <path d={lines.clone()} fill="none" stroke={PAPER} stroke-width={halo} stroke-linejoin="round" opacity="0.8" />
                <path d={lines} fill="none" stroke={RED} stroke-width={thick} stroke-linejoin="round" />
            </g>)
        });
        fframes::svgr!(<g>
            {flows}
            <g opacity={dim}>{self.heads(rails, 0..c.rows)}{towers}</g>
            {going}{guide}{blocks}{slit}
        </g>)
    }

    /// Ribbons, cells and rails between two joins, without the towers.
    pub fn bare<'a>(&self, rails: &Rails, k: usize) -> Svgr<'a> {
        let q = &self.states[k];
        let mut each: Vec<&Ribbon> = q.ribbons.iter().collect();
        each.sort_by_key(|r| r.id);
        let flows: Vec<Svgr<'a>> = each.into_iter().map(|r| self.flow(rails, r, 0..r.width, 1.0, 1.0)).collect();
        fframes::svgr!(<g>{flows}{self.heads(rails, 0..q.size)}</g>)
    }

    /// The letters of the text in the towers that are left, in the text's order.
    pub fn standing(&self, text: &TextLine) -> Vec<Standing> {
        let done = self.steps.len();
        let mut all = Vec::with_capacity(text.len());
        for r in &self.states[done].ribbons {
            for j in 0..r.width {
                let word = self.tower(r, j);
                let from = text.rows.iter().position(|&row| row == self.kept[r.up + j]).expect("a stop");
                let h = word.len();
                all.extend((0..h).map(|i| Standing { at: from + i, slot: r.down + j, high: h - 1 - i, rank: r.up + j }));
            }
        }
        all.sort_by_key(|s| s.at);
        all
    }

    /// An outline around the towers under ribbon `id`, before join `k`.
    pub fn frame<'a>(&self, rails: &Rails, k: usize, id: usize, dashed: bool, opacity: f32) -> Svgr<'a> {
        let r = self.ribbon(k, id);
        let (x0, x1) = (rails.column(r.down), rails.column(r.down + r.width - 1) + rails.col);
        let y = rails.lower_edge(self.height(r));
        let dashes = if dashed { "9 6" } else { "none" };
        fframes::svgr!(<rect x={x0 - 2.0} y={y - 5.0} width={x1 - x0 + 4.0} height={rails.floor - y + 9.0} rx="7" fill="none"
            stroke={RED} stroke-width="4.5" stroke-dasharray={dashes} opacity={opacity} />)
    }

    /// The rows that go: their upper cells, and the outline around them.
    fn going<'a>(&self, rails: &Rails, k: usize, now: Moment) -> Svgr<'a> {
        let c = self.splice(k);
        let (x0, x1) = (rails.column(c.rows), rails.column(c.rows + c.width - 1) + rails.col);
        let (top, bottom) = (rails.top - rails.head / 2.0 - 9.0, rails.floor + 9.0);
        let width = (x1 - x0) * (1.0 - now.leave);
        fframes::svgr!(<g opacity={1.0 - now.leave}>
            {self.heads(rails, c.rows..c.rows + c.width)}
            <rect x={x0 - 6.0} y={top} width={width + 12.0} height={bottom - top} rx="7" fill="none"
                stroke={RED} stroke-width="5" opacity={now.focus} />
        </g>)
    }

    /// The cut between the rows that take part and the rest of the wider one.
    fn slit<'a>(&self, rails: &Rails, k: usize, now: Moment) -> Svgr<'a> {
        let s = &self.steps[k];
        let r = if s.into_width > s.out_width { self.ribbon(k, s.into) } else { self.ribbon(k, s.out) };
        let left = r.width - s.rows;
        let from = (rails.column(r.up + left), rails.upper_edge());
        let foot = self.landing(rails, r);
        let to = (rails.column(r.down + left), foot);
        let floor = rails.floor + 14.0;
        let line = move |t: f32| if t < 0.75 { curve(from, to, t / 0.75) } else { (to.0, lerp(foot, floor, (t - 0.75) / 0.25)) };
        let d = stroke(line, 0.0, now.cut, &[0.75]);
        fframes::svgr!(<g opacity={1.0 - ease(now.go, 0.0, 0.4)}>
            <path d={d.clone()} fill="none" stroke={PAPER} stroke-width="7" />
            <path d={d} fill="none" stroke={RED} stroke-width="3.4" />
        </g>)
    }

    /// Columns `part` of a ribbon.
    fn flow<'a>(&self, rails: &Rails, r: &Ribbon, part: std::ops::Range<usize>, strength: f32, edge: f32) -> Svgr<'a> {
        let width = part.len();
        let gold = r.up < self.m || r.down < self.m;
        let (a, b) = (rails.mid(r.up + part.start, width), rails.mid(r.down + part.start, width));
        let letter = if gold { None } else { r.word.first().copied() };
        self.sash(rails, (a, rails.upper_edge()), (b, self.landing(rails, r)), width, letter, strength, edge)
    }

    /// `width` rows on their way: a band in the letter's colour, or single gold lines.
    fn sash<'a>(&self, rails: &Rails, from: Point, to: Point, width: usize, letter: Option<u8>, strength: f32, edge: f32) -> Svgr<'a> {
        match letter {
            Some(b) => band(from, to, width as f32 * rails.col / 2.0 - 1.8, hue(b), (SASH * strength).min(1.0), edge),
            None => {
                let wash = if strength > 1.0 { lerp(0.12, 0.5, (strength - 1.0) / 0.7) } else { 0.12 };
                threads(from, to, rails.col, rails.tile_w(), width, strength.min(1.0), wash)
            }
        }
    }

    /// The towers of columns `part` of a ribbon, where they stand.
    fn block<'a>(&self, rails: &Rails, r: &Ribbon, part: std::ops::Range<usize>) -> Svgr<'a> {
        let each: Vec<Svgr<'a>> = part
            .map(|j| {
                let x = rails.column(r.down + j) + rails.col / 2.0;
                let w = self.tower(r, j);
                let h = w.len();
                let tiles: Vec<Svgr<'a>> = w.iter().enumerate().map(|(i, &b)| rails.stand(x, (h - 1 - i) as f32, b)).collect();
                let plate = (r.up < self.m).then(|| rails.plate(x, h as f32));
                fframes::svgr!(<g>{tiles}{plate}</g>)
            })
            .collect();
        fframes::svgr!(<g>{each}</g>)
    }

    /// Upper cells of a range of columns, with their row numbers, and the rail under them.
    pub fn heads<'a>(&self, rails: &Rails, columns: std::ops::Range<usize>) -> Svgr<'a> {
        let w = rails.tile_w();
        let each: Vec<Svgr<'a>> = columns
            .map(|i| {
                let x = rails.column(i) + rails.col / 2.0;
                if i < self.m {
                    self.dock(rails, i, x)
                } else {
                    let r = i - self.m;
                    let kept = self.is_kept(r);
                    fframes::svgr!(<g>
                        {rails.number(x, r, kept)}
                        {rails.socket(x, self.first[r], kept)}
                        <rect x={x - w / 2.0} y={rails.floor + 2.0} width={w} height="2" fill={INK} opacity="0.55" />
                    </g>)
                }
            })
            .collect();
        fframes::svgr!(<g>{each}</g>)
    }

    /// A dock column's two ends: the kept row that starts above, and a gold place to arrive below.
    fn dock<'a>(&self, rails: &Rails, k: usize, x: f32) -> Svgr<'a> {
        // While the dock opens, its places are as wide as there is room
        let (w, h) = (rails.tile_w().min(rails.open * rails.col - 2.0).max(0.5), rails.head);
        fframes::svgr!(<g opacity={linear(rails.open, 0.04, 0.2)}>
            <rect x={x - w / 2.0} y={rails.top - h / 2.0} width={w} height={h} fill={GOLD} />
            <g opacity={linear(rails.open, 0.86, 1.0)}>
                {mono(x, rails.top + 10.0, 28.0, true, INK, Anchor::Middle, self.kept[k].to_string())}
            </g>
            <rect x={x - w / 2.0} y={rails.floor + 1.0} width={w} height="7" fill={GOLD} />
        </g>)
    }

    /// How present a row's stop is in the text during join `k`: a removable row's stop goes with it.
    pub fn stop(&self, k: usize, now: Moment, row: usize) -> f32 {
        let column = self.m + row;
        if column >= self.states[k].size {
            0.0
        } else if self.states.get(k + 1).is_some_and(|next| column >= next.size) {
            1.0 - now.closed()
        } else {
            1.0
        }
    }

    /// Whether join `k` is about to take this row away: its stop is marked in the text.
    pub fn marked(&self, k: usize, now: Moment, row: usize) -> f32 {
        let column = self.m + row;
        let next = self.states.get(k + 1).map_or(0, |s| s.size);
        if column < self.states[k].size && column >= next { now.focus } else { 0.0 }
    }

    /// Stops that are left in the text at a moment of join `k`.
    pub fn stops(&self, k: usize, now: Moment) -> usize {
        (0..self.n).filter(|&r| self.is_kept(r) || self.stop(k, now, r) > 0.5).count()
    }
}
