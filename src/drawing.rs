//! What is only to be looked at: how full something is, the icon of an empty page and how the taskbar
//! will be. Each one is a small window of its own, which the page places like any other control.

use crate::native::{
    DefWindowProcW, Rect, Window, color, draw_at_once, fill, icon_font_text, on_paint,
    set_text_color, system_color,
};
use crate::shape::{Colors, mix, rounded};
use crate::window::card_color;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

pub const CLASS: &str = "WindrostSettingsDrawing";

/// Where to draw, in pixels.
pub struct Canvas {
    pub context: usize,
    pub area: Rect,
    pub dpi: u32,
    /// What it is on.
    pub behind: u32,
    /// The window of the settings.
    pub window: Window,
}

impl Canvas {
    pub fn scaled(&self, pixels: i32) -> i32 {
        pixels * self.dpi as i32 / 96
    }
}

pub type Draw = Rc<dyn Fn(&Canvas)>;

thread_local! {
    /// What each window draws, by its number.
    static ALL: RefCell<HashMap<usize, Draw>> = RefCell::default();
}

pub fn new(parent: Window, draw: Draw) -> Window {
    Window::register(CLASS, procedure);
    let window = parent.control(CLASS, "", 0, 0);
    ALL.with(|all| all.borrow_mut().insert(window.0, draw));
    window
}

unsafe extern "system" fn procedure(window: usize, message: u32, w: usize, l: isize) -> isize {
    const PAINT: u32 = 0x0F;
    const ERASE: u32 = 0x14;
    const LAST: u32 = 0x82;
    match message {
        PAINT => {
            let draw = ALL.with(|all| all.borrow().get(&window).cloned());
            let window = Window(window);
            on_paint(window, |context| {
                let area = window.client();
                draw_at_once(context, area, |context| {
                    let canvas = Canvas {
                        context,
                        area,
                        dpi: window.dpi(),
                        behind: card_color(),
                        window: window.parent(),
                    };
                    fill(context, area, canvas.behind);
                    if let Some(draw) = &draw {
                        draw(&canvas);
                    }
                });
            });
            0
        }
        // It is drawn whole.
        ERASE => 1,
        _ => {
            if message == LAST {
                ALL.with(|all| all.borrow_mut().remove(&window));
            }
            // SAFETY: it is what has been received.
            unsafe { DefWindowProcW(window, message, w, l) }
        }
    }
}

/// An icon in the middle, in the color of the explanations.
pub fn icon(drawing: char) -> Draw {
    Rc::new(move |canvas| {
        let text = system_color(color::WINDOW_TEXT);
        set_text_color(canvas.context, mix(canvas.behind, text, 0.6));
        let height = canvas.area.bottom - canvas.area.top;
        icon_font_text(canvas.context, drawing, height, canvas.area);
    })
}

/// How much of something is used, in thousandths.
fn share(used: u64, total: u64) -> i32 {
    let share = u128::from(used) * 1000 / u128::from(total.max(1));
    share.min(1000) as i32
}

/// A text and, below it, a bar with how much is used.
pub struct Usage {
    pub text: Window,
    pub bar: Window,
    pub share: Rc<Cell<i32>>,
}

impl Usage {
    pub fn show(&self, text: &str, used: u64, total: u64) {
        if self.text.text() != text {
            self.text.set_text(text);
        }
        let share = share(used, total);
        if self.share.replace(share) != share {
            self.bar.repaint();
        }
    }
}

pub fn bar(share: Rc<Cell<i32>>) -> Draw {
    Rc::new(move |canvas| {
        /// From here on it is about to run out.
        const NEARLY_FULL: i32 = 900;
        const RED: u32 = 0x1C_2BC4;
        let text = system_color(color::WINDOW_TEXT);
        let area = canvas.area;
        let radius = (area.bottom - area.top) / 2;
        let track = mix(canvas.behind, text, 0.18);
        let whole = Colors {
            inside: track,
            line: track,
            behind: canvas.behind,
        };
        rounded(canvas.context, area, radius, 1, whole);
        let share = share.get();
        if share == 0 {
            return;
        }
        let used = match share >= NEARLY_FULL {
            true => RED,
            false => system_color(color::HIGHLIGHT),
        };
        // However little it is, it is seen.
        let width = ((area.right - area.left) * share / 1000).max(2 * radius);
        let filled = Rect {
            right: area.left + width,
            ..area
        };
        let colors = Colors {
            inside: used,
            line: used,
            behind: canvas.behind,
        };
        rounded(canvas.context, filled, radius, 1, colors);
    })
}

#[cfg(test)]
mod tests {
    use super::share;

    #[test]
    fn shares() {
        assert_eq!(share(0, 0), 0);
        assert_eq!(share(1, 4), 250);
        assert_eq!(share(9, 4), 1000);
        assert_eq!(share(u64::MAX, u64::MAX), 1000);
    }
}
