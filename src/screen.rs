//! The pages of the screen: its size and its brightness, the night light, and the tint.

use crate::display::{Brightness, Colors, Mode, Screen, screens};
use crate::native::{Window, choose_color};
use crate::system;
use crate::window::{Builder, Slider, cb};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

const SCREEN: u16 = 220;
const SIZE: u16 = 221;
const TURN: u16 = 222;
const HERTZ: u16 = 223;
const KEEP: u16 = 224;
const UNDO: u16 = 225;
/// The first of the buttons that open something of Windows.
const LINKS: u16 = 226;

const IN_WINDOWS: [(&str, &str); 7] = [
    ("Luz nocturna", "ms-settings:nightlight"),
    ("Escala y HDR", "ms-settings:display"),
    ("Gráficos", "ms-settings:display-advancedgraphics"),
    ("Proyectar", "DisplaySwitch.exe"),
    ("Perfiles de color", "colorcpl.exe"),
    ("Filtros de color", "ms-settings:easeofaccess-colorfilter"),
    ("Tamaño del texto", "ms-settings:easeofaccess-display"),
];
const LINKS_IN_ROW: usize = 4;

const TURNS: [&str; 4] = [
    "Horizontal",
    "Vertical",
    "Horizontal (volteado)",
    "Vertical (volteado)",
];

/// How long there is to say that a mode is seen well.
const PATIENCE: Duration = Duration::from_secs(15);

/// A mode that has been set and that nobody has said yet that is seen well. It belongs to no page:
/// if another one is opened, it is undone all the same.
struct Trial {
    screen: Screen,
    before: Mode,
    end: Instant,
}

thread_local! {
    static TRIAL: RefCell<Option<Trial>> = const { RefCell::new(None) };
    /// The screen that the page shows, if there are several.
    static CHOSEN: Cell<usize> = const { Cell::new(0) };
}

/// Goes back to the mode there was before the one being tried, if there is one.
pub fn undo() {
    if let Some(trial) = TRIAL.take() {
        _ = trial.screen.set(trial.before, false);
    }
}

/// Undoes the mode being tried if nobody has said anything in time.
pub fn check_trial() {
    let is_late = |trial: &Trial| trial.end <= Instant::now();
    if TRIAL.with_borrow(|trial| trial.as_ref().is_some_and(is_late)) {
        undo();
    }
}

fn remaining() -> Option<String> {
    TRIAL.with_borrow(|trial| {
        let left = trial
            .as_ref()?
            .end
            .saturating_duration_since(Instant::now());
        let seconds = left.as_millis().div_ceil(1000);
        Some(format!(
            "Se restaurará la configuración anterior en {seconds} s."
        ))
    })
}

fn write_size(mode: &Mode) -> String {
    format!("{} × {}", mode.width, mode.height)
}

fn write_percent(level: i32) -> String {
    format!("{level} %")
}

fn is_open(list: Window) -> bool {
    list.send(cb::IS_OPEN, 0, 0) != 0
}

fn selected(list: Window) -> usize {
    list.send(cb::GET_SELECTED, 0, 0) as usize
}

fn is_checked(check: Window) -> bool {
    check.send(cb::GET_CHECK, 0, 0) != 0
}

pub struct Page {
    screens: Vec<Screen>,
    /// Which one is shown, and how it was when the page was built.
    chosen: usize,
    mode: Option<Mode>,
    sizes: Vec<Mode>,
    rates: Vec<Mode>,
    lists: Vec<(u16, Window)>,
    brightness: Option<(Brightness, Slider)>,
    /// What says how long is left.
    trial: Option<Window>,
}

