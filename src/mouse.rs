//! The page of the mouse: its speed and that of the touchpad, its buttons and its wheel.

use crate::native::{Window, find_in};
use crate::system;
use crate::window::{Builder, Slider, cb};
use std::ffi::c_void;
use std::ptr::null_mut;

const PRECISE: u16 = 280;
const BUTTON: u16 = 281;
/// The first of the buttons that open something of Windows.
const LINKS: u16 = 282;

const IN_WINDOWS: [(&str, &str); 2] = [
    ("Ratón", "ms-settings:mousetouchpad"),
    ("Panel táctil", "ms-settings:devices-touchpad"),
];

/// Those of Windows.
const SPEEDS: (i32, i32) = (1, 20);
/// How many lines each notch of the wheel moves. After the last one goes a whole page.
const MOST_LINES: i32 = 20;
const PAGE: u32 = u32::MAX;
/// The times of the double click go from `SHORTEST` in steps, in milliseconds.
const SHORTEST: i32 = 200;
const STEP: i32 = 50;
const STEPS: i32 = 14;

#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetDoubleClickTime() -> u32;
    fn GetSystemMetrics(what: i32) -> i32;
    fn SystemParametersInfoW(action: u32, value: u32, target: *mut c_void, flags: u32) -> i32;
}

mod action {
    pub const GET_ACCELERATION: u32 = 0x03;
    pub const SET_ACCELERATION: u32 = 0x04;
    pub const SET_DOUBLE_CLICK: u32 = 0x20;
    pub const SET_SWAPPED: u32 = 0x21;
    pub const GET_LINES: u32 = 0x68;
    pub const SET_LINES: u32 = 0x69;
    pub const GET_SPEED: u32 = 0x70;
    pub const SET_SPEED: u32 = 0x71;
}

fn read(action: u32) -> u32 {
    let mut number = 0u32;
    // SAFETY: these fill in a number.
    unsafe { SystemParametersInfoW(action, 0, (&raw mut number).cast(), 0) };
    number
}

/// It is kept, and the others are told.
fn set(action: u32, value: u32, target: *mut c_void) {
    const KEEP: u32 = 3;
    // SAFETY: whoever calls gives what that action expects.
    unsafe { SystemParametersInfoW(action, value, target, KEEP) };
}

/// The two distances from which it goes further, and whether it does.
fn acceleration() -> [i32; 3] {
    let mut all = [0; 3];
    // SAFETY: it fills in three numbers.
    unsafe {
        SystemParametersInfoW(action::GET_ACCELERATION, 0, all.as_mut_ptr().cast(), 0);
    }
    all
}

/// The speed of the touchpad, if there is one, after changing it if another one is given. Windows has it
/// in its own settings, and does not have this function.
fn touchpad(new: Option<i32>) -> Option<i32> {
    type Speed = unsafe extern "system" fn(u32) -> u32;
    let found = find_in("user32.dll", c"MiosTouchpadSpeed")?;
    // SAFETY: it is the type of that function.
    let speed =
        unsafe { std::mem::transmute::<*const c_void, Speed>(found)(new.unwrap_or(0) as u32) };
    (speed != 0).then_some(speed as i32)
}

fn lines_position(lines: u32) -> i32 {
    match lines {
        PAGE => MOST_LINES + 1,
        lines => lines.min(MOST_LINES as u32) as i32,
    }
}

fn write_lines(lines: u32) -> String {
    match lines {
        PAGE => "Una página".into(),
        0 => "Sin desplazamiento".into(),
        1 => "1 línea".into(),
        lines => format!("{lines} líneas"),
    }
}

fn double_click_position(time: i32) -> i32 {
    ((time - SHORTEST + STEP / 2) / STEP).clamp(0, STEPS)
}

pub struct Page {
    speed: Slider,
    precise: Window,
    touchpad: Option<Slider>,
    button: Window,
    lines: Slider,
    double_click: Slider,
}

