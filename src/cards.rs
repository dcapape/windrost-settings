//! The network page: what each card is doing, its name and whether it is on.

use crate::category::{CHOICES, Category, DOMAIN};
use crate::native::Window;
use crate::netsh;
use crate::network::{Card, Cards, write_speed};
use crate::system;
use crate::window::{Builder, cb, field};
use std::cell::{Cell, RefCell};
use std::net::IpAddr;

const IS_ON: u16 = 210;
const NAME: u16 = 211;
const RENAME: u16 = 212;
const COPY: u16 = 213;
const RENEW: u16 = 214;
const CATEGORY: u16 = 215;
/// The first of those of `IN_WINDOWS`.
const MORE: u16 = 220;

/// What only Windows can do, and the page that does it.
const IN_WINDOWS: [(&str, &str); 6] = [
    ("Wi-Fi", "ms-settings:network-wifi"),
    ("VPN", "ms-settings:network-vpn"),
    ("Modo avión", "ms-settings:network-airplanemode"),
    ("Zona con cobertura", "ms-settings:network-mobilehotspot"),
    ("Uso de datos", "ms-settings:datausage"),
    ("Más opciones", "ms-settings:network"),
];

pub struct Page {
    cards: Cards,
    state: Window,
    is_on: Window,
    name: Window,
    rename: Window,
    category: Window,
    /// Its list only has the network of a domain. Nothing until it is filled.
    has_domain: Cell<Option<bool>>,
    short: Window,
    long: Window,
    gateway: Window,
    dns: Window,
    mac: Window,
    description: Window,
    traffic: Window,
    renew: Window,
    /// The card whose name is written.
    shown: RefCell<Option<(u32, String)>>,
    /// Someone is writing another name.
    is_dirty: Cell<bool>,
    is_filling: Cell<bool>,
}

impl Page {
    pub fn build(builder: &mut Builder) -> Self {
        let cards = Cards::build(builder);
        let state = builder.row("Estado", "");
        let is_on = builder.switch("Uso", IS_ON, "Habilitado");
        let name = builder.field("Nombre", NAME);
        let rename = builder.button_beside("Cambiar nombre", RENAME);
        let category = builder.choice("Perfil de red", CATEGORY);
        builder.note(
            "Cada red recuerda el suyo, y el firewall tiene reglas para cada uno. En casa, privada.",
        );
        builder.heading("Direcciones");
        let short = builder.row("Dirección IPv4", "");
        let long = builder.lines("Direcciones IPv6");
        let gateway = builder.lines("Puerta de enlace");
        let dns = builder.lines("Servidores DNS");
        let renew = builder.button("Renovar dirección", RENEW);
        builder.heading("Detalles");
        let mac = builder.row("Dirección física", "");
        let description = builder.row("Descripción", "");
        let traffic = builder.row("Datos", "");
        builder.button("Copiar", COPY);
        let page = Self {
            cards,
            state,
            is_on,
            name,
            rename,
            category,
            has_domain: Cell::new(None),
            short,
            long,
            gateway,
            dns,
            mac,
            description,
            traffic,
            renew,
            shown: RefCell::default(),
            is_dirty: Cell::new(false),
            is_filling: Cell::new(false),
        };
        if !system::is_mi_os() {
            builder.heading("En la Configuración de Windows");
            for (row, some) in IN_WINDOWS.chunks(3).enumerate() {
                let some = some.iter().enumerate();
                let buttons = some.map(|(at, (name, _))| (*name, MORE + (3 * row + at) as u16));
                builder.buttons(&buttons.collect::<Vec<_>>());
            }
        }
        page.refresh();
        page
    }

    pub fn refresh(&self) {
        if netsh::is_running() && self.shown.borrow().is_some() {
            return;
        }
        self.cards.refresh();
        self.show();
    }

    fn show(&self) {
        let card = self.cards.chosen();
        let has_card = card.is_some();
        let card = card.unwrap_or_default();
        self.state.set_text(&write_state(has_card, &card));
        self.is_on.enable(has_card);
        self.is_on.send(cb::SET_CHECK, card.is_on.into(), 0);
        self.show_category(Category::read(&card.guid).filter(|_| card.is_on));
        self.short
            .set_text(&write_addresses(&card, false).join(", "));
        self.long
            .set_text(&write_addresses(&card, true).join("\r\n"));
        self.gateway.set_text(&write_all(&card.gateways, "\r\n"));
        self.dns.set_text(&write_all(&card.dns, "\r\n"));
        self.mac.set_text(&card.mac);
        self.description.set_text(&card.description);
        self.traffic.set_text(&write_traffic(&card));
        self.renew.enable(card.is_on && card.is_automatic);
        let now = Some((card.index, card.name.clone()));
        let is_other = self.shown.borrow().as_ref() != now.as_ref();
        if is_other {
            self.is_filling.set(true);
            self.name.set_text(&card.name);
            self.is_filling.set(false);
            self.is_dirty.set(false);
            *self.shown.borrow_mut() = now;
        }
        self.name.enable(has_card);
        self.rename.enable(self.is_dirty.get());
    }

    fn show_category(&self, category: Option<Category>) {
        if self.category.send(cb::IS_OPEN, 0, 0) != 0 {
            return;
        }
        let is_domain = category == Some(Category::Domain);
        if self.has_domain.replace(Some(is_domain)) != Some(is_domain) {
            self.category.send(cb::RESET, 0, 0);
            let all = match is_domain {
                true => vec![DOMAIN],
                false => CHOICES.map(|one| one.1).into(),
            };
            for name in all {
                self.category.send_text(cb::ADD, name);
            }
        }
        let at = match is_domain {
            true => Some(0),
            false => CHOICES.iter().position(|one| Some(one.0) == category),
        };
        let at = at.unwrap_or(usize::MAX);
        if self.category.send(cb::GET_SELECTED, 0, 0) as usize != at {
            self.category.send(cb::SET_SELECTED, at, 0);
        }
        let can_change = category.is_some() && !is_domain;
        self.category.enable(can_change);
    }

