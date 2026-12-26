//! The move-to-front list: stored numbers become the last column again.

use crate::kit::act::Act;
use crate::kit::look::{Anchor, INK, INK2, MONO, RED, SERIF, rich, serif};
use crate::kit::rails::tile;
use crate::kit::stage::World;
use crate::kit::time::{ease, lerp, window};
use fframes::Svgr;
use std::sync::Arc;

#[derive(Debug)]
pub struct Front(pub Arc<World>);

/// One stored thing: a place in the list, or how many more of the letter at its front.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stored {
    Place(usize),
    More(usize),
}

/// The first two take their time: the number is looked at, the letter is written, and it moves to the front.
const FIRST: [f32; 2] = [1.0, 6.0];
const LONG: f32 = 4.4;
/// The others follow at one pace.
const REST: f32 = 11.0;
const SHORT: f32 = 1.05;

/// Before the numbers are read, at times below 0: the list is outlined, a used letter would go to its front, and the
/// numbers are what the decoder has.
const LIST_RING: (f32, f32) = (-4.0, -2.6);
const TO_FRONT: (f32, f32) = (-2.4, -0.7);
const GIVEN: (f32, f32) = (-0.5, 0.95);
/// The place that the dashed way starts from.
const USED: f32 = 4.0;

const SIDE: f32 = 104.0;
const STEP: f32 = 150.0;
const LIST: f32 = 470.0;

impl Front {
    fn stored(&self) -> Vec<(Stored, usize)> {
        let mut all: Vec<(Stored, usize)> = Vec::new();
        for s in self.0.trace.mini.symbols.iter().filter(|s| s.rows > 0) {
            match (s.name.as_str(), all.last_mut()) {
                ("A" | "B", Some((Stored::More(k), _))) => *k += s.rows,
                ("A" | "B", _) => all.push((Stored::More(s.rows), s.row)),
                (rank, _) => all.push((Stored::Place(rank.parse().expect("a place in the list")), s.row)),
            }
        }
        all
    }

    fn start(k: usize) -> f32 {
        FIRST.get(k).copied().unwrap_or(REST + (k as f32 - 2.0) * SHORT)
    }

    fn lasts(k: usize) -> f32 {
        if k < FIRST.len() { LONG } else { SHORT }
    }
}

impl Act for Front {
    const NAME: &'static str = "Front";

    fn seconds(&self) -> f32 {
        Self::start(self.stored().len()) + 1.0
    }