impl Page {
    pub fn build(builder: &mut Builder) -> Self {
        let screens = screens();
        let chosen = CHOSEN.get().min(screens.len().saturating_sub(1));
        let screen = screens.get(chosen);
        let mode = screen.and_then(Screen::mode);
        let all = screen.map_or(Vec::new(), Screen::modes);
        let mut lists = Vec::new();
        let mut list = |builder: &mut Builder, name, id, texts: &[String], at: Option<usize>| {
            let list = builder.choice(name, id);
            for text in texts {
                list.send_text(cb::ADD, text);
            }
            list.send(cb::SET_SELECTED, at.unwrap_or(usize::MAX), 0);
            lists.push((id, list));
        };
        if screens.len() > 1 {
            let names = (1..).zip(&screens);
            let names = names.map(|(number, screen)| format!("{number}: {}", screen.name));
            let names: Vec<String> = names.collect();
            list(builder, "Pantalla", SCREEN, &names, Some(chosen));
        }
        let brightness = Brightness::open().map(|brightness| {
            let slider = builder.slider("Brillo", (brightness.darkest(), 100));
            (brightness, slider)
        });

        let same_size =
            |one: &Mode, other: &Mode| (one.width, one.height) == (other.width, other.height);
        let mut sizes = all.clone();
        sizes.dedup_by(|one, other| same_size(one, other));
        let mut rates = all;
        rates.retain(|one| mode.is_some_and(|mode| same_size(one, &mode)));
        if let Some(mode) = &mode {
            let texts: Vec<String> = sizes.iter().map(write_size).collect();
            let at = sizes.iter().position(|one| same_size(one, mode));
            list(builder, "Resolución", SIZE, &texts, at);
            let texts = TURNS.map(String::from);
            list(
                builder,
                "Orientación",
                TURN,
                &texts,
                Some(mode.turn as usize),
            );
            let write_rate = |mode: &Mode| format!("{} Hz", mode.hertz);
            if rates.len() > 1 {
                let texts: Vec<String> = rates.iter().map(write_rate).collect();
                let at = rates.iter().position(|one| one.hertz == mode.hertz);
                list(builder, "Frecuencia", HERTZ, &texts, at);
            } else {
                builder.row("Frecuencia", &write_rate(mode));
            }
        } else {
            builder.row("Resolución", "Ninguna pantalla detectada");
        }
        builder.row("Escala", &write_percent(builder.dpi() as i32 * 100 / 96));
        if let Some(screen) = screen {
            builder.row("Tarjeta gráfica", &screen.card);
        }
        let trial = remaining().map(|left| {
            let text = builder.row("Confirmar cambios", &left);
            let buttons = builder.buttons(&[("Conservar", KEEP), ("Deshacer", UNDO)]);
            buttons[0].focus();
            text
        });
        if !system::is_mi_os() {
            builder.heading("En la Configuración de Windows");
            let links = (LINKS..).zip(IN_WINDOWS);
            let links: Vec<(&str, u16)> = links.map(|(id, (name, _))| (name, id)).collect();
            for row in links.chunks(LINKS_IN_ROW) {
                builder.buttons(row);
            }
        }
        let page = Self {
            screens,
            chosen,
            mode,
            sizes,
            rates,
            lists,
            brightness,
            trial,
        };
        page.show_brightness();
        page
    }

    fn show_brightness(&self) {
        if let Some((brightness, slider)) = &self.brightness {
            let level = brightness.level();
            slider.show(level, &write_percent(level));
        }
    }

    /// Says whether it is no longer as the page shows it.
    pub fn refresh(&self) -> bool {
        self.show_brightness();
        let left = remaining();
        if let (Some(text), Some(left)) = (self.trial, &left) {
            text.set_text(left);
        }
        // While someone is choosing, it is left alone.
        if self.lists.iter().any(|&(_, list)| is_open(list)) {
            return false;
        }
        let screens = screens();
        let mode = screens.get(self.chosen).and_then(Screen::mode);
        left.is_some() != self.trial.is_some()
            || CHOSEN.get() != self.chosen
            || screens != self.screens
            || mode != self.mode
    }

    pub fn slide(&self, slider: Window) {
        if let Some((brightness, own)) = &self.brightness
            && own.control == slider
        {
            brightness.set(own.position());
            own.show(own.position(), &write_percent(own.position()));
        }
    }

