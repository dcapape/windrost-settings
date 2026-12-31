//! The IPv4 and IPv6 pages: the address of a card and whom it asks for names, chosen by hand or left
//! to the network.

use crate::native::Window;
use crate::netsh::{self, Wanted, read_mask, write_mask};
use crate::network::Cards;
use crate::window::{Builder, cb, field};
use std::cell::{Cell, RefCell};
use std::net::IpAddr;

const HOW: u16 = 210;
const ADDRESS: u16 = 211;
const LENGTH: u16 = 212;
const GATEWAY: u16 = 213;
const HOW_DNS: u16 = 214;
const FIRST: u16 = 215;
const SECOND: u16 = 216;
const SAVE: u16 = 217;

fn write(ip: Option<IpAddr>) -> String {
    ip.map(|ip| ip.to_string()).unwrap_or_default()
}

pub struct Page {
    is_long: bool,
    cards: Cards,
    how: Window,
    address: Window,
    length: Window,
    gateway: Window,
    how_dns: Window,
    dns: [Window; 2],
    save: Window,
    /// The card and what it had when it was written here.
    shown: RefCell<Option<(u32, Wanted)>>,
    /// Someone has changed something and has not saved it.
    is_dirty: Cell<bool>,
    is_saving: Cell<bool>,
    is_filling: Cell<bool>,
}

impl Page {
    pub fn build(builder: &mut Builder, is_long: bool) -> Self {
        let cards = Cards::build(builder);
        let choice = |builder: &mut Builder, name, id, options: [&str; 2]| {
            let choice = builder.choice(name, id);
            for option in options {
                choice.send_text(cb::ADD, option);
            }
            choice
        };
        let automatic = match is_long {
            true => "Automática",
            false => "Automática (DHCP)",
        };
        let page = Self {
            is_long,
            cards,
            how: choice(builder, "Dirección", HOW, [automatic, "Manual"]),
            address: builder.field("Dirección IP", ADDRESS),
            length: match is_long {
                true => builder.field("Longitud del prefijo", LENGTH),
                false => builder.field("Máscara de subred", LENGTH),
            },
            gateway: builder.field("Puerta de enlace", GATEWAY),
            how_dns: choice(
                builder,
                "Servidores DNS",
                HOW_DNS,
                ["Automáticos", "Manual"],
            ),
            dns: [
                builder.field("DNS preferido", FIRST),
                builder.field("DNS alternativo", SECOND),
            ],
            save: builder.button("Guardar", SAVE),
            shown: RefCell::default(),
            is_dirty: Cell::new(false),
            is_saving: Cell::new(false),
            is_filling: Cell::new(false),
        };
        page.refresh();
        page
    }

    pub fn refresh(&self) {
        if netsh::is_running() && self.shown.borrow().is_some() {
            return;
        }
        self.cards.refresh();
        let card = self.cards.chosen();
        let now = card.map(|card| (card.index, Wanted::of(&card, self.is_long)));
        // What someone is writing is not touched, unless it is another card.
        let is_same_card = {
            let shown = self.shown.borrow();
            shown.as_ref().map(|shown| shown.0) == now.as_ref().map(|now| now.0)
        };
        if self.is_dirty.get() && is_same_card {
            return;
        }
        // The automatic values may have changed even if what is chosen has not.
        self.fill();
        *self.shown.borrow_mut() = now;
    }

    /// Writes the address the card has, or room for another one. The IPv6 ones chosen by hand are
    /// added to the automatic ones, so these are not where to start from.
    fn fill_address(&self, is_manual: bool) {
        let card = self.cards.chosen().unwrap_or_default();
        let now = Wanted::of(&card, self.is_long).address;
        let used = card.of(self.is_long).first().copied();
        let used = used.map(|used| (used.ip, used.length, card.gateway(self.is_long)));
        let one = match now {
            Some(_) if is_manual => now,
            _ if is_manual && self.is_long => None,
            _ => used,
        };
        let length = match one {
            Some((_, length, _)) if self.is_long => length.to_string(),
            Some((_, length, _)) => write_mask(length),
            None if is_manual && self.is_long => "64".into(),
            None => String::new(),
        };
        self.is_filling.set(true);
        self.address.set_text(&write(one.map(|one| one.0)));
        self.length.set_text(&length);
        self.gateway.set_text(&write(one.and_then(|one| one.2)));
        self.is_filling.set(false);
    }

    /// Writes what the card has.
    fn fill(&self) {
        let card = self.cards.chosen().unwrap_or_default();
        let now = Wanted::of(&card, self.is_long);
        self.fill_address(now.address.is_some());
        let own = card.dns.iter().filter(|ip| ip.is_ipv6() == self.is_long);
        let own: Vec<IpAddr> = match now.dns.is_empty() {
            true => own.copied().collect(),
            false => now.dns.clone(),
        };
        self.is_filling.set(true);
        for (at, control) in self.dns.iter().enumerate() {
            control.set_text(&write(own.get(at).copied()));
        }
        for (choice, is_manual) in [
            (self.how, now.address.is_some()),
            (self.how_dns, !now.dns.is_empty()),
        ] {
            if choice.send(cb::IS_OPEN, 0, 0) == 0 {
                choice.send(cb::SET_SELECTED, is_manual.into(), 0);
            }
        }
        self.is_filling.set(false);
        self.is_dirty.set(false);
        self.enable();
    }

