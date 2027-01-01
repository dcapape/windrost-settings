//! The settings of the system, all in one window with plain controls. It works in Windows 10 and 11
//! and also in windrost, so it only uses what they all have; what each one gives in its own way is in
//! `system.rs`, `zones.rs` and `region.rs`.

#![windows_subsystem = "windows"]

mod about;
mod address;
mod apps;
mod bar;
mod bluetooth;
mod cards;
mod category;
mod clock;
mod com;
mod devices;
mod display;
mod drawing;
mod explorer;
mod formats;
mod grid;
mod keyboard;
mod languages;
mod look;
mod manifest;
mod memory;
mod mouse;
mod native;
mod netsh;
mod network;
mod personal;
mod proxy;
mod region;
mod registry;
mod screen;
mod search;
mod shape;
mod sound;
mod system;
mod taskbar;
mod themes;
mod thumbs;
mod tree;
mod typing;
mod volume;
mod wifi;
mod window;
#[cfg(test)]
mod windows_tests;
mod wireless;
mod zones;

use native::Window;
use std::sync::OnceLock;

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
    Wifi,
    Short,
    Long,
    Proxy,
    Bluetooth,
    NewDevice,
    Display,
    Night,
    Tint,
    Personal,
    Background,
    Colors,
    Desktop,
    Start,
    Pointer,
    Taskbar,
    Sound,
    Programs,
    Keyboard,
    Layouts,
    Aids,
    Mouse,
    Languages,
    Apps,
    System,
    About,
}

impl Page {
    const ALL: [Self; 31] = [
        Self::Clock,
        Self::Region,
        Self::Numbers,
        Self::Money,
        Self::Languages,
        Self::Network,
        Self::Wifi,
        Self::Short,
        Self::Long,
        Self::Proxy,
        Self::Bluetooth,
        Self::NewDevice,
        Self::Display,
        Self::Night,
        Self::Tint,
        Self::Personal,
        Self::Background,
        Self::Colors,
        Self::Desktop,
        Self::Start,
        Self::Pointer,
        Self::Taskbar,
        Self::Sound,
        Self::Programs,
        Self::Keyboard,
        Self::Layouts,
        Self::Aids,
        Self::Mouse,
        Self::Apps,
        Self::System,
        Self::About,
    ];

    /// The row of the tree that has to be open to see it: its parent or itself.
    pub fn branch(self) -> Self {
        self.parent().unwrap_or(self)
    }

    /// The one it is inside of.
    fn parent(self) -> Option<Self> {
        match self {
            Self::Numbers | Self::Money => Some(Self::Region),
            Self::Wifi | Self::Short | Self::Long | Self::Proxy => Some(Self::Network),
            Self::NewDevice => Some(Self::Bluetooth),
            Self::Night | Self::Tint => Some(Self::Display),
            Self::Background
            | Self::Colors
            | Self::Desktop
            | Self::Start
            | Self::Pointer
            | Self::Taskbar => Some(Self::Personal),
            Self::Programs => Some(Self::Sound),
            Self::Layouts | Self::Aids => Some(Self::Keyboard),
            Self::About => Some(Self::System),
            Self::Clock
            | Self::Region
            | Self::Network
            | Self::Bluetooth
            | Self::Display
            | Self::Personal
            | Self::Sound
            | Self::Keyboard
            | Self::Mouse
            | Self::Languages
            | Self::Apps
            | Self::System => None,
        }
    }

