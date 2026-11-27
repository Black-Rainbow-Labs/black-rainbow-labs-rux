//! Where each shadow sprite goes in the shared pages it is packed into (`task-2960`).
//!
//! [`super::compose`] used to give every shadow sprite its own texture. `egui` merges two meshes into one draw
//! call only when they use the same texture and the same clip, so a layer of raised keys and cards, where every
//! shadow alternates with the fill it is under, was a draw call for every shadow and every fill. Chordical's
//! sheet music editor drew 154 of them a frame against the viewer's 40, and the iPad7,1's GPU took 8.7 to 8.9 ms
//! a frame where 120 Hz allows 8.33.
//!
//! So sprites are packed into pages of [`PAGE`] pixels square, and every page has a square of white at its top
//! left corner, so a fill in the same layer can sample the page instead of `egui`'s font texture. A layer whose
//! sprites fit on one page is then one texture from its first item to its last, and one draw call.
//!
//! This file is the packing arithmetic and nothing else, so its tests need no context and no textures.
//!
//! - **Shelves.** A page is filled in rows from the top. A sprite goes on the lowest row it fits that is no
//!   more than twice its height, or starts a row of its own height.
//! - **Every sprite is padded** by [`PAD`] pixels, which the caller fills with copies of the sprite's own edge
//!   pixels. A texture of its own was sampled with clamp to edge, and the copies give the same colour when the
//!   linear filter reaches past the picture's edge, so a neighbour's pixels never bleed in.
//! - **A slot let go is reused** by the next sprite it holds, and a page with nothing left on it starts again
//!   from the top.

use egui::Pos2;

/// The width and height of a page, in pixels. 4 MB of texture, which holds about thirty of the editor's shadow
/// sprites at the iPad's scale of 2.
pub const PAGE: u32 = 1024;

/// The pixels of copied edge round every sprite in a page.
pub const PAD: u32 = 2;

/// The side of the white square at the top left of every page.
pub const WHITE: u32 = 4;

/// The texture coordinate of the middle of a page's white square, where every texel the linear filter reads is
/// white.
pub const WHITE_AT: Pos2 = Pos2::new(WHITE as f32 / 2.0 / PAGE as f32, WHITE as f32 / 2.0 / PAGE as f32);

/// A rectangle of a page, in pixels from its top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slot {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// One row of a page: where it starts, how tall it is, and how much of its width is taken.
#[derive(Debug, Clone, Copy)]
struct Shelf {
    y: u32,
    height: u32,
    used: u32,
}

/// Which parts of one page are taken.
#[derive(Debug, Clone)]
pub struct Packer {
    shelves: Vec<Shelf>,
    free: Vec<Slot>,
    /// The top of the space below the last row.
    bottom: u32,
    /// How many slots are taken.
    live: usize,
}

impl Default for Packer {
    fn default() -> Self {
        Self::new()
    }
}

impl Packer {
    /// An empty page, with its white square kept out of every row.
    pub fn new() -> Self {
        Self { shelves: Vec::new(), free: Vec::new(), bottom: WHITE, live: 0 }
    }

    /// Whether a sprite of `width` by `height`, padding included, can ever go on a page.
    pub fn fits(width: u32, height: u32) -> bool {
        width <= PAGE && height <= PAGE - WHITE
    }

    /// Whether nothing is on the page.
    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    /// Take a slot of at least `width` by `height`, or answer `None` when the page has no room for it.
    ///
    /// @param width - the sprite's width with its padding
    /// @param height - its height with its padding
    pub fn place(&mut self, width: u32, height: u32) -> Option<Slot> {
        let slot = self.reuse(width, height).or_else(|| self.on_a_shelf(width, height))?;
        self.live += 1;
        Some(slot)
    }

    /// Give a slot back. The page starts again from the top once nothing is on it.
    ///
    /// @param slot - a slot this page answered from `place`
    pub fn release(&mut self, slot: Slot) {
        self.live = self.live.saturating_sub(1);
        match self.live {
            0 => *self = Self::new(),
            _ => self.free.push(slot),
        }
    }

