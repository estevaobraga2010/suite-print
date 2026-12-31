//! Surfaces of the interface: flat colours with rounded corners, most of them a
//! little white over whatever is behind. The fluted glass of the home screen is
//! part of the scene (`scene.rs`), not of this file.
use super::*;

/// What a surface is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Glass {
    /// Cards over the window: menus, dialogs, messages.
    Sheet,
    /// Controls that stand on a sheet.
    Raised,
    /// A recess: fields and choices.
    Well,
    /// A filled button of one colour.
    Fill(u32),
}
impl Glass {
    /// Colour and edge, with their opacity.
    fn face(self) -> (u32, u32) {
        match self {
            Glass::Sheet => (0xff00_0000 | PANEL, EDGE),
            Glass::Raised => (0x1cff_ffff, 0),
            Glass::Well => (0xa60b_0203, 0),
            Glass::Fill(c) => (0xff00_0000 | c, 0),
        }
    }
}
/// The same colour with only `t` of its opacity.
pub(super) fn faded(argb: u32, t: f32) -> u32 {
    let a = ((argb >> 24) as f32 * t.clamp(0., 1.)).round() as u32;
    a << 24 | argb & 0xff_ffff
}
impl Ui {
    /// A surface at `r` (device pixels) with logical corner `radius`.
    pub(super) unsafe fn glass_at(&self, r: R, radius: i32, glass: Glass, alpha: f32) {
        let (face, edge) = glass.face();
        round_argb(self.dc, r, self.u(radius), faded(face, alpha), faded(edge, alpha));
    }
    /// White over a face, for the mouse; `strength` from 0 to 1.
    pub(super) unsafe fn brighten(&self, r: R, radius: i32, strength: f32) {
        round_argb(self.dc, r, self.u(radius), faded(0x17ff_ffff, strength), 0);
    }
    /// An outline `px` device pixels wide, drawn inwards.
    pub(super) unsafe fn outline(&self, r: R, radius: i32, argb: u32, px: i32) {
        for i in 0..px {
            let r = R(r.0 + i, r.1 + i, r.2 - i * 2, r.3 - i * 2);
            round_argb(self.dc, r, self.u(radius) - i, 0, argb);
        }
    }
}