    /// Until it ends, what else is asked for is not heeded.
    fn start(&self, window: Window, order: String) {
        self.state.set_text("Cambiando…");
        netsh::start(window, vec![order]);
    }

    pub fn command(&self, window: Window, id: u16, notice: u16) {
        let Some(card) = self.cards.chosen() else {
            return;
        };
        match id {
            Cards::ID if cb::has_chosen(notice) && self.cards.choose() => self.show(),
            CATEGORY if cb::has_chosen(notice) => {
                let at = self.category.send(cb::GET_SELECTED, 0, 0) as usize;
                let now = Category::read(&card.guid);
                if let Some((chosen, _)) = CHOICES.get(at)
                    && now.is_some_and(|now| now != *chosen && now != Category::Domain)
                {
                    self.start(window, chosen.order(&card.guid));
                }
            }
            NAME if notice == field::CHANGED && !self.is_filling.get() => {
                let new = self.name.text();
                self.is_dirty.set(new.trim() != card.name);
                self.rename
                    .enable(self.is_dirty.get() && !new.trim().is_empty());
            }
            // The click, which is zero.
            _ if notice != 0 => {}
            IS_ON => self.start(window, netsh::switch(&card.name, !card.is_on)),
            RENAME => {
                let new = self.name.text();
                let new = new.trim();
                if new.contains(|c: char| c.is_control() || r#"\/:*?"<>|"#.contains(c)) {
                    window.error("El nombre no puede tener ninguno de estos caracteres:\r\n\r\n\\ / : * ? \" < > |");
                    return;
                }
                self.is_dirty.set(false);
                self.start(window, netsh::rename(&card.name, new));
            }
            RENEW => self.start(window, netsh::renew(&card.name)),
            COPY => window.copy(&write_card(&card)),
            _ => {
                let more = IN_WINDOWS.get(usize::from(id.wrapping_sub(MORE)));
                if let Some((_, page)) = more {
                    window.open(page);
                }
            }
        }
    }

    /// What was asked for has ended, well or not.
    pub fn done(&self) {
        // The name is written again even if it is the same.
        self.shown.take();
        self.refresh();
    }
}

fn write_state(has_card: bool, card: &Card) -> String {
    match card {
        _ if !has_card => "No hay ningún adaptador de red".into(),
        Card { is_on: false, .. } => "Deshabilitado".into(),
        Card {
            is_connected: false,
            ..
        } => "Desconectado".into(),
        Card { speed: 0, .. } => "Conectado".into(),
        _ => format!("Conectado a {}", write_speed(card.speed)),
    }
}

fn write_addresses(card: &Card, is_long: bool) -> Vec<String> {
    let all = card.of(is_long).into_iter();
    all.map(|one| {
        let how = match is_long {
            false if card.is_automatic => ", automática",
            false => ", manual",
            true if one.is_manual => ", manual",
            true => "",
        };
        format!("{}/{}{how}", one.ip, one.length)
    })
    .collect()
}

fn write_all(all: &[IpAddr], between: &str) -> String {
    let all: Vec<String> = all.iter().map(IpAddr::to_string).collect();
    all.join(between)
}

/// The first megabyte is counted in kilobytes: this way it is seen that something is moving.
fn write_size(bytes: u64) -> String {
    match bytes {
        0..0x10_0000 => format!("{} KB", bytes.div_ceil(1024)),
        _ => system::size(bytes),
    }
}

fn write_traffic(card: &Card) -> String {
    let (received, sent) = (write_size(card.received), write_size(card.sent));
    format!("{received} recibidos, {sent} enviados")
}

/// What is copied.
fn write_card(card: &Card) -> String {
    let mut text = String::new();
    let mut add = |name: &str, value: &str| {
        if !value.is_empty() {
            text += &format!("{name}: {value}\r\n");
        }
    };
    add("Adaptador", &card.name);
    add("Estado", &write_state(true, card));
    add("Dirección IPv4", &write_addresses(card, false).join(", "));
    add("Direcciones IPv6", &write_addresses(card, true).join(", "));
    add("Puerta de enlace", &write_all(&card.gateways, ", "));
    add("Servidores DNS", &write_all(&card.dns, ", "));
    add("Dirección física", &card.mac);
    add("Descripción", &card.description);
    add("Datos", &write_traffic(card));
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::Address;

    #[test]
    fn a_card_in_writing() {
        let mut card = Card {
            name: "Ethernet".into(),
            is_on: true,
            is_connected: true,
            speed: 1_000_000_000,
            is_automatic: true,
            addresses: vec![
                Address {
                    ip: "fe80::1".parse().unwrap(),
                    length: 64,
                    is_manual: false,
                },
                Address {
                    ip: "2001:db8::1".parse().unwrap(),
                    length: 64,
                    is_manual: true,
                },
                Address {
                    ip: "10.0.0.2".parse().unwrap(),
                    length: 24,
                    is_manual: false,
                },
            ],
            ..Card::default()
        };
        let text = write_card(&card);
        assert!(text.contains("Estado: Conectado a 1 Gbps\r\n"));
        assert!(text.contains("Dirección IPv4: 10.0.0.2/24, automática\r\n"));
        assert!(text.contains("Direcciones IPv6: 2001:db8::1/64, manual, fe80::1/64\r\n"));
        assert!(!text.contains("Servidores"));
        card.is_on = false;
        assert_eq!(write_state(true, &card), "Deshabilitado");
    }
}
