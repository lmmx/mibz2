//! What the pictures say: the lines of text in their trees.

use crate::Film;
use crate::kit::caption::plain;
use fframes::Svgr;
use std::collections::BTreeMap;

/// A scene's name, and every line on screen in it with the times of its first and last picture.
pub type Said = (&'static str, BTreeMap<String, (f32, f32)>);

/// Everything the film shows in words, captions included, read off one picture every `step` seconds. The times count from
/// the start of the chapter.
pub fn said(film: &Film, step: f32) -> Vec<Said> {
    let mut all: Vec<Said> = Vec::new();
    for c in film.chapters() {
        let cues = c.entry().cues;
        for i in 0..(c.seconds() / step).ceil() as usize {
            let t = i as f32 * step;
            let (scene, picture) = c.drawn(t);
            let caption = cues.iter().filter(|q| t >= q.from && t < q.to).map(|q| plain(q.text)).filter(|text| !text.is_empty());
            let k = all.iter().position(|(name, _)| *name == scene).unwrap_or_else(|| {
                all.push((scene, BTreeMap::new()));
                all.len() - 1
            });
            for line in lines(&picture).into_iter().chain(caption) {
                all[k].1.entry(line).or_insert((t, t)).1 = t;
            }
        }
    }
    all
}

/// Every line of text in `picture`, in drawing order. The parts of one line are joined.
pub fn lines(picture: &Svgr) -> Vec<String> {
    // The tree has no public walk, but prints its nodes in order
    let tree = picture.to_string();
    let (mut all, mut open) = (Vec::new(), None::<String>);
    let mut rest = tree.as_str();
    while let Some(at) = rest.find("kind: ") {
        rest = &rest[at + 6..];
        if let Some(name) = rest.strip_prefix("Element { tag_name: ") {
            if !name.starts_with("tspan }") {
                all.extend(open.take());
            }
            if name.starts_with("text }") {
                open = Some(String::new());
            }
        } else if let Some(text) = rest.strip_prefix("Text(").and_then(|t| t.split_once('"')).map(|(_, t)| t) {
            let (part, length) = literal(text);
            if let Some(line) = &mut open {
                line.push_str(&part);
            }
            rest = &text[length..];
        }
    }
    all.extend(open);
    all.iter().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).collect()
}

/// The string that starts here in quoted form, and where it ends.
fn literal(quoted: &str) -> (String, usize) {
    let mut out = String::new();
    let mut chars = quoted.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return (out, i),
            '\\' => match chars.next() {
                Some((_, 'u')) => {
                    let code: String = chars.by_ref().map(|(_, c)| c).skip(1).take_while(|&c| c != '}').collect();
                    out.extend(u32::from_str_radix(&code, 16).ok().and_then(char::from_u32));
                }
                Some((_, 'n')) => out.push('\n'),
                Some((_, other)) => out.push(other),
                None => break,
            },
            _ => out.push(c),
        }
    }
    (out, quoted.len())
}
