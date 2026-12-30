//! The settings of the system, all in one window with plain controls. It works in Windows 10 and 11
//! and also in mi-os, so it only uses what they all have; what each one gives in its own way is in
//! `system.rs`, `zones.rs` and `region.rs`.

#![windows_subsystem = "windows"]

mod about;
mod address;
mod cards;
mod clock;
mod formats;
mod manifest;
mod native;
mod netsh;
mod network;
mod proxy;
mod region;
mod registry;
mod sound;
mod system;
mod taskbar;
mod tree;
mod volume;
mod window;
mod zones;

use native::Window;

const TITLE: &str = "Configuración";
const CLASS: &str = "WindrostSettings";

/// The pages, in the order of the tree.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Clock,
    Region,
    Numbers,
    Money,
    Network,
    Short,
    Long,
    Proxy,
    Sound,
    Programs,
    About,
}

impl Page {
    const ALL: [Self; 11] = [
        Self::Clock,
        Self::Region,
        Self::Numbers,
        Self::Money,
        Self::Network,
        Self::Short,
        Self::Long,
        Self::Proxy,
        Self::Sound,
        Self::Programs,
        Self::About,
    ];

    /// The one it is inside of.
    fn parent(self) -> Option<Self> {
        match self {
            Self::Numbers | Self::Money => Some(Self::Region),
            Self::Short | Self::Long | Self::Proxy => Some(Self::Network),
            Self::Programs => Some(Self::Sound),
            Self::Clock | Self::Region | Self::Network | Self::Sound | Self::About => None,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Clock => "Fecha y hora",
            Self::Region => "Región",
            Self::Numbers => "Números",
            Self::Money => "Moneda",
            Self::Network => "Red",
            Self::Short => "IPv4",
            Self::Long => "IPv6",
            Self::Proxy => "Proxy",
            Self::Sound => "Sonido",
            Self::Programs => "Programas",
            Self::About => "Acerca de",
        }
    }

    /// Its code in "Segoe MDL2 Assets", which Windows 10, Windows 11 and mi-os have.
    fn icon(self) -> char {
        match self {
            Self::Clock => '\u{E823}',
            Self::Region => '\u{E774}',
            Self::Numbers => '\u{E8EF}',
            Self::Money => '\u{E8C7}',
            Self::Network => '\u{E839}',
            Self::Short | Self::Long => '\u{E968}',
            Self::Proxy => '\u{E774}',
            Self::Sound => '\u{E767}',
            Self::Programs => '\u{E9E9}',
            Self::About => '\u{E946}',
        }
    }

    /// By its own name or by the address Windows gives that page.
    fn parse(name: &str) -> Option<Self> {
        let name = name.trim().to_lowercase();
        match name.strip_prefix("ms-settings:").unwrap_or(&name) {
            "hora" | "dateandtime" => Some(Self::Clock),
            "region" | "región" | "regionlanguage" | "regionformatting" => Some(Self::Region),
            "numeros" | "números" => Some(Self::Numbers),
            "moneda" => Some(Self::Money),
            "red"
            | "network"
            | "network-status"
            | "network-ethernet"
            | "network-advancedsettings" => Some(Self::Network),
            "ipv4" => Some(Self::Short),
            "ipv6" => Some(Self::Long),
            "proxy" | "network-proxy" => Some(Self::Proxy),
            "sonido"
            | "sound"
            | "sound-devices"
            | "sound-defaultoutputproperties"
            | "sound-defaultinputproperties" => Some(Self::Sound),
            "programas" | "apps-volume" => Some(Self::Programs),
            "acerca" | "about" => Some(Self::About),
            _ => None,
        }
    }
}

fn main() {
    let asked = std::env::args().nth(1);
    if asked.as_deref() == Some(netsh::APPLY) {
        let orders = std::env::args().nth(2).unwrap_or_default();
        std::process::exit(if netsh::apply(&orders) { 0 } else { 1 });
    }
    let page = asked.and_then(|name| Page::parse(&name));
    if let Some(open) = Window::find(CLASS) {
        window::show_in(open, page);
        return;
    }
    native::start_controls();
    if !window::open(page.unwrap_or(Page::Clock)) {
        std::process::exit(1);
    }
    native::run_messages(window::show_focused);
}

#[cfg(test)]
mod tests {
    use super::Page;

    #[test]
    fn parents_go_first() {
        for (at, page) in Page::ALL.iter().enumerate() {
            let parent = page.parent();
            assert!(parent.is_none_or(|parent| Page::ALL[..at].contains(&parent)));
        }
    }

    #[test]
    fn pages_by_name() {
        assert_eq!(Page::parse("acerca"), Some(Page::About));
        assert_eq!(Page::parse("ms-settings:dateandtime"), Some(Page::Clock));
        assert_eq!(Page::parse("MS-Settings:About"), Some(Page::About));
        assert_eq!(Page::parse("Región"), Some(Page::Region));
        assert_eq!(Page::parse("ms-settings:network-proxy"), Some(Page::Proxy));
        assert_eq!(Page::parse("red"), Some(Page::Network));
        assert_eq!(Page::parse("ms-settings:"), None);
        assert_eq!(Page::parse("sonido"), Some(Page::Sound));
        assert_eq!(Page::parse("ms-settings:sound"), Some(Page::Sound));
        assert_eq!(Page::parse("pantalla"), None);
    }
}