    /// The smallest slot let go that holds `width` by `height`, taken off the free list.
    fn reuse(&mut self, width: u32, height: u32) -> Option<Slot> {
        let best = self
            .free
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.width >= width && slot.height >= height)
            .min_by_key(|(_, slot)| slot.width * slot.height)
            .map(|(index, _)| index)?;
        Some(self.free.swap_remove(best))
    }

    /// Room at the end of the lowest row that is tall enough and no more than twice as tall, or a new row.
    fn on_a_shelf(&mut self, width: u32, height: u32) -> Option<Slot> {
        let shelf = self
            .shelves
            .iter_mut()
            .filter(|shelf| shelf.height >= height && shelf.height <= height * 2 && PAGE - shelf.used >= width)
            .min_by_key(|shelf| shelf.height);
        if let Some(shelf) = shelf {
            let slot = Slot { x: shelf.used, y: shelf.y, width, height: shelf.height };
            shelf.used += width;
            return Some(slot);
        }
        if width > PAGE || self.bottom + height > PAGE {
            return None;
        }
        let slot = Slot { x: 0, y: self.bottom, width, height };
        self.shelves.push(Shelf { y: self.bottom, height, used: width });
        self.bottom += height;
        Some(slot)
    }
}

/// A sprite's pixels with [`PAD`] pixels of its own edge copied round it, row by row.
///
/// @param pixels - the sprite, `size[0]` pixels a row
/// @param size - its width and height
pub fn extrude<T: Copy>(pixels: &[T], size: [u32; 2]) -> Vec<T> {
    let [width, height] = size.map(|side| side as i64);
    let pad = i64::from(PAD);
    let mut out = Vec::with_capacity(((width + 2 * pad) * (height + 2 * pad)) as usize);
    for y in -pad..height + pad {
        let row = y.clamp(0, height - 1);
        for x in -pad..width + pad {
            out.push(pixels[(row * width + x.clamp(0, width - 1)) as usize]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No two slots a page answers overlap, none covers the white square, and every one is on the page.
    #[test]
    fn slots_on_a_page_never_overlap() {
        let mut packer = Packer::new();
        let mut slots = Vec::new();
        let sizes = [(180, 180), (96, 40), (300, 120), (24, 24), (180, 180), (60, 200)];
        for (width, height) in sizes.iter().cycle().take(200) {
            match packer.place(*width, *height) {
                Some(slot) => slots.push(slot),
                None => break,
            }
        }
        assert!(slots.len() > 20, "a page holds many sprites, held {}", slots.len());
        let overlap = |a: &Slot, b: &Slot| {
            a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
        };
        let white = Slot { x: 0, y: 0, width: WHITE, height: WHITE };
        for (index, slot) in slots.iter().enumerate() {
            assert!(slot.x + slot.width <= PAGE && slot.y + slot.height <= PAGE, "{slot:?}");
            assert!(!overlap(slot, &white), "{slot:?} covers the white square");
            for other in &slots[index + 1..] {
                assert!(!overlap(slot, other), "{slot:?} and {other:?}");
            }
        }
    }

    /// A slot let go is the one the next sprite of its size takes, and an empty page starts again at the top.
    #[test]
    fn a_slot_let_go_is_used_again() {
        let mut packer = Packer::new();
        let first = packer.place(100, 100).expect("room");
        let second = packer.place(100, 100).expect("room");
        packer.release(first);
        assert_eq!(packer.place(90, 90), Some(first));
        packer.release(first);
        packer.release(second);
        assert!(packer.is_empty());
        assert_eq!(packer.place(50, 50), Some(Slot { x: 0, y: WHITE, width: 50, height: 50 }));
    }

    /// A full page answers `None`, and a sprite larger than a page is never placed.
    #[test]
    fn a_full_page_has_no_room() {
        let mut packer = Packer::new();
        while packer.place(500, 500).is_some() {}
        assert_eq!(packer.place(500, 500), None);
        assert!(!Packer::fits(PAGE + 1, 10));
        assert!(Packer::fits(PAGE, PAGE - WHITE));
    }

    /// The padding is the sprite's own edge, so a linear filter reading past the edge reads the edge.
    #[test]
    fn the_padding_copies_the_edge() {
        let out = extrude(&[1, 2, 3, 4], [2, 2]);
        let side = 2 + 2 * PAD as usize;
        assert_eq!(out.len(), side * side);
        assert_eq!(out[0], 1);
        assert_eq!(out[side - 1], 2);
        assert_eq!(out[side * (side - 1)], 3);
        assert_eq!(out[side * side - 1], 4);
        assert_eq!(out[PAD as usize * side + PAD as usize], 1);
    }
}
