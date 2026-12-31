//! The pages of the sound: that of the devices, and that of the volume of each program.

use crate::native::Window;
use crate::sound::{self, Device, Devices, Flow, Session, Volume};
use crate::system;
use crate::window::{Builder, Slider, cb};

const MUTE: u16 = 210;
const MUTE_INPUT: u16 = 211;
const TEST: u16 = 212;
const MONO: u16 = 213;
const RESET: u16 = 214;
/// The first of the buttons that open something of Windows.
const LINKS: u16 = 215;
/// The first of those of the programs.
const PROGRAMS: u16 = 300;

const IN_WINDOWS: [(&str, &str); 4] = [
    ("Elegir dispositivo", "ms-settings:sound"),
    ("Todos los dispositivos", "ms-settings:sound-devices"),
    ("Mezclador", "ms-settings:apps-volume"),
    ("Sonido mono", "ms-settings:easeofaccess-audio"),
];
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
        let mute = builder.switch("", if is_output { MUTE } else { MUTE_INPUT }, "Silenciar");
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
    /// Only in windrost.
    mono: Option<Window>,
    /// What there was when the page was built, even if its volume cannot be changed.
    shown: [Option<String>; 2],
}

/// The devices that are not the usual one.
fn show_others(builder: &mut Builder, devices: Option<&Devices>, flow: Flow, usual: Option<&str>) {
    let mut names = devices.map_or(Vec::new(), |devices| devices.names(flow));
    if let Some(at) = names.iter().position(|name| Some(name.as_str()) == usual) {
        names.remove(at);
    }
    if !names.is_empty() {
        builder.lines("Otros").set_text(&names.join("\r\n"));
    }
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
        match (&output, &input) {
            (None, None) => builder.empty(
                crate::Page::Sound.icon(),
                "No hay ningún dispositivo de sonido",
                "El volumen y las demás opciones aparecerán al conectar uno.",
            ),
            _ => {
                let name = name.as_deref();
                builder.row("Salida", name.unwrap_or("No hay ningún dispositivo"));
            }
        }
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
        let has_mono = output.is_some() && sound::is_mono().is_some();
        let mono = has_mono.then(|| {
            builder.switch(
                "Sonido mono",
                MONO,
                "Combinar los canales izquierdo y derecho",
            )
        });
        show_others(builder, devices.as_ref(), Flow::Output, name.as_deref());
        if output.is_some() {
            builder.button("Probar", TEST);
        }
        let input = input.and_then(|input| {
            let name = input.name();
            builder.heading("Entrada");
            builder.row("Dispositivo", name.as_deref().unwrap_or_default());
            let level = Level::build(builder, &input, Flow::Input);
            show_others(builder, devices.as_ref(), Flow::Input, name.as_deref());
            level
        });
        if !system::is_mi_os() {
            builder.heading("En la Configuración de Windows");
            let links = (LINKS..).zip(IN_WINDOWS);
            let links: Vec<(&str, u16)> = links.map(|(id, (name, _))| (name, id)).collect();
            builder.buttons(&links);
        }
        let page = Self {
            shown: identifiers(devices.as_ref()),
            devices,
            output: level,
            input,
            mono,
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
        if let Some(mono) = self.mono {
            let is_mono = sound::is_mono() == Some(true);
            mono.send(cb::SET_CHECK, is_mono.into(), 0);
        }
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
            MONO => {
                let is_mono = self.mono.map(|mono| mono.send(cb::GET_CHECK, 0, 0) != 0);
                return sound::set_mono(is_mono == Some(true));
            }
            _ => {
                let link = id.checked_sub(LINKS).map(usize::from);
                if let Some((_, address)) = link.and_then(|link| IN_WINDOWS.get(link)) {
                    window.open(address);
                }
                return;
            }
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
    /// That of the whole system.
    output: Option<Level>,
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
        let output = devices.as_ref().and_then(|all| all.usual(Flow::Output));
        let output = output.and_then(|output| Level::build(builder, &output, Flow::Output));
        let groups = grouped(devices.as_ref());
        if groups.is_empty() {
            builder.empty(
                crate::Page::Programs.icon(),
                "Ningún programa está usando el sonido",
                "Los programas aparecen aquí mientras reproducen audio.",
            );
        } else {
            builder.separate();
        }
        let shown = (PROGRAMS..).zip(groups).map(|(id, sessions)| {
            let volume = builder.slider(&sessions[0].name, (0, 100));
            let mute = builder.switch("", id, "Silenciar");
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
            output,
        };
        if !page.shown.is_empty() {
            builder.button("Restablecer", RESET);
        }
        page.show();
        page
    }

    fn show(&self) {
        self.output.iter().for_each(Level::refresh);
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
        if self
            .output
            .as_ref()
            .is_some_and(|output| output.slide(slider))
        {
            return;
        }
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
        match (id, &self.output) {
            _ if notice != 0 => return,
            (MUTE, Some(output)) => {
                return output
                    .device
                    .mute(output.mute.send(cb::GET_CHECK, 0, 0) != 0);
            }
            // All of them as loud as the system.
            (RESET, _) => {
                for session in self.shown.iter().flat_map(|program| &program.sessions) {
                    session.set_level(1.0);
                    session.mute(false);
                }
                return self.show();
            }
            _ => {}
        }
        let index = id.checked_sub(PROGRAMS).map(usize::from);
        let program = index.and_then(|index| self.shown.get(index));
        if let Some(program) = program {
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
