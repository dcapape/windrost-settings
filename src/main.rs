//! The settings of the system, all in one window with plain controls. It works in Windows 10 and 11
//! and also in mi-os, so it only uses what they all have; what each one gives in its own way is in
//! `system.rs`, `zones.rs` and `region.rs`.

#![windows_subsystem = "windows"]

mod about;
mod clock;
mod formats;
mod manifest;
mod native;
mod region;
mod registry;
mod system;
mod taskbar;
mod window;
mod zones;

use native::Window;

const TITLE: &str = "Configuración";
const CLASS: &str = "WindrostSettings";

/// The pages, in the order of the list.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Clock,
    Region,
    Numbers,
    Money,
    About,
}

impl Page {
    const ALL: [Self; 5] = [
        Self::Clock,
        Self::Region,
        Self::Numbers,
        Self::Money,
        Self::About,
    ];

    fn title(self) -> &'static str {
        match self {
            Self::Clock => "Fecha y hora",
            Self::Region => "Región",
            Self::Numbers => "Números",
            Self::Money => "Moneda",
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
            "acerca" | "about" => Some(Self::About),
            _ => None,
        }
    }
}

fn main() {
    let asked = std::env::args().nth(1);
    let page = asked.and_then(|name| Page::parse(&name));
    if let Some(open) = Window::find(CLASS) {
        window::show_in(open, page);
        return;
    }
    native::start_controls();
    if !window::open(page.unwrap_or(Page::Clock)) {
        std::process::exit(1);
    }
    native::run_messages();
}

#[cfg(test)]
mod tests {
    use super::Page;

    #[test]
    fn pages_by_name() {
        assert_eq!(Page::parse("acerca"), Some(Page::About));
        assert_eq!(Page::parse("ms-settings:dateandtime"), Some(Page::Clock));
        assert_eq!(Page::parse("MS-Settings:About"), Some(Page::About));
        assert_eq!(Page::parse("Región"), Some(Page::Region));
        assert_eq!(Page::parse("ms-settings:"), None);
        assert_eq!(Page::parse("sonido"), None);
    }
}
