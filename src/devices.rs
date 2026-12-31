//! The pages of Bluetooth: that of the devices, and that of adding one.

use crate::bluetooth::{self, Device, Kind, Power, State, Work};
use crate::native::Window;
use crate::system;
use crate::window::{Builder, cb, field};

const IS_ON: u16 = 210;
const ADD: u16 = 211;
const SEARCH: u16 = 212;
const YES: u16 = 213;
const NO: u16 = 214;
const TYPED: u16 = 215;
const IN_WINDOWS: u16 = 216;
/// The first of the buttons of the devices: two for each one.
const DEVICES: u16 = 300;

const NO_RADIO: &str = "No hay ningún adaptador de Bluetooth";
const WINDOWS_PAGE: &str = "ms-settings:bluetooth";

/// What is asked while pairing. The other device may have been the one that started.
struct Asked {
    question: bluetooth::Question,
    typed: Option<Window>,
    yes: Option<Window>,
}

impl Asked {
    fn build(builder: &mut Builder, question: &bluetooth::Question) -> Self {
        let name = &question.name;
        builder.row("Emparejar", name);
        let (mut typed, mut yes) = (None, None);
        let number = format!("{:06}", question.number);
        let buttons: &[(&str, u16)] = match question.kind {
            Kind::Compare => {
                builder.row("Número", &number);
                builder.note("¿El dispositivo muestra el mismo número?");
                &[("Sí", YES), ("No", NO)]
            }
            Kind::Consent => {
                builder.note("Este dispositivo quiere emparejarse con el equipo.");
                &[("Permitir", YES), ("Cancelar", NO)]
            }
            Kind::Show => {
                builder.row("Número", &number);
                builder.note("Escribe este número en el dispositivo y pulsa Intro.");
                &[("Cancelar", NO)]
            }
            Kind::Type => {
                typed = Some(builder.field("PIN", TYPED));
                builder
                    .note("Escribe el PIN que muestra el dispositivo o el que indica su manual.");
                &[("Emparejar", YES), ("Cancelar", NO)]
            }
        };
        let added = builder.buttons(buttons);
        if let Some(typed) = typed {
            added[0].enable(false);
            yes = Some(added[0]);
            typed.focus();
        }
        Self {
            question: question.clone(),
            typed,
            yes,
        }
    }

    fn command(&self, id: u16, notice: u16) {
        let text = self.typed.map_or(String::new(), Window::text);
        match (id, notice) {
            (TYPED, field::CHANGED) => {
                if let Some(yes) = self.yes {
                    yes.enable(bluetooth::is_answer(&self.question, &text));
                }
            }
            (YES, 0) => bluetooth::answer(&self.question, Some(&text)),
            (NO, 0) => bluetooth::answer(&self.question, None),
            _ => {}
        }
    }
}

/// What both pages show. If it changes, they are built again.
#[derive(PartialEq)]
struct Shown {
    power: Power,
    state: State,
    devices: Vec<Device>,
}

impl Shown {
    fn now(list: fn() -> Vec<Device>) -> Self {
        let power = bluetooth::power();
        Self {
            state: bluetooth::state(),
            devices: match power {
                Power::On => list(),
                _ => Vec::new(),
            },
            power,
        }
    }

    fn is_outdated(&self, list: fn() -> Vec<Device>) -> bool {
        // While something is asked, the rest can wait: what has been typed would be lost.
        if self.state.question.is_some() && bluetooth::state().question == self.state.question {
            return false;
        }
        Self::now(list) != *self
    }

    /// Says what is missing for there to be devices, if something is.
    fn explain(&self, builder: &mut Builder, (title, text): (&str, &str)) {
        let text = match self.power {
            Power::Missing => {
                return builder.empty(crate::Page::Bluetooth.icon(), title, text);
            }
            Power::Starting => "Encendiendo…",
            Power::Broken => "El adaptador no responde.",
            Power::Off | Power::On => return,
        };
        builder.note(text);
    }

    /// Which one a button is about, and whether it is its second one.
    fn device(&self, id: u16) -> Option<(&Device, bool)> {
        let index = usize::from(id.checked_sub(DEVICES)?);
        Some((self.devices.get(index / 2)?, index % 2 == 1))
    }

    /// What is being done with a device.
    fn work(&self, device: &Device) -> Option<Work> {
        let (work, address, _) = self.state.working.as_ref()?;
        (*address == device.address).then_some(*work)
    }
}

fn describe(work: Work) -> &'static str {
    match work {
        Work::Pair => "Emparejando…",
        Work::Connect => "Conectando…",
        Work::Disconnect => "Desconectando…",
        Work::Remove => "Quitando…",
    }
}

pub struct Page {
    shown: Shown,
    is_on: Option<Window>,
    asked: Option<Asked>,
    is_discoverable: bool,
}