    fn draw<'a>(&'a self, t: f32) -> Svgr<'a> {
        let (m, r) = (&self.0.trace.mini, &self.0.stage.plain);
        let stored = self.stored();
        let col = 1736.0 / stored.len() as f32;
        let mut list = m.alphabet.clone();
        let left = 960.0 - STEP * (list.len() - 1) as f32 / 2.0;
        let at = |place: f32| left + place * STEP;
        let (mut numbers, mut column): (Vec<Svgr<'a>>, Vec<Svgr<'a>>) = (Vec::new(), Vec::new());
        // Where each letter of the list stands, sideways and down; settled moves first
        let mut lying: Vec<(u8, f32, f32)> = list.iter().enumerate().map(|(i, &b)| (b, at(i as f32), LIST)).collect();
        let mut ring = Svgr::empty();
        for (k, &(what, row)) in stored.iter().enumerate() {
            let (a, long) = (Self::start(k), Self::lasts(k));
            let on = window(t, a, a + long, 0.2);
            let x = 92.0 + (k as f32 + 0.5) * col;
            let (word, value) = match what {
                Stored::Place(p) => ("place", p.to_string()),
                Stored::More(n) => ("more", n.to_string()),
            };
            let ink = if t >= a { INK } else { INK2 };
            numbers.push(fframes::svgr!(<g>
                <text x={x} y="196" font-family={MONO} font-size="42" font-weight="700" fill={ink} text-anchor="middle">{value}</text>
                {serif(x, 238.0, 29.0, INK2, Anchor::Middle, word)}
                <rect x={x - col / 2.0 + 5.0} y="148" width={col - 10.0} height="104" rx="8" fill="none" stroke={RED} stroke-width="4.5" opacity={on} />
            </g>));
            if t < a {
                continue;
            }
            let part = |from: f32, to: f32| ease(t, a + long * from, a + long * to);
            let place = if let Stored::Place(p) = what { p } else { 0 };
            let byte = list[place];
            let rows = if let Stored::More(n) = what { n } else { 1 };
            for i in 0..rows {
                let late = 0.12 * i as f32 / rows as f32;
                let p = part(0.26 + late, 0.52 + late);
                if p > 0.0 {
                    let q = row + i;
                    let to = (r.row(q) + r.col / 2.0, r.floor - r.tile / 2.0);
                    let small = |from: f32, to: f32| lerp(from, to, p);
                    column.push(tile(
                        lerp(at(place as f32), to.0, p),
                        lerp(LIST, to.1, p),
                        small(SIDE, r.tile_w()),
                        small(SIDE, r.tile - 2.0),
                        small(60.0, r.letter()),
                        byte,
                    ));
                }
            }
            if on > 0.0 {
                let gone = if place > 0 { part(0.56, 0.6) } else { 0.0 };
                ring = fframes::svgr!(<rect x={at(place as f32) - SIDE / 2.0 - 7.0} y={LIST - SIDE / 2.0 - 7.0} width={SIDE + 14.0}
                    height={SIDE + 14.0} rx="9" fill="none" stroke={RED} stroke-width="5" opacity={on * part(0.04, 0.16) * (1.0 - gone)} />);
            }
            let p = part(0.6, 0.94);
            lying = list
                .iter()
                .enumerate()
                .map(|(i, &b)| {
                    let to = if i == place {
                        0
                    } else if i < place {
                        i + 1
                    } else {
                        i
                    };
                    // The letter goes round below the others
                    let dip = if i == place && place > 0 { 128.0 * (std::f32::consts::PI * p).sin() } else { 0.0 };
                    (b, lerp(at(i as f32), at(to as f32), p), LIST + dip)
                })
                .collect();
            let b = list.remove(place);
            list.insert(0, b);
        }
        let places: Vec<Svgr<'a>> = (0..lying.len())
            .map(|i| {
                fframes::svgr!(<text x={at(i as f32)} y={LIST - 76.0} font-family={MONO} font-size="34" font-weight="500" fill={INK2}
                text-anchor="middle">{i.to_string()}</text>)
            })
            .collect();
        let tiles: Vec<Svgr<'a>> = lying.into_iter().map(|(b, x, y)| tile(x, y, SIDE, SIDE, 60.0, b)).collect();
        let (x0, x1) = (r.row(0), r.row(m.n));
        let foot = LIST + SIDE / 2.0 + 12.0;
        let way = |q: f32| (lerp(at(USED), at(0.0), q), foot + 78.0 * (std::f32::consts::PI * q).sin());
        let gone = ease(t, TO_FRONT.0, TO_FRONT.0 + 1.1);
        let dots: Vec<Svgr<'a>> = (0..=40)
            .map(|i| i as f32 / 40.0)
            .filter(|&q| q <= gone && gone > 0.0)
            .map(|q| {
                let (x, y) = way(q);
                fframes::svgr!(<circle cx={x} cy={y} r="4" fill={RED} />)
            })
            .collect();
        let (hx, hy) = (at(0.0), foot);
        let to_front = fframes::svgr!(<g opacity={window(t, TO_FRONT.0, TO_FRONT.1, 0.2)}>
            <rect x={at(USED) - SIDE / 2.0 - 7.0} y={LIST - SIDE / 2.0 - 7.0} width={SIDE + 14.0} height={SIDE + 14.0} rx="9"
                fill="none" stroke={RED} stroke-width="5" />
            {dots}
            <path d={format!("M{:.1} {:.1}L{hx:.1} {:.1}L{:.1} {:.1}Z", hx - 13.0, hy + 20.0, hy - 4.0, hx + 13.0, hy + 20.0)} fill={RED}
                opacity={ease(gone, 0.9, 1.0)} />
            {rich(way(0.5).0, way(0.5).1 + 50.0, 36.0, Anchor::Middle, "a letter that is used goes to the front")}
        </g>);
        fframes::svgr!(<g>
            <text x="92" y="118" font-family={SERIF} font-size="38" font-weight="600" fill={INK}>{"what bzip2 stores"}</text>
            {numbers}
            {rich(left - SIDE / 2.0, LIST - 130.0, 38.0, Anchor::Start, "move-to-front list")}
            {places}{tiles}{ring}{to_front}
            <rect x={left - SIDE / 2.0 - 16.0} y={LIST - 112.0} width={at((m.alphabet.len() - 1) as f32) - left + SIDE + 32.0} height={SIDE / 2.0 + 128.0}
                rx="12" fill="none" stroke={RED} stroke-width="4.5" opacity={window(t, LIST_RING.0, LIST_RING.1, 0.3)} />
            <rect x="84" y="140" width="1752" height="118" rx="12" fill="none" stroke={RED} stroke-width="4.5"
                opacity={window(t, GIVEN.0, GIVEN.1, 0.3)} />
            {rich(92.0, r.floor - 82.0, 38.0, Anchor::Start, "the last column")}
            <rect x={x0} y={r.floor + 2.0} width={x1 - x0} height="2.5" fill={INK2} />
            {column}
        </g>)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::trace::Trace;

    /// Read the way the picture reads them, the stored numbers give the last column.
    #[test]
    fn the_numbers_give_the_last_column() {
        let scene = Front(World::new(Trace::load()));
        let m = &scene.0.trace.mini;
        let (mut list, mut out) = (m.alphabet.clone(), Vec::new());
        for (what, row) in scene.stored() {
            assert_eq!(row, out.len());
            match what {
                Stored::Place(p) => {
                    let b = list.remove(p);
                    list.insert(0, b);
                    out.push(b);
                }
                Stored::More(n) => out.extend(vec![list[0]; n]),
            }
        }
        assert_eq!(out, m.last);
        assert_eq!(&scene.stored()[..3], &[(Stored::Place(2), 0), (Stored::Place(3), 1), (Stored::More(1), 2)]);
    }
}
