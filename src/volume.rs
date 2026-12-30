//! The pages of the sound: that of the devices, and that of the volume of each program.

use crate::native::Window;
use crate::sound::{self, Device, Devices, Flow, Session, Volume};
use crate::system;
use crate::window::{Builder, Slider, cb};

const MUTE: u16 = 210;
const MUTE_INPUT: u16 = 211;
const TEST: u16 = 212;
const MORE: u16 = 213;
/// The first of those of the programs.
const PROGRAMS: u16 = 300;

const MORE_IN_WINDOWS: &str = "ms-settings:sound";
/// The ends of the balance.
const SIDE: i32 = 100;

fn percent(level: f32) -> i32 {
    (level * 100.0).round() as i32
}

fn write_percent(level: i32) -> String {
    format!("{level} %")
}

fn write_balance(balance: i32) -> String {
    match balance {
        0 => "Centro".into(),
        ..0 => format!("Izquierda {}", -balance),
        _ => format!("Derecha {balance}"),
    }
}

/// How loud a device is.
struct Level {
    device: Volume,
    volume: Slider,
    /// Only with two sides.
    balance: Option<Slider>,
    mute: Window,
}

impl Level {
    fn build(builder: &mut Builder, device: &Device, flow: Flow) -> Option<Self> {
        let volume = device.volume()?;
        let is_output = flow == Flow::Output;
        let has_balance = is_output && volume.sides().is_some();
        let slider = builder.slider("Volumen", (0, 100));
        let mute = builder.check("", if is_output { MUTE } else { MUTE_INPUT });
        mute.set_text("Silenciar");
        Some(Self {
            device: volume,
            volume: slider,
            balance: has_balance.then(|| builder.slider("Balance", (-SIDE, SIDE))),
            mute,
        })
    }

    fn refresh(&self) {
        let level = percent(self.device.level());
        self.volume.show(level, &write_percent(level));
        self.mute
            .send(cb::SET_CHECK, self.device.is_muted().into(), 0);
        if let Some(slider) = &self.balance
            // In silence, the one that there was is the one that will be heard.
            && let Some(balance) = self.device.sides().and_then(sound::balance)
        {
            let balance = (balance * SIDE as f32).round() as i32;
            slider.show(balance, &write_balance(balance));
        }
    }

    /// Says whether it was one of its own.
    fn slide(&self, slider: Window) -> bool {
        let balance = self.balance.as_ref();
        let is_balance = balance.is_some_and(|balance| balance.control == slider);
        if slider != self.volume.control && !is_balance {
            return false;
        }
        let level = self.volume.position();
        let side = balance.map(Slider::position);
        self.device.set(
            level as f32 / 100.0,
            side.map(|side| side as f32 / SIDE as f32),
        );
        self.volume.show(level, &write_percent(level));
        if let (Some(balance), Some(side)) = (balance, side) {
            balance.show(side, &write_balance(side));
        }
        true
    }
}

pub struct Page {
    devices: Option<Devices>,
    output: Option<Level>,
    input: Option<Level>,
    /// What there was when the page was built, even if its volume cannot be changed.
    shown: [Option<String>; 2],
}

fn identifiers(devices: Option<&Devices>) -> [Option<String>; 2] {
    [Flow::Output, Flow::Input].map(|flow| devices?.usual(flow)?.identifier())
}

impl Page {
    pub fn build(builder: &mut Builder) -> Self {
        let devices = Devices::open();
        let output = devices.as_ref().and_then(|all| all.usual(Flow::Output));
        let input = devices.as_ref().and_then(|all| all.usual(Flow::Input));
        let name = output.as_ref().and_then(Device::name);
        builder.row(
            "Salida",
            name.as_deref().unwrap_or("No hay ningún dispositivo"),
        );
        let level = output.as_ref().and_then(|output| {
            let level = Level::build(builder, output, Flow::Output);
            if let Some((channels, bits, rate)) = output.format() {
                let text = match channels {
                    1 => format!("1 canal, {bits} bits, {rate} Hz"),
                    _ => format!("{channels} canales, {bits} bits, {rate} Hz"),
                };
                builder.row("Formato", &text);
            }
            level
        });
        let mut buttons = Vec::new();
        if output.is_some() {
            buttons.push(("Probar", TEST));
        }
        if !system::is_mi_os() {
            buttons.push(("Más opciones en Windows", MORE));
        }
        builder.buttons(&buttons);
        let input = input.and_then(|input| {
            builder.heading("Entrada");
            builder.row("Dispositivo", &input.name().unwrap_or_default());
            Level::build(builder, &input, Flow::Input)
        });
        let page = Self {
            shown: identifiers(devices.as_ref()),
            devices,
            output: level,
            input,
        };
        page.refresh();
        page
    }

