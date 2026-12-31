//! The page of the wifi networks.

use crate::native::Window;
use crate::wifi::{self, Around, Entry, Network, Power, Security, State, Work};
use crate::window::{Builder, cb, field};
use std::cell::RefCell;

const IS_ON: u16 = 210;
const SEARCH: u16 = 211;
const HIDDEN: u16 = 212;
const NAME: u16 = 213;
const SECURITY: u16 = 214;
const PASSWORD: u16 = 215;
const IS_VISIBLE: u16 = 216;
const IS_AUTOMATIC: u16 = 217;
const YES: u16 = 218;
const NO: u16 = 219;
/// The first of the buttons of the networks: two for each one, and then those that are far.
const NETWORKS: u16 = 300;

/// The ways of protecting a hidden network, which does not say its own.
const WAYS: [(&str, Security); 3] = [
    ("WPA2", Security::Password),
    ("WPA3", Security::Modern),
    ("Abierta", Security::Open),
];

/// What is written to go into a network.
struct Form {
    /// Nothing if it is hidden.
    network: Option<Network>,
    name: Option<Window>,
    security: Option<Window>,
    password: Option<Window>,
    is_visible: Option<Window>,
    is_automatic: Window,
    yes: Window,
}

impl Form {
    fn build(builder: &mut Builder, network: Option<Network>) -> Self {
        let (mut name, mut security) = (None, None);
        match &network {
            Some(network) => _ = builder.row("Conectar a", &network.name()),
            None => {
                name = Some(builder.field("Nombre de la red", NAME));
                let ways = builder.choice("Seguridad", SECURITY);
                for (way, _) in WAYS {
                    ways.send_text(cb::ADD, way);
                }
                ways.send(cb::SET_SELECTED, 0, 0);
                security = Some(ways);
            }
        }
        let is_open = |one: &Network| one.security == Security::Open;
        let (mut password, mut is_visible) = (None, None);
        if network.as_ref().is_some_and(is_open) {
            builder.note("Red abierta: otras personas pueden ver la información que envías.");
        } else {
            password = Some(builder.password("Contraseña", PASSWORD));
            let check = builder.check("", IS_VISIBLE);
            check.set_text("Mostrar la contraseña");
            is_visible = Some(check);
        }
        let is_automatic = builder.check("", IS_AUTOMATIC);
        is_automatic.set_text("Conectar automáticamente");
        is_automatic.send(cb::SET_CHECK, 1, 0);
        let yes = builder.buttons(&[("Conectar", YES), ("Cancelar", NO)])[0];
        if let Some(first) = name.or(password) {
            first.focus();
        }
        let form = Self {
            network,
            name,
            security,
            password,
            is_visible,
            is_automatic,
            yes,
        };
        form.check();
        form
    }

    fn entry(&self) -> Entry {
        let (id, security) = match &self.network {
            Some(network) => (network.id.clone(), network.security),
            None => {
                let name = self.name.map_or(String::new(), Window::text);
                let chosen = self
                    .security
                    .map(|ways| ways.send(cb::GET_SELECTED, 0, 0) as usize);
                let way = chosen.and_then(|chosen| WAYS.get(chosen));
                (name.into(), way.map_or(Security::Other, |way| way.1))
            }
        };
        Entry {
            id,
            security,
            password: match security {
                Security::Open => String::new(),
                _ => self.password.map_or(String::new(), Window::text),
            },
            is_automatic: self.is_automatic.send(cb::GET_CHECK, 0, 0) != 0,
            is_hidden: self.network.is_none(),
        }
    }

    /// Only with everything well written can it be tried.
    fn check(&self) {
        const LONGEST: usize = 32;
        let entry = self.entry();
        let is_name = (1..=LONGEST).contains(&entry.id.len());
        self.yes.enable(is_name && entry.is_password());
        if let Some(password) = self.password {
            password.enable(entry.security != Security::Open);
        }
    }

    fn show_password(&self) {
        let (Some(password), Some(check)) = (self.password, self.is_visible) else {
            return;
        };
        password.show_password(check.send(cb::GET_CHECK, 0, 0) != 0);
    }
}

/// What is asked for. It stays while the page is built again.
#[derive(Clone, PartialEq)]
enum Asking {
    Nothing,
    Password(Network),
    Hidden,
}

pub struct Page {
    power: Power,
    state: State,
    around: Around,
    is_on: Option<Window>,
    form: Option<Form>,
    next: RefCell<Asking>,
}

impl Page {
    /// `before` is what was there, if it was this same page.
    pub fn build(builder: &mut Builder, before: Option<Self>) -> Self {
        let power = wifi::power();
        if before.is_none() && power == Power::On {
            wifi::search(builder.window());
        }
        let asking = before.map_or(Asking::Nothing, |page| page.next.into_inner());
        let mut page = Self {
            power,
            state: wifi::state(),
            around: match power {
                Power::On => Around::now(),
                _ => Around::default(),
            },
            is_on: None,
            form: None,
            next: RefCell::new(asking.clone()),
        };
        if power == Power::Missing {
            builder.empty(
                crate::Page::Wifi.icon(),
                "No hay ninguna tarjeta wifi",
                "Las redes disponibles aparecerán al conectar una.",
            );
            return page;
        }
        let is_on = builder.switch("Wi-Fi", IS_ON, "Activado");
        is_on.send(cb::SET_CHECK, (power == Power::On).into(), 0);
        is_on.enable(page.state.working.is_none());
        page.is_on = Some(is_on);
        if power == Power::Off {
            page.next.replace(Asking::Nothing);
            return page;
        }
        match asking {
            Asking::Nothing => page.build_list(builder),
            Asking::Password(network) => page.form = Some(Form::build(builder, Some(network))),
            Asking::Hidden => page.form = Some(Form::build(builder, None)),
        }
        page
    }