impl Page {
    pub fn build(builder: &mut Builder) -> Self {
        let speed = builder.slider("Velocidad", SPEEDS);
        let precise = builder.check("", PRECISE);
        precise.set_text("Mejorar la precisión del puntero");
        let touchpad = touchpad(None).map(|_| builder.slider("Panel táctil", SPEEDS));
        let button = builder.choice("Botón principal", BUTTON);
        for name in ["Izquierdo", "Derecho"] {
            button.send_text(cb::ADD, name);
        }
        let lines = builder.slider("Rueda", (0, MOST_LINES + 1));
        let double_click = builder.slider("Doble clic", (0, STEPS));
        if !system::is_mi_os() {
            builder.heading("En la Configuración de Windows");
            let links = (LINKS..).zip(IN_WINDOWS);
            let links: Vec<(&str, u16)> = links.map(|(id, (name, _))| (name, id)).collect();
            builder.buttons(&links);
        }
        let page = Self {
            speed,
            precise,
            touchpad,
            button,
            lines,
            double_click,
        };
        page.refresh();
        page
    }

    /// Says whether a touchpad has appeared since it was built.
    pub fn refresh(&self) -> bool {
        const SWAPPED: i32 = 23;
        let speed = read(action::GET_SPEED) as i32;
        self.speed.show(speed, &speed.to_string());
        let is_precise = acceleration()[2] != 0;
        if (self.precise.send(cb::GET_CHECK, 0, 0) != 0) != is_precise {
            self.precise.send(cb::SET_CHECK, is_precise.into(), 0);
        }
        let own = touchpad(None);
        if let (Some(slider), Some(speed)) = (&self.touchpad, own) {
            slider.show(speed, &speed.to_string());
        }
        // SAFETY: these only ask.
        let (is_swapped, time) = unsafe { (GetSystemMetrics(SWAPPED) != 0, GetDoubleClickTime()) };
        // While someone is choosing, the list does not change.
        let is_open = self.button.send(cb::IS_OPEN, 0, 0) != 0;
        if !is_open && self.button.send(cb::GET_SELECTED, 0, 0) != is_swapped as isize {
            self.button.send(cb::SET_SELECTED, is_swapped.into(), 0);
        }
        let lines = read(action::GET_LINES);
        self.lines.show(lines_position(lines), &write_lines(lines));
        let position = double_click_position(time as i32);
        self.double_click.show(position, &format!("{time} ms"));
        own.is_some() != self.touchpad.is_some()
    }

    pub fn slide(&self, slider: Window) {
        if slider == self.speed.control {
            let speed = self.speed.position() as usize;
            // The number goes in the place of the address.
            set(action::SET_SPEED, 0, speed as *mut c_void);
        } else if slider == self.lines.control {
            let lines = match self.lines.position() {
                position if position > MOST_LINES => PAGE,
                position => position as u32,
            };
            set(action::SET_LINES, lines, null_mut());
        } else if slider == self.double_click.control {
            let time = SHORTEST + self.double_click.position() * STEP;
            set(action::SET_DOUBLE_CLICK, time as u32, null_mut());
        } else if let Some(own) = &self.touchpad {
            touchpad(Some(own.position()));
        }
        self.refresh();
    }

    /// Says whether there is something to apply.
    pub fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        match id {
            BUTTON => return cb::has_chosen(notice),
            _ if notice != 0 => {}
            PRECISE => {
                /// Those that Windows puts.
                const DISTANCES: [i32; 2] = [6, 10];
                let mut asked = match self.precise.send(cb::GET_CHECK, 0, 0) != 0 {
                    true => [DISTANCES[0], DISTANCES[1], 1],
                    false => [0; 3],
                };
                set(action::SET_ACCELERATION, 0, asked.as_mut_ptr().cast());
            }
            _ => {
                let link = id.checked_sub(LINKS).map(usize::from);
                if let Some((_, address)) = link.and_then(|at| IN_WINDOWS.get(at)) {
                    window.open(address);
                }
            }
        }
        false
    }

    pub fn apply(&self) {
        // With the list open, the arrows only move through it.
        if self.button.send(cb::IS_OPEN, 0, 0) == 0 {
            let is_right = self.button.send(cb::GET_SELECTED, 0, 0) == 1;
            set(action::SET_SWAPPED, is_right.into(), null_mut());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions() {
        assert_eq!(
            [0, 3, 20, 100, PAGE].map(lines_position),
            [0, 3, 20, 20, 21]
        );
        assert_eq!(
            [1, 200, 500, 900, 5000].map(double_click_position),
            [0, 0, 6, 14, 14]
        );
        for position in 0..=STEPS {
            assert_eq!(double_click_position(SHORTEST + position * STEP), position);
        }
    }

    #[test]
    fn texts() {
        let all = [0, 1, 3, PAGE].map(write_lines);
        assert_eq!(
            all,
            ["Sin desplazamiento", "1 línea", "3 líneas", "Una página"]
        );
    }
}
