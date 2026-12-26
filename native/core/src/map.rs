//! Plans seen from a corner: the kitchen as it was built (packages/shared/src/layout.ts), and a shop drawn from its order. Boxes with a place and a size; how they are
//! drawn is the painter's.
use serde::{Deserialize, Serialize};

/// A block of a plan as the server keeps it. `x`, `y`: its corner after turning; `w`, `d`: its size before.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Block { pub id: String, pub kind: String, pub x: f64, pub y: f64, pub z: f64, pub w: f64, pub d: f64, pub h: f64, pub rot: i64, pub label: String, pub color: String, pub place: Option<String> }
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout { pub blocks: Vec<Block> }
impl Block {
    pub fn wall(&self) -> bool { self.kind == "wall" }
    /// What is kept in it goes by this name; a block without one only stands there.
    pub fn place(&self) -> Option<&str> { if self.wall() { return None; } self.place.as_deref().map(str::trim).filter(|p| !p.is_empty()).or(Some(self.label.trim())).filter(|p| !p.is_empty()) }
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Solid { pub x: f64, pub y: f64, pub z: f64, pub w: f64, pub d: f64, pub h: f64 }
/// Where a block stands, seen after walking `turn` quarters round a floor of `size` cells.
pub fn solid(b: &Block, turn: usize, size: f64) -> Solid {
    let (mut w, mut d) = if b.rot.rem_euclid(180) == 90 { (b.d, b.w) } else { (b.w, b.d) }; let (mut x, mut y) = (b.x, b.y);
    for _ in 0..turn % 4 { (x, y, w, d) = (size - y - d, x, d, w); }
    Solid { x, y, z: b.z, w, d, h: b.h }
}
/// The order to draw them in, so that what is in front covers what is behind.
pub fn back_to_front(s: &[Solid]) -> Vec<usize> {
    let e = 1e-9; let hides = |a: &Solid, b: &Solid| a.x >= b.x + b.w - e || a.y >= b.y + b.d - e || a.z >= b.z + b.h - e; // a cannot be behind b
    let mut left: Vec<usize> = (0..s.len()).collect(); left.sort_by(|a, b| (s[*a].x + s[*a].y + s[*a].z).total_cmp(&(s[*b].x + s[*b].y + s[*b].z)).then(a.cmp(b))); let mut out = vec![];
    while !left.is_empty() { let i = left.iter().position(|a| left.iter().all(|b| a == b || hides(&s[*b], &s[*a]))).unwrap_or(0); out.push(left.remove(i)); } // none is free: they reach into each other, and the furthest goes first
    out
}
/// Where the parts of a shop stand: two rows of shelves, up one side and down the other, the first by the door in front.
pub fn aisles(n: usize) -> Vec<Solid> { let rows = n.div_ceil(2); (0..n).map(|i| { let row = i / 2; let right = if row % 2 == 1 { 1 - i % 2 } else { i % 2 }; Solid { x: right as f64 * 5.0, y: (rows - 1 - row) as f64 * 3.0, z: 0.0, w: 3.9, d: 1.35, h: 1.0 } }).collect() }
#[cfg(test)]
mod tests {
    use super::*;
    fn b(x: f64, y: f64, z: f64, w: f64, d: f64, h: f64) -> Solid { Solid { x, y, z, w, d, h } }
    #[test] fn turning_four_times_is_not_turning() { let k = Block { x: 3.0, y: 5.0, w: 4.0, d: 1.0, h: 2.0, rot: 90, ..Block::default() }; let s = solid(&k, 0, 24.0); assert_eq!((s.w, s.d), (1.0, 4.0)); assert_eq!(solid(&k, 4, 24.0), s); let t = solid(&k, 1, 24.0); assert_eq!((t.x, t.y, t.w, t.d), (15.0, 3.0, 4.0, 1.0)); }
    #[test] fn what_is_in_front_comes_last() {
        assert_eq!(back_to_front(&[b(2.0, 0.0, 0.0, 2.0, 2.0, 2.0), b(0.0, 0.0, 0.0, 2.0, 2.0, 9.0)]), [1, 0]); assert_eq!(back_to_front(&[b(0.0, 0.0, 2.0, 2.0, 2.0, 1.0), b(0.0, 0.0, 0.0, 2.0, 2.0, 2.0)]), [1, 0], "what stands on it");
        assert_eq!(back_to_front(&[b(0.0, 4.0, 0.0, 9.0, 1.0, 1.0), b(8.0, 0.0, 0.0, 1.0, 4.0, 1.0)]), [1, 0], "a long bench in front of a cupboard at its far end"); assert_eq!(back_to_front(&[b(0.0, 0.0, 0.0, 3.0, 3.0, 3.0), b(1.0, 1.0, 1.0, 1.0, 1.0, 1.0)]).len(), 2);
    }
    #[test] fn shelves_do_not_touch() { let a = aisles(9); for (i, x) in a.iter().enumerate() { for y in &a[i + 1..] { assert!(x.x + x.w <= y.x || y.x + y.w <= x.x || x.y + x.d <= y.y || y.y + y.d <= x.y); } } assert!(a[0].y > a[8].y); }
}
