//! One bar cut into its parts, to scale. The only kind of chart most scenes need.

use super::look::PAPER;
use fframes::Svgr;

#[derive(Debug, Clone, Copy)]
pub struct Part<'p> {
    pub share: f32,
    pub fill: &'p str,
}

#[derive(Debug, Clone, Copy)]
pub struct Bar {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Bar {
    /// Left and right edge of part `i`, as shares of the whole.
    pub fn span(&self, parts: &[Part], i: usize) -> (f32, f32) {
        let total: f32 = parts.iter().map(|p| p.share).sum();
        let before: f32 = parts[..i].iter().map(|p| p.share).sum();
        (self.x + self.width * before / total, self.x + self.width * (before + parts[i].share) / total)
    }

    pub fn mid(&self, parts: &[Part], i: usize) -> f32 {
        let (a, b) = self.span(parts, i);
        (a + b) / 2.0
    }

    /// The parts from the left, as far as `shown` of the whole width.
    pub fn draw<'a>(&self, parts: &[Part<'a>], shown: f32) -> Svgr<'a> {
        let end = self.x + self.width * shown.clamp(0.0, 1.0);
        let each: Vec<Svgr<'a>> = parts
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let (a, b) = self.span(parts, i);
                let w = b.min(end) - a;
                (w > 0.3).then(|| {
                    fframes::svgr!(<rect x={a} y={self.y} width={w} height={self.height} fill={p.fill} stroke={PAPER} stroke-width="2" />)
                })
            })
            .collect();
        fframes::svgr!(<g>{each}</g>)
    }
}