impl Page {
    pub fn build(builder: &mut Builder) -> Self {
        let is_mi_os = system::is_mi_os();
        let shown = Shown::now(bluetooth::paired);
        let mut page = Self {
            is_on: None,
            asked: None,
            is_discoverable: false,
            shown,
        };
        let shown = &page.shown;
        if is_mi_os && shown.power != Power::Missing {
            let is_on = builder.switch("Bluetooth", IS_ON, "Activado");
            is_on.send(cb::SET_CHECK, (shown.power != Power::Off).into(), 0);
            page.is_on = Some(is_on);
        }
        shown.explain(
            builder,
            match is_mi_os {
                true => (
                    NO_RADIO,
                    "Los dispositivos disponibles aparecerán al conectar uno.",
                ),
                false => (
                    "Bluetooth no está disponible",
                    "No hay ningún adaptador, o está apagado.",
                ),
            },
        );
        if shown.power == Power::On {
            let name = bluetooth::name().unwrap_or_default();
            if is_mi_os {
                // The others find it only while this is open.
                bluetooth::listen(builder.window());
                bluetooth::set_discoverable(true);
                page.is_discoverable = true;
                builder.row("Detectable como", &name);
            } else {
                builder.row("Nombre", &name);
            }
        }
        if let Some(question) = &shown.state.question {
            page.asked = Some(Asked::build(builder, question));
            return page;
        }
        match (is_mi_os, shown.power) {
            (true, Power::On) => _ = builder.button("Agregar dispositivo", ADD),
            (false, _) => _ = builder.button("Abrir en Windows", IN_WINDOWS),
            _ => {}
        }
        let mut last = None;
        for (index, device) in shown.devices.iter().enumerate() {
            if last.replace(device.group) != Some(device.group) {
                builder.heading(device.group.title());
            }
            let state = match (shown.work(device), device.is_connected) {
                (Some(work), _) => describe(work),
                (None, true) => "Conectado",
                (None, false) => "Emparejado",
            };
            let id = DEVICES + 2 * index as u16;
            let change = match device.is_connected {
                true => "Desconectar",
                false => "Conectar",
            };
            let mut buttons = vec![("Quitar", id + 1)];
            if is_mi_os && (device.is_useful || device.is_connected) {
                buttons.push((change, id));
            }
            for button in builder.row_with_buttons(&device.name, state, &buttons).1 {
                button.enable(shown.state.working.is_none());
            }
        }
        page
    }

    /// Says whether what it shows is no longer so.
    pub fn refresh(&self) -> bool {
        self.shown.is_outdated(bluetooth::paired)
    }

    /// The page that has to be opened, if any.
    pub fn command(&self, window: Window, id: u16, notice: u16) -> Option<crate::Page> {
        if let Some(asked) = &self.asked {
            asked.command(id, notice);
        }
        if notice != 0 {
            return None;
        }
        match id {
            IS_ON => {
                let is_on = self.is_on.map(|check| check.send(cb::GET_CHECK, 0, 0) != 0);
                bluetooth::turn(is_on == Some(true));
            }
            ADD => return Some(crate::Page::NewDevice),
            IN_WINDOWS => window.open(WINDOWS_PAGE),
            _ => {
                if let Some((device, is_second)) = self.shown.device(id) {
                    let work = match (is_second, device.is_connected) {
                        (true, _) => Work::Remove,
                        (false, true) => Work::Disconnect,
                        (false, false) => Work::Connect,
                    };
                    bluetooth::start(window, work, device);
                }
            }
        }
        None
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        if self.is_discoverable {
            bluetooth::set_discoverable(false);
        }
    }
}

pub struct NewDevice {
    shown: Shown,
    asked: Option<Asked>,
}

impl NewDevice {
    /// `is_first`: it has just been opened, and has to start looking.
    pub fn build(builder: &mut Builder, is_first: bool) -> Self {
        if is_first && bluetooth::power() == Power::On {
            bluetooth::listen(builder.window());
            bluetooth::search(builder.window());
        }
        let shown = Shown::now(bluetooth::around);
        let missing = (NO_RADIO, "Es necesario para agregar dispositivos.");
        shown.explain(builder, missing);
        let mut asked = None;
        if let Some(question) = &shown.state.question {
            asked = Some(Asked::build(builder, question));
        } else if shown.power == Power::Off {
            builder.note("Bluetooth está apagado.");
        } else if shown.power == Power::On {
            builder.note("Pon el dispositivo en modo de emparejamiento para que aparezca aquí.");
            for (index, device) in shown.devices.iter().enumerate() {
                let state = shown.work(device).map_or("", describe);
                let id = DEVICES + 2 * index as u16;
                let (_, buttons) =
                    builder.row_with_buttons(&device.name, state, &[("Emparejar", id)]);
                buttons[0].enable(shown.state.working.is_none());
            }
            match shown.state.is_searching {
                true => builder.note("Buscando dispositivos…"),
                false => _ = builder.button("Buscar otra vez", SEARCH),
            }
        }
        Self { shown, asked }
    }

    pub fn refresh(&self) -> bool {
        self.shown.is_outdated(bluetooth::around)
    }

    pub fn command(&self, window: Window, id: u16, notice: u16) {
        if let Some(asked) = &self.asked {
            return asked.command(id, notice);
        }
        if notice != 0 {
            return;
        }
        match (id, self.shown.device(id)) {
            (SEARCH, _) => bluetooth::search(window),
            (_, Some((device, false))) => bluetooth::start(window, Work::Pair, device),
            _ => {}
        }
    }
}
