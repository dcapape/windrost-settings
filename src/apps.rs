//! The page of the installed applications: those that are recorded in the registry, which in
//! windrost are also those of `gestor`, and removing them with their own uninstaller.

use crate::native::{self, Window, wide};
use crate::registry::{self, Root};
use crate::system;
use crate::window::Builder;

/// The first of the buttons of the applications: one for each one.
const REMOVE: u16 = 300;

const PRODUCTS: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn ExpandEnvironmentStringsW(from: *const u16, to: *mut u16, size: u32) -> u32;
}

/// One that is installed, as its entry of the registry says.
#[derive(PartialEq)]
struct App {
    name: String,
    version: String,
    publisher: String,
    /// What it takes up, if it says it.
    size: Option<u64>,
    /// The day it was installed, written as it is shown.
    date: String,
    /// The order that removes it, as it is written in the registry.
    uninstall: String,
    /// For all users, so removing it needs the rights of an administrator.
    is_machine: bool,
    /// It cannot be removed from here.
    is_kept: bool,
}

impl App {
    /// What is written next to its name: its version, what it takes up and when it was installed.
    fn detail(&self) -> String {
        let size = self.size.map(system::size);
        let parts = [
            Some(self.version.as_str()),
            size.as_deref(),
            Some(&self.date),
        ];
        let shown: Vec<&str> = parts
            .into_iter()
            .flatten()
            .filter(|part| !part.is_empty())
            .collect();
        match shown.is_empty() {
            true => self.publisher.clone(),
            false => shown.join(" · "),
        }
    }
}

/// The day of `20270101`, as it is shown here. Empty if it is not a day.
fn day(text: &str) -> String {
    let number = |part: &str| part.parse::<u32>().ok();
    let shown = (|| {
        let (year, month, day) = (
            number(text.get(..4)?)?,
            number(text.get(4..6)?)?,
            number(text.get(6..8)?)?,
        );
        let is_day = (1..=12).contains(&month) && (1..=31).contains(&day);
        is_day.then(|| format!("{day:02}/{month:02}/{year}"))
    })();
    shown.unwrap_or_default()
}

/// Those that are installed, in alphabetical order. The parts of others, the updates and those
/// without a name are not shown, as in Windows.
fn installed() -> Vec<App> {
    let places = [
        (Root::Machine, registry::OF_64, true),
        (Root::Machine, registry::OF_32, true),
        (Root::User, registry::OF_64, false),
    ];
    let mut apps: Vec<App> = Vec::new();
    for (root, view, is_machine) in places {
        for key in registry::subkeys(root, PRODUCTS, view) {
            let path = format!(r"{PRODUCTS}\{key}");
            let text = |name: &str| registry::text_of(root, &path, name, view).unwrap_or_default();
            let number = |name: &str| registry::number_of(root, &path, name, view).unwrap_or(0);
            let name = text("DisplayName");
            let uninstall = text("UninstallString");
            let is_part = number("SystemComponent") == 1 || !text("ParentKeyName").is_empty();
            if name.trim().is_empty() || is_part {
                continue;
            }
            // Where there is only one registry, the same ones come twice.
            let is_same = |app: &App| {
                app.name.eq_ignore_ascii_case(&name)
                    && app.uninstall.eq_ignore_ascii_case(&uninstall)
            };
            if apps.iter().any(is_same) {
                continue;
            }
            apps.push(App {
                name,
                version: text("DisplayVersion"),
                publisher: text("Publisher"),
                // It is written in kilobytes.
                size: match number("EstimatedSize") {
                    0 => None,
                    kilobytes => Some(u64::from(kilobytes) << 10),
                },
                date: day(&text("InstallDate")),
                is_kept: uninstall.trim().is_empty() || number("NoRemove") == 1,
                uninstall,
                is_machine,
            });
        }
    }
    apps.sort_by_key(|app| app.name.to_lowercase());
    apps
}

/// The program of an order and what goes after it. The program may be quoted, or have spaces in
/// its path without quotes, which some installers write.
fn split(order: &str) -> Option<(String, String)> {
    let order = order.trim();
    let (program, rest) = match order.strip_prefix('"') {
        Some(quoted) => {
            let (program, rest) = quoted.split_once('"')?;
            (program, rest.trim_start())
        }
        None => {
            // Up to the `.exe`, if there is one: after it, what there is are its arguments.
            let lower = order.to_lowercase();
            match lower.find(".exe") {
                Some(at) => {
                    let end = at + ".exe".len();
                    (&order[..end], order[end..].trim_start())
                }
                None => order.split_once(' ').unwrap_or((order, "")),
            }
        }
    };
    (!program.is_empty()).then(|| (expand(program), rest.to_string()))
}