    /// Says whether something has been chosen.
    pub fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        if self.lists.iter().any(|&(list, _)| list == id) {
            return cb::has_chosen(notice);
        }
        if notice != 0 {
            return false;
        }
        match id {
            KEEP => {
                if let Some(trial) = TRIAL.take()
                    && let Some(mode) = trial.screen.mode()
                    && let Err(problem) = trial.screen.set(mode, true)
                {
                    window.error(&problem);
                }
                true
            }
            UNDO => {
                undo();
                true
            }
            _ => {
                let link = id.checked_sub(LINKS).map(usize::from);
                if let Some((_, address)) = link.and_then(|link| IN_WINDOWS.get(link)) {
                    window.open(address);
                }
                false
            }
        }
    }

    /// Sets what has been chosen in the lists. If it cannot, says why.
    pub fn apply(&self) -> Result<(), String> {
        let (Some(screen), Some(now)) = (self.screens.get(self.chosen), self.mode) else {
            return Ok(());
        };
        let mut wanted = now;
        for &(id, list) in &self.lists {
            if is_open(list) {
                return Ok(());
            }
            let at = selected(list);
            match id {
                SCREEN => CHOSEN.set(at),
                SIZE => {
                    if let Some(size) = self.sizes.get(at)
                        && (size.width, size.height) != (now.width, now.height)
                    {
                        // The fastest one of that size.
                        wanted = *size;
                    }
                }
                TURN if at < TURNS.len() && at as u32 != now.turn => {
                    wanted = now.turned(at as u32);
                }
                HERTZ => {
                    if let Some(rate) = self.rates.get(at)
                        && rate.hertz != now.hertz
                    {
                        wanted = *rate;
                    }
                }
                _ => {}
            }
        }
        if wanted == now {
            return Ok(());
        }
        screen.set(wanted, false)?;
        TRIAL.with_borrow_mut(|trial| {
            // If another one was already being tried, the good one is the one before both.
            let before = trial.take().filter(|trial| trial.screen == *screen);
            *trial = Some(Trial {
                screen: screen.clone(),
                before: before.map_or(now, |trial| trial.before),
                end: Instant::now() + PATIENCE,
            });
        });
        Ok(())
    }
}

const NIGHT: u16 = 240;
const SCHEDULE: u16 = 241;
const START: u16 = 242;
const END: u16 = 243;

/// The hours that can be chosen go by halves.
const HALF: u32 = 30;
const HALVES: u32 = 48;

fn write_minute(minute: u32) -> String {
    format!("{}:{:02}", minute / 60, minute % 60)
}

/// The night light of windrost.
pub struct Night {
    is_on: Window,
    warmth: Slider,
    schedule: Window,
    hours: [Window; 2],
}

impl Night {
    pub fn build(builder: &mut Builder) -> Self {
        let is_on = builder.check("Luz nocturna", NIGHT);
        is_on.set_text("Activada");
        let warmth = builder.slider("Intensidad", (0, 100));
        let schedule = builder.check("Horario", SCHEDULE);
        schedule.set_text("Programar");
        let hours = [("Desde", START), ("Hasta", END)].map(|(name, id)| {
            let list = builder.choice(name, id);
            for half in 0..HALVES {
                list.send_text(cb::ADD, &write_minute(half * HALF));
            }
            list
        });
        builder.note("Los colores cálidos reducen la fatiga visual por la noche.");
        let page = Self {
            is_on,
            warmth,
            schedule,
            hours,
        };
        page.refresh();
        page
    }

    pub fn refresh(&self) {
        let colors = Colors::read().unwrap_or_default();
        self.is_on
            .send(cb::SET_CHECK, (colors.is_warm != 0).into(), 0);
        let warmth = colors.warmth as i32;
        self.warmth.show(warmth, &write_percent(warmth));
        let is_scheduled = colors.is_scheduled != 0;
        self.schedule.send(cb::SET_CHECK, is_scheduled.into(), 0);
        for (list, minute) in self.hours.into_iter().zip([colors.start, colors.end]) {
            list.enable(is_scheduled);
            let half = (minute / HALF) as usize;
            if !is_open(list) && selected(list) != half {
                list.send(cb::SET_SELECTED, half, 0);
            }
        }
    }

    pub fn slide(&self) {
        let warmth = self.warmth.position();
        Colors::change(|colors| colors.warmth = warmth as u32);
        self.warmth.show(warmth, &write_percent(warmth));
    }