    fn is_manual(&self, choice: Window) -> bool {
        choice.send(cb::GET_SELECTED, 0, 0) == 1
    }

    /// Only what makes sense can be written.
    fn enable(&self) {
        // What a card that is off has cannot be read, nor changed in Windows.
        let is_on = self.cards.chosen().is_some_and(|card| card.is_on);
        let is_manual = self.is_manual(self.how);
        self.how.enable(is_on);
        for control in [self.address, self.length, self.gateway] {
            control.enable(is_on && is_manual);
            control.set_visible(is_manual);
        }
        // Without DHCP, nobody says whom to ask.
        let is_choice = self.is_long || !is_manual;
        self.how_dns.enable(is_on && is_choice);
        self.how_dns.set_visible(is_choice);
        for control in self.dns {
            control.set_visible(self.is_manual(self.how_dns));
            control.enable(is_on && self.is_manual(self.how_dns));
        }
        self.save.enable(is_on && self.is_dirty.get());
    }

    pub fn command(&self, window: Window, id: u16, notice: u16) {
        if self.is_filling.get() {
            return;
        }
        match id {
            Cards::ID if cb::has_chosen(notice) && self.cards.choose() => {
                self.is_dirty.set(false);
                self.refresh();
            }
            HOW | HOW_DNS if cb::has_chosen(notice) => {
                if id == HOW && self.is_long {
                    self.fill_address(self.is_manual(self.how));
                }
                if !self.is_long && self.is_manual(self.how) {
                    self.how_dns.send(cb::SET_SELECTED, 1, 0);
                }
                self.look_for_changes();
            }
            ADDRESS | LENGTH | GATEWAY | FIRST | SECOND if notice == field::CHANGED => {
                self.look_for_changes();
            }
            SAVE if notice == 0 => {
                if let Err(problem) = self.save(window) {
                    window.error(&problem);
                }
            }
            _ => {}
        }
    }

    fn look_for_changes(&self) {
        let shown = self.shown.borrow();
        let is_same = match (&*shown, self.read()) {
            (Some((_, shown)), Ok(wanted)) => *shown == wanted,
            _ => false,
        };
        self.is_dirty.set(!is_same);
        self.enable();
    }

    /// What is written, or what is wrong with it.
    fn read(&self) -> Result<Wanted, String> {
        let version = if self.is_long { "IPv6" } else { "IPv4" };
        let read = |control: Window, name: &str| -> Result<Option<IpAddr>, String> {
            let text = control.text();
            let text = text.trim();
            if text.is_empty() {
                return Ok(None);
            }
            let ip = text.parse::<IpAddr>().ok();
            let ip = ip.filter(|ip| ip.is_ipv6() == self.is_long && !ip.is_unspecified());
            let ip = ip.ok_or(format!(
                "«{text}» no es una dirección {version} válida ({name})."
            ));
            ip.map(Some)
        };
        let mut wanted = Wanted::default();
        if self.is_manual(self.how) {
            let ip = read(self.address, "dirección IP")?.ok_or("Falta la dirección IP.")?;
            let text = self.length.text();
            let length = match self.is_long {
                true => {
                    let length = text.trim().trim_start_matches('/').parse().ok();
                    length.filter(|length| (1..=128).contains(length))
                }
                false => read_mask(&text),
            };
            let length = length.ok_or(match self.is_long {
                true => "La longitud del prefijo va de 1 a 128. La normal es 64.",
                false => "La máscara de subred no es válida. La más normal es 255.255.255.0.",
            })?;
            let gateway = read(self.gateway, "puerta de enlace")?;
            wanted.address = Some((ip, length, gateway));
        }
        if self.is_manual(self.how_dns) {
            for (control, name) in [(self.dns[0], "DNS preferido"), (self.dns[1], "alternativo")] {
                wanted.dns.extend(read(control, name)?);
            }
            if wanted.dns.is_empty() && self.is_long {
                return Err("Falta el servidor DNS preferido.".into());
            }
        }
        Ok(wanted)
    }

    fn save(&self, window: Window) -> Result<(), String> {
        let wanted = self.read()?;
        let Some(card) = self.cards.chosen() else {
            return Ok(());
        };
        let now = Wanted::of(&card, self.is_long);
        let orders = netsh::changes(&card.name, self.is_long, &now, &wanted);
        if orders.is_empty() {
            self.is_dirty.set(false);
            self.refresh();
            return Ok(());
        }
        self.is_saving.set(true);
        self.save.enable(false);
        netsh::start(window, orders);
        Ok(())
    }

    /// What was asked for has ended. If it has gone wrong, what is written stays.
    pub fn done(&self, is_right: bool) {
        if self.is_saving.replace(false) && is_right {
            self.is_dirty.set(false);
        }
        self.refresh();
        self.enable();
    }
}