    fn build_list(&self, builder: &mut Builder) {
        let is_free = self.state.working.is_none();
        if let Some(Work::Enter(entry)) = &self.state.working
            && entry.is_hidden
        {
            let name = String::from_utf8_lossy(&entry.id);
            builder.row(&name, "Conectando…");
        }
        for (index, network) in self.around.networks.iter().enumerate() {
            let id = NETWORKS + 2 * index as u16;
            let mut buttons = Vec::new();
            if network.is_connected {
                buttons.push(("Desconectar", id));
            } else if network.security != Security::Other {
                buttons.push(("Conectar", id));
            }
            if network.profile.is_some() {
                buttons.push(("Olvidar", id + 1));
            }
            let security = network.security.name();
            let state = match (self.work(network), network.is_connected) {
                (Some(work), _) => work.into(),
                (None, true) => format!("Conectado, {} %", network.quality),
                (None, false) => format!("{security}, {} %", network.quality),
            };
            for button in builder
                .row_with_buttons(&network.name(), &state, &buttons)
                .1
            {
                button.enable(is_free);
            }
        }
        if self.around.networks.is_empty() && !self.state.is_searching {
            builder.note("No se ha encontrado ninguna red.");
        }
        if self.state.is_searching {
            builder.note("Buscando redes…");
        }
        let buttons = [("Buscar otra vez", SEARCH), ("Red oculta", HIDDEN)];
        let added = builder.buttons(&buttons);
        added[0].enable(!self.state.is_searching);
        added[1].enable(is_free);
        if !self.around.far.is_empty() {
            builder.heading("Otras redes conocidas");
        }
        for (index, name) in self.around.far.iter().enumerate() {
            let id = self.first_far() + index as u16;
            let state = match &self.state.working {
                Some(Work::Connect(profile)) if profile == name => "Conectando…",
                Some(Work::Forget(profile)) if profile == name => "Quitando…",
                _ => "",
            };
            // The hidden ones only answer when they are called.
            let buttons = [("Conectar", id + self.far_count()), ("Olvidar", id)];
            for button in builder.row_with_buttons(name, state, &buttons).1 {
                button.enable(is_free);
            }
        }
    }

    fn first_far(&self) -> u16 {
        NETWORKS + 2 * self.around.networks.len() as u16
    }

    fn far_count(&self) -> u16 {
        self.around.far.len() as u16
    }

    /// What is being done with a network.
    fn work(&self, network: &Network) -> Option<&'static str> {
        match self.state.working.as_ref()? {
            Work::Connect(profile) if network.profile.as_ref() == Some(profile) => {
                Some("Conectando…")
            }
            Work::Enter(entry)
                if (&entry.id, entry.security) == (&network.id, network.security) =>
            {
                Some("Conectando…")
            }
            Work::Forget(profile) if network.profile.as_ref() == Some(profile) => Some("Quitando…"),
            Work::Disconnect if network.is_connected => Some("Desconectando…"),
            _ => None,
        }
    }

    /// Says whether what it shows is no longer so.
    pub fn refresh(&self) -> bool {
        let power = wifi::power();
        if power != self.power {
            return true;
        }
        // What is being written would be lost.
        if self.form.is_some() || power != Power::On {
            return false;
        }
        wifi::state() != self.state || !self.around.is_like(&Around::now())
    }

    /// Says whether it has to be built again.
    pub fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        if let Some(form) = &self.form {
            match (id, notice) {
                (NAME | PASSWORD, field::CHANGED) => form.check(),
                (SECURITY, notice) if cb::has_chosen(notice) => form.check(),
                (IS_VISIBLE, 0) => form.show_password(),
                (YES, 0) => {
                    self.next.replace(Asking::Nothing);
                    wifi::start(window, Work::Enter(form.entry()));
                    return true;
                }
                (NO, 0) => {
                    self.next.replace(Asking::Nothing);
                    return true;
                }
                _ => {}
            }
        }
        if notice != 0 {
            return false;
        }
        match id {
            IS_ON => {
                let is_on = self.is_on.map(|check| check.send(cb::GET_CHECK, 0, 0) != 0);
                wifi::start(window, Work::Turn(is_on == Some(true)));
            }
            SEARCH => {
                wifi::search(window);
                return true;
            }
            HIDDEN => {
                self.next.replace(Asking::Hidden);
                return true;
            }
            _ if self.form.is_none() && id >= NETWORKS => return self.press(window, id),
            _ => {}
        }
        false
    }

    /// One of the buttons of the networks.
    fn press(&self, window: Window, id: u16) -> bool {
        if let Some(index) = id.checked_sub(self.first_far()).map(usize::from) {
            let far = &self.around.far;
            if let Some(name) = far.get(index) {
                wifi::start(window, Work::Forget(name.clone()));
            } else if let Some(name) = far.get(index - far.len()) {
                wifi::start(window, Work::Connect(name.clone()));
            }
            return false;
        }
        let index = id - NETWORKS;
        let network = &self.around.networks[usize::from(index / 2)];
        let work = match (index % 2 == 1, network.is_connected, &network.profile) {
            (true, _, Some(profile)) => Work::Forget(profile.clone()),
            (false, true, _) => Work::Disconnect,
            (false, false, Some(profile)) => Work::Connect(profile.clone()),
            (false, false, None) => {
                self.next.replace(Asking::Password(network.clone()));
                return true;
            }
            (true, _, None) => return false,
        };
        wifi::start(window, work);
        false
    }
}