/// A path with variables in it, such as `%ProgramFiles%`, with what they are worth.
fn expand(text: &str) -> String {
    if !text.contains('%') {
        return text.into();
    }
    let mut expanded = [0; 1024];
    // SAFETY: the text ends in a null, and the size of the room is given.
    let length = unsafe {
        ExpandEnvironmentStringsW(
            wide(text).as_ptr(),
            expanded.as_mut_ptr(),
            expanded.len() as u32,
        )
    } as usize;
    match length {
        0 => text.into(),
        length => String::from_utf16_lossy(&expanded[..length.saturating_sub(1).min(1023)]),
    }
}

pub struct Page {
    apps: Vec<App>,
}

impl Page {
    pub fn build(builder: &mut Builder) -> Self {
        let apps = installed();
        if apps.is_empty() {
            builder.empty(
                crate::Page::Apps.icon(),
                "No hay aplicaciones",
                "Ninguna está apuntada en el registro, que es donde se miran.",
            );
            return Self { apps };
        }
        builder.note("Al quitar una se abre su desinstalador, que es el que sabe qué puso.");
        for (at, app) in apps.iter().enumerate() {
            let id = REMOVE + at as u16;
            let buttons = builder.row_of_list(&app.name, &app.detail(), &[("Desinstalar", id)]);
            buttons[0].enable(!app.is_kept);
        }
        Self { apps }
    }

    /// Says whether those that are installed are no longer the ones it shows: one has been
    /// removed, here or in another program, or another one has been installed.
    pub fn refresh(&self) -> bool {
        installed() != self.apps
    }

    pub fn command(&self, window: Window, id: u16, notice: u16) {
        if notice != 0 || id < REMOVE {
            return;
        }
        let Some(app) = self.apps.get(usize::from(id - REMOVE)) else {
            return;
        };
        let question = match app.publisher.is_empty() {
            true => format!("¿Quitar {}?", app.name),
            false => format!("¿Quitar {} de {}?", app.name, app.publisher),
        };
        if !window.confirm(&question) {
            return;
        }
        let opened = split(&app.uninstall)
            .ok_or_else(|| "no se entiende su desinstalador".to_string())
            .and_then(|(program, arguments)| {
                let as_administrator = app.is_machine && !system::is_elevated();
                native::open_program(&program, &arguments, as_administrator)
            });
        if let Err(problem) = opened {
            window.error(&format!(
                "No se puede quitar {}.\r\n\r\n{problem}",
                app.name
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{day, split};

    #[test]
    fn orders_are_split() {
        let of = |order: &str| split(order).unwrap();
        assert_eq!(
            of(r#""C:\Program Files\Gestor\bin\gestor.exe" remove arke"#),
            (
                r"C:\Program Files\Gestor\bin\gestor.exe".into(),
                "remove arke".into()
            )
        );
        assert_eq!(
            of("MsiExec.exe /X{12345678-1234-1234-1234-123456789012}"),
            (
                "MsiExec.exe".into(),
                "/X{12345678-1234-1234-1234-123456789012}".into()
            )
        );
        // Without quotes, and with spaces in the path.
        assert_eq!(
            of(r"C:\Program Files\App\unins000.exe /SILENT"),
            (
                r"C:\Program Files\App\unins000.exe".into(),
                "/SILENT".into()
            )
        );
        assert_eq!(
            of(r"rundll32.exe setupapi,InstallHinfSection DefaultUninstall 132"),
            (
                "rundll32.exe".into(),
                "setupapi,InstallHinfSection DefaultUninstall 132".into()
            )
        );
        assert_eq!(split("  "), None);
        assert_eq!(split(r#""""#), None);
    }

    #[test]
    fn installed_apps_are_read() {
        let apps = super::installed();
        let names: Vec<String> = apps.iter().map(|app| app.name.to_lowercase()).collect();
        assert!(names.is_sorted());
        for app in &apps {
            assert!(!app.name.trim().is_empty());
            assert!(!app.uninstall.trim().is_empty() || app.is_kept);
        }
    }

    #[test]
    fn days_are_shown() {
        assert_eq!(day("20270101"), "01/01/2027");
        assert_eq!(day("20261231"), "31/12/2026");
        assert_eq!(day(""), "");
        assert_eq!(day("ayer"), "");
        assert_eq!(day("20271301"), "");
    }
}