    fn levels(&self) -> impl Iterator<Item = &Level> {
        self.output.iter().chain(&self.input)
    }

    /// Says whether the devices are no longer the ones that it shows.
    pub fn refresh(&self) -> bool {
        self.levels().for_each(Level::refresh);
        identifiers(self.devices.as_ref()) != self.shown
    }

    pub fn slide(&self, slider: Window) {
        _ = self.levels().any(|level| level.slide(slider));
    }

    pub fn command(&self, window: Window, id: u16, notice: u16) {
        // The rest are about the focus.
        if notice != 0 {
            return;
        }
        let level = match id {
            MUTE => &self.output,
            MUTE_INPUT => &self.input,
            TEST => return sound::test(),
            MORE => return window.open(MORE_IN_WINDOWS),
            _ => return,
        };
        if let Some(level) = level {
            level.device.mute(level.mute.send(cb::GET_CHECK, 0, 0) != 0);
        }
    }
}

/// A program, with all that it has open.
struct Program {
    process: u32,
    sessions: Vec<Session>,
    volume: Slider,
    mute: Window,
}

pub struct Programs {
    devices: Option<Devices>,
    shown: Vec<Program>,
}

/// Those of each program together, and always in the same order.
fn grouped(devices: Option<&Devices>) -> Vec<Vec<Session>> {
    let device = devices.and_then(|devices| devices.usual(Flow::Output));
    let mut sessions = device.map_or(Vec::new(), |device| device.sessions());
    sessions.sort_by_cached_key(|session| {
        (
            session.process != 0,
            session.name.to_lowercase(),
            session.process,
        )
    });
    let mut groups: Vec<Vec<Session>> = Vec::new();
    for session in sessions {
        match groups.last_mut() {
            Some(group) if group[0].process == session.process => group.push(session),
            _ => groups.push(vec![session]),
        }
    }
    groups
}

impl Programs {
    pub fn build(builder: &mut Builder) -> Self {
        let devices = Devices::open();
        let groups = grouped(devices.as_ref());
        if groups.is_empty() {
            builder.note("Aquí aparecen los programas que usan el sonido. Ahora no hay ninguno.");
        }
        let shown = (PROGRAMS..).zip(groups).map(|(id, sessions)| {
            let volume = builder.slider(&sessions[0].name, (0, 100));
            let mute = builder.check("", id);
            mute.set_text("Silenciar");
            Program {
                process: sessions[0].process,
                sessions,
                volume,
                mute,
            }
        });
        let page = Self {
            shown: shown.collect(),
            devices,
        };
        page.show();
        page
    }

    fn show(&self) {
        for program in &self.shown {
            let session = &program.sessions[0];
            let level = percent(session.level());
            program.volume.show(level, &write_percent(level));
            program
                .mute
                .send(cb::SET_CHECK, session.is_muted().into(), 0);
        }
    }

    /// Says whether the programs are no longer the ones that it shows.
    pub fn refresh(&self) -> bool {
        self.show();
        let now = grouped(self.devices.as_ref());
        let now = now.iter().map(|group| (group[0].process, group.len()));
        let shown = self.shown.iter();
        !now.eq(shown.map(|program| (program.process, program.sessions.len())))
    }

    pub fn slide(&self, slider: Window) {
        let mut programs = self.shown.iter();
        if let Some(program) = programs.find(|program| program.volume.control == slider) {
            let level = program.volume.position();
            for session in &program.sessions {
                session.set_level(level as f32 / 100.0);
            }
            program.volume.show(level, &write_percent(level));
        }
    }

    pub fn command(&self, id: u16, notice: u16) {
        let index = id.checked_sub(PROGRAMS).map(usize::from);
        let program = index.and_then(|index| self.shown.get(index));
        if let Some(program) = program.filter(|_| notice == 0) {
            let muted = program.mute.send(cb::GET_CHECK, 0, 0) != 0;
            program
                .sessions
                .iter()
                .for_each(|session| session.mute(muted));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texts() {
        assert_eq!(write_percent(percent(0.505)), "51 %");
        assert_eq!(write_balance(0), "Centro");
        assert_eq!(write_balance(-20), "Izquierda 20");
        assert_eq!(write_balance(100), "Derecha 100");
    }
}
