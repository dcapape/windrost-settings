//! What is drawn with soft edges: the cards of the pages and the switches.

use crate::native::{Rect, draw_pixels, fill, system_color};
use crate::native::{Window, color, draw_text, focus_mark, set_text_color};
use crate::window::cb;

/// The colors of a shape, as `0xBBGGRR`.
#[derive(Clone, Copy)]
pub struct Colors {
    pub inside: u32,
    pub line: u32,
    /// What it is on.
    pub behind: u32,
}

/// A color between two, from 0, which is the first one, to 1.
pub fn mix(one: u32, other: u32, how_much: f32) -> u32 {
    let part = |shift: u32| {
        let (one, other) = ((one >> shift & 0xFF) as f32, (other >> shift & 0xFF) as f32);
        ((one + (other - one) * how_much).round() as u32) << shift
    };
    part(0) | part(8) | part(16)
}

/// The color of a pixel of the first corner of a shape, whose circle has its center in
/// `radius`, `radius`.
fn corner(x: i32, y: i32, radius: i32, thickness: i32, colors: Colors) -> u32 {
    let far = |at: i32| radius as f32 - at as f32 - 0.5;
    let distance = far(x).hypot(far(y));
    // How much of the pixel is inside a circle.
    let covered = |radius: i32| (radius as f32 - distance + 0.5).clamp(0.0, 1.0);
    let outside = mix(colors.behind, colors.line, covered(radius));
    mix(outside, colors.inside, covered(radius - thickness))
}

/// A rectangle with round corners and a line around it.
pub fn rounded(context: usize, area: Rect, radius: i32, thickness: i32, colors: Colors) {
    let (width, height) = (area.right - area.left, area.bottom - area.top);
    let radius = radius.min(width / 2).min(height / 2);
    if radius <= 0 {
        return;
    }
    fill(context, area, colors.line);
    let inside = Rect {
        left: area.left + thickness,
        top: area.top + thickness,
        right: area.right - thickness,
        bottom: area.bottom - thickness,
    };
    fill(context, inside, colors.inside);
    let swap = |color: u32| color >> 16 & 0xFF | color & 0xFF00 | (color & 0xFF) << 16;
    for (is_right, is_low) in [(false, false), (true, false), (false, true), (true, true)] {
        let mirrored = |at: i32, is_far: bool| if is_far { radius - 1 - at } else { at };
        let pixels: Vec<u32> = (0..radius * radius)
            .map(|at| {
                let x = mirrored(at % radius, is_right);
                let y = mirrored(at / radius, is_low);
                swap(corner(x, y, radius, thickness, colors))
            })
            .collect();
        let x = if is_right {
            area.right - radius
        } else {
            area.left
        };
        let y = if is_low {
            area.bottom - radius
        } else {
            area.top
        };
        draw_pixels(context, (x, y), (radius, radius), &pixels);
    }
}

/// Where a switch is and how it looks now.
pub struct Switch {
    pub context: usize,
    pub control: Window,
    pub area: Rect,
    pub font: usize,
    pub dpi: u32,
    pub behind: u32,
    pub is_enabled: bool,
    pub has_focus: bool,
}

impl Switch {
    /// A check box of the system, drawn as a switch: it is still one for the keyboard and for those
    /// who read the window aloud.
    pub fn draw(&self) {
        let scaled = |pixels: i32| pixels * self.dpi as i32 / 96;
        let (width, height) = (scaled(38), scaled(20));
        let Self { area, behind, .. } = *self;
        fill(self.context, area, behind);
        let top = (area.top + area.bottom - height) / 2;
        let track = Rect {
            left: area.left,
            top,
            right: area.left + width,
            bottom: top + height,
        };
        let is_on = self.control.send(cb::GET_CHECK, 0, 0) != 0;
        let text = system_color(color::WINDOW_TEXT);
        let soft = mix(behind, text, 0.6);
        let (inside, line, knob) = match (is_on, self.is_enabled) {
            (true, true) => {
                let accent = system_color(color::HIGHLIGHT);
                (accent, accent, system_color(color::HIGHLIGHT_TEXT))
            }
            (false, true) => (behind, soft, soft),
            (true, false) => {
                let gray = mix(behind, text, 0.25);
                (gray, gray, behind)
            }
            (false, false) => {
                let gray = mix(behind, text, 0.25);
                (behind, gray, gray)
            }
        };
        let colors = Colors {
            inside,
            line,
            behind,
        };
        rounded(self.context, track, height / 2, scaled(1).max(1), colors);
        let gap = scaled(4);
        let side = height - 2 * gap;
        let left = match is_on {
            true => track.right - gap - side,
            false => track.left + gap,
        };
        let circle = Rect {
            left,
            top: top + gap,
            right: left + side,
            bottom: top + gap + side,
        };
        let colors = Colors {
            inside: knob,
            line: knob,
            behind: inside,
        };
        rounded(self.context, circle, side / 2, 1, colors);
        let color = match self.is_enabled {
            true => text,
            false => system_color(color::GRAY_TEXT),
        };
        set_text_color(self.context, color);
        let name = Rect {
            left: track.right + scaled(10),
            ..area
        };
        let said = self.control.text();
        draw_text(self.context, self.font, &said, name, false);
        if self.has_focus {
            let around = Rect {
                left: name.left - scaled(4),
                top: top - scaled(2),
                right: area.right,
                bottom: track.bottom + scaled(2),
            };
            focus_mark(self.context, around);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_mixed() {
        assert_eq!(mix(0x00_0000, 0xFF_FFFF, 0.0), 0x00_0000);
        assert_eq!(mix(0x00_0000, 0xFF_FFFF, 1.0), 0xFF_FFFF);
        assert_eq!(mix(0x10_2030, 0x30_2010, 0.5), 0x20_2020);
    }

    #[test]
    fn corners_go_from_outside_to_inside() {
        let colors = Colors {
            inside: 1,
            line: 2,
            behind: 3,
        };
        assert_eq!(corner(0, 0, 10, 1, colors), colors.behind);
        assert_eq!(corner(9, 9, 10, 1, colors), colors.inside);
        assert_eq!(corner(9, 4, 10, 1, colors), colors.inside);
    }
}