    /// Those of this system. Windows only lets its own window change the night light and the tint:
    /// there, the page of the screen has the buttons that open it. It is the same with adding a
    /// Bluetooth device and with the wifi networks.
    fn shown() -> &'static [Self] {
        static SHOWN: OnceLock<Vec<Page>> = OnceLock::new();
        SHOWN.get_or_init(|| {
            let is_mi_os = system::is_mi_os();
            let is_own = |page: &Self| {
                use Page::{NewDevice, Night, Tint, Wifi};
                matches!(page, Night | Tint | NewDevice | Wifi)
            };
            let is_shown = |page: &Self| is_mi_os || !is_own(page);
            Self::ALL.into_iter().filter(is_shown).collect()
        })
    }

    /// Its place in the tree. If it is not there, that of the one it would be inside of.
    fn row(self) -> usize {
        let place = |page: Self| Self::shown().iter().position(|&other| other == page);
        place(self)
            .or_else(|| place(self.parent()?))
            .unwrap_or_default()
    }

    fn title(self) -> &'static str {
        match self {
            Self::Clock => "Fecha y hora",
            Self::Region => "Región",
            Self::Numbers => "Números",
            Self::Money => "Moneda",
            Self::Network => "Red",
            Self::Wifi => "Wi-Fi",
            Self::Short => "IPv4",
            Self::Long => "IPv6",
            Self::Proxy => "Proxy",
            Self::Bluetooth => "Bluetooth",
            Self::NewDevice => "Agregar dispositivo",
            Self::Display => "Pantalla",
            Self::Night => "Luz nocturna",
            Self::Tint => "Tono",
            Self::Personal => "Personalización",
            Self::Background => "Fondo",
            Self::Colors => "Colores",
            Self::Desktop => "Escritorio",
            Self::Start => "Inicio",
            Self::Pointer => "Puntero",
            Self::Taskbar => "Barra de tareas",
            Self::Sound => "Sonido",
            Self::Programs => "Programas",
            Self::Keyboard => "Teclado",
            Self::Layouts => "Distribuciones",
            Self::Aids => "Accesibilidad",
            Self::Mouse => "Ratón",
            Self::Languages => "Idioma",
            Self::Apps => "Aplicaciones",
            Self::System => "Sistema",
            Self::About => "Acerca de",
        }
    }

    /// Its code in "Segoe MDL2 Assets", which Windows 10, Windows 11 and windrost have.
    fn icon(self) -> char {
        match self {
            Self::Clock => '\u{E823}',
            Self::Region => '\u{E774}',
            Self::Numbers => '\u{E8EF}',
            Self::Money => '\u{E8C7}',
            Self::Network => '\u{E839}',
            Self::Wifi => '\u{E701}',
            Self::Short | Self::Long => '\u{E968}',
            Self::Proxy => '\u{E774}',
            Self::Bluetooth => '\u{E702}',
            Self::NewDevice => '\u{E710}',
            Self::Display => '\u{E7F4}',
            Self::Night => '\u{E708}',
            Self::Tint => '\u{E790}',
            Self::Personal => '\u{E771}',
            Self::Background => '\u{E91B}',
            Self::Colors => '\u{E790}',
            Self::Desktop => '\u{E8A9}',
            Self::Start => '\u{E80F}',
            Self::Pointer => '\u{E7C9}',
            Self::Taskbar => '\u{E90E}',
            Self::Sound => '\u{E767}',
            Self::Programs => '\u{E9E9}',
            Self::Keyboard => '\u{E765}',
            Self::Layouts => '\u{E92E}',
            Self::Aids => '\u{E776}',
            Self::Mouse => '\u{E962}',
            Self::Languages => '\u{F2B7}',
            Self::Apps => '\u{E71D}',
            Self::System => '\u{E977}',
            Self::About => '\u{E946}',
        }
    }

    /// By its own name or by the address Windows gives that page.
    fn parse(name: &str) -> Option<Self> {
        let name = name.trim().to_lowercase();
        match name.strip_prefix("ms-settings:").unwrap_or(&name) {
            "hora" | "dateandtime" => Some(Self::Clock),
            "region" | "región" | "regionformatting" => Some(Self::Region),
            "numeros" | "números" => Some(Self::Numbers),
            "moneda" => Some(Self::Money),
            "red"
            | "network"
            | "network-status"
            | "network-ethernet"
            | "network-advancedsettings" => Some(Self::Network),
            "wifi" | "wi-fi" | "network-wifi" | "network-wifisettings" => Some(Self::Wifi),
            "ipv4" => Some(Self::Short),
            "ipv6" => Some(Self::Long),
            "proxy" | "network-proxy" => Some(Self::Proxy),
            "bluetooth" | "connecteddevices" => Some(Self::Bluetooth),
            "agregar" => Some(Self::NewDevice),
            "pantalla"
            | "display"
            | "display-advanced"
            | "screenrotation"
            | "easeofaccess-display" => Some(Self::Display),
            "luz" | "nightlight" => Some(Self::Night),
            "tono" | "easeofaccess-colorfilter" => Some(Self::Tint),
            "personalizacion" | "personalización" | "temas" | "personalization" | "themes" => {
                Some(Self::Personal)
            }
            "fondo" | "personalization-background" => Some(Self::Background),
            "colores" | "colors" | "personalization-colors" => Some(Self::Colors),
            "escritorio" => Some(Self::Desktop),
            "inicio" | "personalization-start" | "personalization-start-places" => {
                Some(Self::Start)
            }
            "puntero"
            | "easeofaccess-mousepointer"
            | "easeofaccess-cursorandpointersize"
            | "easeofaccess-cursor" => Some(Self::Pointer),
            "barra" | "taskbar" => Some(Self::Taskbar),
            "sonido"
            | "sound"
            | "sound-devices"
            | "sound-defaultoutputproperties"
            | "sound-defaultinputproperties" => Some(Self::Sound),
            "programas" | "apps-volume" => Some(Self::Programs),
            "teclado" | "keyboard" | "typing" | "devicestyping" => Some(Self::Keyboard),
            "idioma" | "idiomas" | "language" | "regionlanguage" => Some(Self::Languages),
            "distribuciones" | "keyboard-advanced" => Some(Self::Layouts),
            "accesibilidad" | "easeofaccess-keyboard" => Some(Self::Aids),
            "raton" | "ratón" | "panel" | "mousetouchpad" | "devices-touchpad" => {
                Some(Self::Mouse)
            }
            "aplicaciones" | "desinstalar" | "apps" | "appsfeatures" | "installed-apps" => {
                Some(Self::Apps)
            }
            "sistema" | "memoria" | "system" | "advancedsystemsettings" => Some(Self::System),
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
    if system::has_opened_updated() {
        return;
    }
    native::use_dark_colors();
    native::start_controls();
    if !window::open(page.unwrap_or(Page::Clock)) {
        std::process::exit(1);
    }
    native::run_messages(window::is_handled, window::show_focused);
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
        assert_eq!(Page::parse("pantalla"), Some(Page::Display));
        assert_eq!(Page::parse("ms-settings:nightlight"), Some(Page::Night));
        assert_eq!(Page::parse("teclado"), Some(Page::Keyboard));
        assert_eq!(Page::parse("ms-settings:taskbar"), Some(Page::Taskbar));
        assert_eq!(Page::parse("ms-settings:bluetooth"), Some(Page::Bluetooth));
        assert_eq!(Page::parse("ms-settings:network-wifi"), Some(Page::Wifi));
        assert_eq!(Page::parse("ratón"), Some(Page::Mouse));
        assert_eq!(Page::parse("ms-settings:mousetouchpad"), Some(Page::Mouse));
        assert_eq!(Page::parse("Sistema"), Some(Page::System));
        assert_eq!(Page::parse("personalización"), Some(Page::Personal));
        let background = "ms-settings:personalization-background";
        assert_eq!(Page::parse(background), Some(Page::Background));
        assert_eq!(Page::parse("ms-settings:colors"), Some(Page::Colors));
        assert_eq!(Page::parse("aplicaciones"), Some(Page::Apps));
        assert_eq!(Page::parse("ms-settings:appsfeatures"), Some(Page::Apps));
        assert_eq!(Page::parse("impresoras"), None);
    }
}
