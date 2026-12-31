//! The pages of the keyboard: how it repeats, its layouts, and what helps to type.

use crate::keyboard::{self, Aid, Filter, Keyboard, Layout, aid};
use crate::native::Window;
use crate::system;
use crate::window::{Builder, Slider, cb};
use std::cell::Cell;

const TRY: u16 = 260;
const DEFAULT: u16 = 261;
const NEW: u16 = 262;
const ADD: u16 = 263;
const STICKY: u16 = 264;
const LOCKS: u16 = 265;
const TOGETHER: u16 = 266;
const FILTER: u16 = 267;
const TOGGLE: u16 = 268;
/// The first of the buttons that open something of Windows.
const LINKS: u16 = 270;
/// The first of those that remove a layout.
const REMOVE: u16 = 400;

const IN_WINDOWS: [(&str, &str); 2] = [
    ("Escritura", "ms-settings:typing"),
    ("Idiomas y teclados", "ms-settings:regionlanguage"),
];

/// The buttons that open the pages of Windows about this.
fn link(builder: &mut Builder) {
    if !system::is_mi_os() {
        builder.heading("En la Configuración de Windows");
        let links = (LINKS..).zip(IN_WINDOWS);
        let links: Vec<(&str, u16)> = links.map(|(id, (name, _))| (name, id)).collect();
        builder.buttons(&links);
    }
}

fn open_link(window: Window, id: u16) {
    let at = id.checked_sub(LINKS).map(usize::from);
    if let Some((_, address)) = at.and_then(|at| IN_WINDOWS.get(at)) {
        window.open(address);
    }
}

fn write_delay(delay: i32) -> String {
    format!("{} ms", 250 * (delay + 1))
}

/// From two times per second to thirty.
fn write_speed(speed: i32) -> String {
    let rate = 2 + (speed * 28 + keyboard::FASTEST / 2) / keyboard::FASTEST;
    format!("{rate} por segundo")
}

/// The name of a layout, or its number if it is not known.
fn name_of(layouts: &[Layout], keyboard: Keyboard) -> String {
    let mut layouts = layouts.iter();
    let found = layouts.find(|layout| layout.id == keyboard.layout);
    found.map_or_else(
        || format!("{:08X}", keyboard.layout),
        |layout| layout.name.clone(),
    )
}

pub struct Page {
    used: Window,
    layouts: Vec<Layout>,
    delay: Slider,
    speed: Slider,
}

impl Page {
    pub fn build(builder: &mut Builder) -> Self {
        let used = builder.row("Distribución", "");
        let delay = builder.slider("Retraso", (0, keyboard::LONGEST_DELAY));
        let speed = builder.slider("Velocidad", (0, keyboard::FASTEST));
        builder.field("Área de prueba", TRY);
        link(builder);
        let page = Self {
            used,
            layouts: Layout::all(),
            delay,
            speed,
        };
        page.refresh();
        page
    }

    pub fn refresh(&self) {
        let used = Keyboard::current(&Keyboard::enabled());
        let used = used.map_or(String::new(), |used| name_of(&self.layouts, used));
        if self.used.text() != used {
            self.used.set_text(&used);
        }
        let (delay, speed) = keyboard::repeat();
        self.delay.show(delay, &write_delay(delay));
        self.speed.show(speed, &write_speed(speed));
    }

    pub fn slide(&self) {
        let (delay, speed) = (self.delay.position(), self.speed.position());
        keyboard::set_repeat(delay, speed);
        self.delay.show(delay, &write_delay(delay));
        self.speed.show(speed, &write_speed(speed));
    }

    pub fn command(&self, window: Window, id: u16, notice: u16) {
        if notice == 0 {
            open_link(window, id);
        }
    }
}

/// What a button has asked for, which is done once its notice has ended.
#[derive(Clone, Copy)]
enum Asked {
    Add(Keyboard),
    Remove(Keyboard),
}

pub struct Layouts {
    enabled: Vec<Keyboard>,
    default: Window,
    /// Those that are not used yet.
    others: Vec<Layout>,
    new: Window,
    asked: Cell<Option<Asked>>,
}

impl Layouts {
    pub fn build(builder: &mut Builder) -> Self {
        let mut others = Layout::all();
        let enabled = Keyboard::enabled();
        for (id, &one) in (REMOVE..).zip(&enabled) {
            let name = name_of(&others, one);
            let button = builder.row_with_button(&name, &one.language_name(), "Quitar", id);
            // There always has to be one.
            button.enable(enabled.len() > 1);
        }
        let default = builder.choice("Predeterminada", DEFAULT);
        for &one in &enabled {
            default.send_text(cb::ADD, &name_of(&others, one));
        }
        default.send(cb::SET_SELECTED, 0, 0);
        if enabled.len() > 1 {
            builder.note("Para cambiar de distribución: Alt + Mayús o Windows + Espacio.");
        }
        builder.heading("Añadir una distribución");
        others.retain(|layout| {
            let usual = Keyboard::usual(layout.id);
            !enabled.contains(&usual)
        });
        let new = builder.choice("Distribución", NEW);
        for layout in &others {
            new.send_text(cb::ADD, &layout.name);
        }
        builder.button("Añadir", ADD);
        link(builder);
        Self {
            enabled,
            default,
            others,
            new,
            asked: Cell::new(None),
        }
    }

    /// Says whether they are no longer the ones that it shows.
    pub fn refresh(&self) -> bool {
        let is_open = |list: Window| list.send(cb::IS_OPEN, 0, 0) != 0;
        !is_open(self.default) && !is_open(self.new) && Keyboard::enabled() != self.enabled
    }