    pub fn command(&self, id: u16, notice: u16) -> bool {
        match id {
            NIGHT if notice == 0 => {
                let is_on = is_checked(self.is_on);
                Colors::change(|colors| colors.is_warm = is_on.into());
            }
            SCHEDULE if notice == 0 => {
                let is_on = is_checked(self.schedule);
                Colors::change(|colors| {
                    colors.is_scheduled = is_on.into();
                    colors.follow_hours();
                });
                self.refresh();
            }
            START | END => return cb::has_chosen(notice),
            _ => {}
        }
        false
    }

    pub fn apply(&self) {
        let halves = self.hours.map(|list| selected(list) as u32);
        if self.hours.into_iter().any(is_open) || halves.iter().any(|&half| half >= HALVES) {
            return;
        }
        let hours = halves.map(|half| half * HALF);
        Colors::change(|colors| {
            if [colors.start, colors.end] != hours {
                [colors.start, colors.end] = hours;
                colors.follow_hours();
            }
        });
        self.refresh();
    }
}

const TINT: u16 = 250;
const TINT_COLOR: u16 = 251;
const TINT_OTHER: u16 = 252;

const TINTS: [(&str, u32); 6] = [
    ("Melocotón", 0xF2_CEA0),
    ("Rosa", 0xF3_C1CB),
    ("Amarillo", 0xF7_EFA6),
    ("Azul claro", 0xB5_D8F0),
    ("Menta", 0xBD_E8CF),
    ("Gris", 0xC8_C8C8),
];

/// The tint of the whole screen of windrost.
pub struct Tint {
    is_on: Window,
    color: Window,
    strength: Slider,
}

impl Tint {
    pub fn build(builder: &mut Builder) -> Self {
        let is_on = builder.check("Tono de pantalla", TINT);
        is_on.set_text("Activado");
        let color = builder.choice("Color", TINT_COLOR);
        for (name, _) in TINTS {
            color.send_text(cb::ADD, name);
        }
        color.send_text(cb::ADD, "Personalizado");
        let strength = builder.slider("Intensidad", (0, 100));
        builder.note("Aplica un tono a toda la pantalla para reducir el contraste.");
        builder.button("Elegir otro color…", TINT_OTHER);
        let page = Self {
            is_on,
            color,
            strength,
        };
        page.refresh();
        page
    }

    pub fn refresh(&self) {
        let colors = Colors::read().unwrap_or_default();
        self.is_on
            .send(cb::SET_CHECK, (colors.is_tinted != 0).into(), 0);
        let strength = colors.tint_strength as i32;
        self.strength.show(strength, &write_percent(strength));
        let known = TINTS.iter().position(|&(_, tint)| tint == colors.tint);
        let at = known.unwrap_or(TINTS.len());
        if !is_open(self.color) && selected(self.color) != at {
            self.color.send(cb::SET_SELECTED, at, 0);
        }
    }

    pub fn slide(&self) {
        let strength = self.strength.position();
        Colors::change(|colors| colors.tint_strength = strength as u32);
        self.strength.show(strength, &write_percent(strength));
    }

    pub fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        match id {
            TINT if notice == 0 => {
                let is_on = is_checked(self.is_on);
                Colors::change(|colors| colors.is_tinted = is_on.into());
            }
            TINT_COLOR => return cb::has_chosen(notice),
            TINT_OTHER if notice == 0 => {
                let now = Colors::read().unwrap_or_default().tint;
                if let Some(tint) = choose_color(window, now) {
                    Colors::change(|colors| (colors.tint, colors.is_tinted) = (tint, 1));
                    self.refresh();
                }
            }
            _ => {}
        }
        false
    }

    pub fn apply(&self) {
        if is_open(self.color) {
            return;
        }
        // The custom one is the one there is.
        if let Some(&(_, tint)) = TINTS.get(selected(self.color)) {
            Colors::change(|colors| {
                if colors.tint != tint {
                    // Whoever chooses one wants to see it.
                    (colors.tint, colors.is_tinted) = (tint, 1);
                }
            });
        }
        self.refresh();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts() {
        assert_eq!(write_minute(0), "0:00");
        assert_eq!(write_minute(21 * 60 + 30), "21:30");
        let mode = Mode {
            width: 2240,
            height: 1400,
            turn: 0,
            hertz: 60,
        };
        assert_eq!(write_size(&mode), "2240 × 1400");
    }
}