    /// Says whether there is something to apply.
    pub fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        match id {
            DEFAULT => return cb::has_chosen(notice),
            ADD if notice == 0 => {
                let at = self.new.send(cb::GET_SELECTED, 0, 0) as usize;
                let layout = self.others.get(at);
                let new = layout.map(|layout| Asked::Add(Keyboard::usual(layout.id)));
                self.asked.set(new);
            }
            REMOVE.. if notice == 0 => {
                let one = self.enabled.get(usize::from(id - REMOVE));
                self.asked.set(one.map(|&one| Asked::Remove(one)));
            }
            _ if notice == 0 => open_link(window, id),
            _ => {}
        }
        self.asked.get().is_some()
    }

    pub fn apply(&self) -> Result<(), String> {
        match self.asked.take() {
            Some(Asked::Add(one)) => one.install(),
            Some(Asked::Remove(one)) => one.remove(),
            None => {
                let at = self.default.send(cb::GET_SELECTED, 0, 0) as usize;
                let is_open = self.default.send(cb::IS_OPEN, 0, 0) != 0;
                match self.enabled.get(at) {
                    Some(one) if at > 0 && !is_open => one.set_default(),
                    _ => Ok(()),
                }
            }
        }
    }
}

const LONGEST_WAIT: i32 = 20;
const LONGEST_BOUNCE: i32 = 20;
/// What each step of those sliders is worth, in milliseconds.
const STEP: u32 = 100;

fn write_time(steps: i32) -> String {
    match steps {
        0 => "No".into(),
        _ => format!("{},{} s", steps / 10, steps % 10),
    }
}

/// What helps those who cannot press several keys at once, or who press too many.
pub struct Aids {
    sticky: Window,
    locks: Window,
    together: Window,
    filter: Window,
    wait: Slider,
    bounce: Slider,
    toggle: Window,
}

impl Aids {
    pub fn build(builder: &mut Builder) -> Self {
        let mut check = |name: &str, text: &str, id: u16| {
            let control = builder.check(name, id);
            control.set_text(text);
            control
        };
        let sticky = check(
            "Teclas especiales",
            "Usar Mayús, Ctrl, Alt y Windows sin mantenerlas pulsadas",
            STICKY,
        );
        let locks = check("", "Bloquear la tecla al pulsarla dos veces", LOCKS);
        let together = check("", "Desactivar al pulsar dos teclas a la vez", TOGETHER);
        let toggle = check(
            "Teclas de bloqueo",
            "Emitir un sonido al pulsar Bloq Mayús, Bloq Num o Bloq Despl",
            TOGGLE,
        );
        let filter = check(
            "Filtrar teclas",
            "Omitir las pulsaciones breves o repetidas",
            FILTER,
        );
        let wait = builder.slider("Pulsación mínima", (0, LONGEST_WAIT));
        let bounce = builder.slider("Intervalo mínimo", (0, LONGEST_BOUNCE));
        let page = Self {
            sticky,
            locks,
            together,
            filter,
            wait,
            bounce,
            toggle,
        };
        page.refresh();
        page
    }

    pub fn refresh(&self) {
        let set = |control: Window, is_on: bool| {
            if (control.send(cb::GET_CHECK, 0, 0) != 0) != is_on {
                control.send(cb::SET_CHECK, is_on.into(), 0);
            }
        };
        let sticky = Aid::Sticky.flags();
        set(self.sticky, sticky & aid::ON != 0);
        set(self.locks, sticky & aid::LOCKS != 0);
        set(self.together, sticky & aid::TOGETHER_OFF != 0);
        set(self.toggle, Aid::Toggle.flags() & aid::ON != 0);
        let filter = Filter::read();
        set(self.filter, filter.is_on());
        let steps = |time: u32| (time / STEP) as i32;
        let (wait, bounce) = (steps(filter.wait), steps(filter.bounce));
        self.wait.show(wait, &write_time(wait));
        self.bounce.show(bounce, &write_time(bounce));
    }

    pub fn slide(&self, slider: Window) {
        let filter = Filter::read();
        let time = |slider: &Slider| slider.position() as u32 * STEP;
        let filter = match slider == self.wait.control {
            true => filter.with_wait(time(&self.wait)),
            false => filter.with_bounce(time(&self.bounce)),
        };
        filter.set();
        self.refresh();
    }

    pub fn command(&self, id: u16, notice: u16) {
        if notice != 0 {
            return;
        }
        let is_on = |control: Window| control.send(cb::GET_CHECK, 0, 0) != 0;
        match id {
            STICKY => Aid::Sticky.set(aid::ON, is_on(self.sticky)),
            LOCKS => Aid::Sticky.set(aid::LOCKS, is_on(self.locks)),
            TOGETHER => Aid::Sticky.set(aid::TOGETHER_OFF, is_on(self.together)),
            TOGGLE => Aid::Toggle.set(aid::ON, is_on(self.toggle)),
            FILTER => {
                let mut filter = Filter::read();
                filter.flags = filter.flags & !aid::ON | u32::from(is_on(self.filter));
                filter.set();
            }
            _ => {}
        }
        self.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts() {
        assert_eq!(write_delay(0), "250 ms");
        assert_eq!(write_delay(3), "1000 ms");
        assert_eq!(write_speed(0), "2 por segundo");
        assert_eq!(write_speed(31), "30 por segundo");
        assert_eq!(write_time(0), "No");
        assert_eq!(write_time(15), "1,5 s");
    }
}
