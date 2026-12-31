//! The proxy page. It is kept by `wininet.dll`, in Windows and in windrost, and it is only that of the
//! user: no permission is needed.

use crate::native::{Window, free_global, read_wide, wide};
use crate::system;
use crate::window::{Builder, cb, field};
use std::cell::{Cell, RefCell};
use std::io;

const DETECT: u16 = 210;
const BY_SCRIPT: u16 = 211;
const SCRIPT: u16 = 212;
const IS_ON: u16 = 213;
const SERVER: u16 = 214;
const PORT: u16 = 215;
const EXCEPTIONS: u16 = 216;
const LOCAL: u16 = 217;
const SAVE: u16 = 218;

/// The exception that means those of the local network.
const LOCAL_ONES: &str = "<local>";

#[derive(Clone, Default, PartialEq, Debug)]
struct Settings {
    detects: bool,
    by_script: bool,
    script: String,
    is_on: bool,
    /// `servidor:puerto`, or one for each kind: `http=uno:80;https=otro:81`.
    server: String,
    bypass: String,
}

// It is not loaded by name: windrost has these functions in another DLL, and only gives them to whoever
// says from the start that it needs them.
#[link(name = "wininet", kind = "raw-dylib")]
unsafe extern "system" {
    fn InternetQueryOptionW(session: usize, what: u32, target: *mut List, size: *mut u32) -> i32;
    fn InternetSetOptionW(session: usize, what: u32, source: *const List, size: u32) -> i32;
}

/// `INTERNET_PER_CONN_OPTION` and `INTERNET_PER_CONN_OPTION_LIST`.
#[repr(C)]
struct One {
    what: u32,
    value: u64,
}

#[repr(C)]
struct List {
    size: u32,
    connection: usize,
    count: u32,
    error: u32,
    all: *mut One,
}

mod what {
    pub const FLAGS: u32 = 1;
    pub const SERVER: u32 = 2;
    pub const BYPASS: u32 = 3;
    pub const SCRIPT: u32 = 4;
    /// With what the user has chosen, even if it has not worked.
    pub const FLAGS_SHOWN: u32 = 10;
}

mod flag {
    pub const DIRECT: u64 = 1;
    pub const PROXY: u64 = 2;
    pub const SCRIPT: u64 = 4;
    pub const DETECT: u64 = 8;
}

const PER_CONNECTION: u32 = 75;

fn with_list<T>(all: &mut [One], work: impl FnOnce(*mut List) -> T) -> T {
    work(&mut List {
        size: size_of::<List>() as u32,
        connection: 0,
        count: all.len() as u32,
        error: 0,
        all: all.as_mut_ptr(),
    })
}

fn failure() -> String {
    format!("No se puede usar el proxy: {}", io::Error::last_os_error())
}

impl Settings {
    fn read() -> Result<Self, String> {
        // SAFETY: the room is given, and the texts it gives end in a null.
        unsafe {
            let asked = [what::FLAGS_SHOWN, what::SERVER, what::BYPASS, what::SCRIPT];
            let mut all = asked.map(|what| One { what, value: 0 });
            let mut size = size_of::<List>() as u32;
            if with_list(&mut all, |list| {
                InternetQueryOptionW(0, PER_CONNECTION, list, &mut size)
            }) == 0
            {
                return Err(failure());
            }
            let flags = all[0].value;
            let [server, bypass, script] = [1, 2, 3].map(|at| {
                let text = all[at].value as usize;
                let copy = read_wide(text as *const u16);
                free_global(text);
                copy
            });
            Ok(Self {
                detects: flags & flag::DETECT != 0,
                by_script: flags & flag::SCRIPT != 0,
                script,
                is_on: flags & flag::PROXY != 0,
                server,
                bypass,
            })
        }
    }

    fn save(&self) -> Result<(), String> {
        const CHANGED: u32 = 39;
        const REFRESH: u32 = 37;
        let flag = |is_on: bool, flag: u64| if is_on { flag } else { 0 };
        let flags = flag::DIRECT
            | flag(self.is_on, flag::PROXY)
            | flag(self.by_script, flag::SCRIPT)
            | flag(self.detects, flag::DETECT);
        let texts = [&self.server, &self.bypass, &self.script].map(|text| wide(text));
        let one = |what, value| One { what, value };
        let mut all = [
            one(what::FLAGS, flags),
            one(what::SERVER, texts[0].as_ptr() as u64),
            one(what::BYPASS, texts[1].as_ptr() as u64),
            one(what::SCRIPT, texts[2].as_ptr() as u64),
        ];
        // SAFETY: the texts end in a null and last for the whole call.
        unsafe {
            let size = size_of::<List>() as u32;
            if with_list(&mut all, |list| {
                InternetSetOptionW(0, PER_CONNECTION, list, size)
            }) == 0
            {
                return Err(failure());
            }
            // The programs that are open have to know it.
            for what in [CHANGED, REFRESH] {
                InternetSetOptionW(0, what, std::ptr::null(), 0);
            }
        }
        Ok(())
    }
}

/// The server and the port of the simple form. The other one is not separated.
fn split_server(server: &str) -> (String, String) {
    if server.contains('=') {
        return (server.into(), String::new());
    }
    match server.rsplit_once(':') {
        Some((host, port)) if port.parse::<u16>().is_ok() => (host.into(), port.into()),
        _ => (server.into(), String::new()),
    }
}

fn join_server(host: &str, port: &str) -> Result<String, String> {
    let (host, port) = (host.trim(), port.trim());
    if host.contains('=') || port.is_empty() {
        return Ok(host.into());
    }
    match port.parse::<u16>() {
        Ok(1..) => Ok(format!("{host}:{port}")),
        _ => Err(format!("«{port}» no es un puerto. Va de 1 a 65535.")),
    }
}

/// The exceptions, and whether those of the local network are among them.
fn split_bypass(bypass: &str) -> (String, bool) {
    let all = bypass
        .split(';')
        .map(str::trim)
        .filter(|one| !one.is_empty());
    let (local, others): (Vec<&str>, Vec<&str>) =
        all.partition(|one| one.eq_ignore_ascii_case(LOCAL_ONES));
    (others.join(";"), !local.is_empty())
}

fn join_bypass(exceptions: &str, is_local: bool) -> String {
    let (exceptions, _) = split_bypass(exceptions);
    match (exceptions.is_empty(), is_local) {
        (_, false) => exceptions,
        (true, true) => LOCAL_ONES.into(),
        (false, true) => format!("{exceptions};{LOCAL_ONES}"),
    }
}

/// The two that windrost cannot do: a script would have to be run.
struct Automatic {
    detect: Window,
    by_script: Window,
    script: Window,
}

pub struct Page {
    automatic: Option<Automatic>,
    is_on: Window,
    server: Window,
    port: Window,
    exceptions: Window,
    local: Window,
    /// How the exceptions are written.
    note: Window,
    save: Window,
    shown: RefCell<Option<Settings>>,
    is_dirty: Cell<bool>,
    is_filling: Cell<bool>,
}

impl Page {
    pub fn build(builder: &mut Builder) -> Self {
        let check = |builder: &mut Builder, name, id, text| {
            let check = builder.check(name, id);
            check.set_text(text);
            check
        };
        let automatic = (!system::is_mi_os()).then(|| Automatic {
            detect: check(builder, "Automático", DETECT, "Detectar la configuración"),
            by_script: check(
                builder,
                "Script",
                BY_SCRIPT,
                "Usar un script de configuración",
            ),
            script: builder.field("Dirección del script", SCRIPT),
        });
        let page = Self {
            automatic,
            is_on: check(builder, "Manual", IS_ON, "Usar un servidor proxy"),
            server: builder.field("Servidor", SERVER),
            port: builder.field("Puerto", PORT),
            exceptions: builder.field("Excepciones", EXCEPTIONS),
            local: check(
                builder,
                "Red local",
                LOCAL,
                "No usarlo para las direcciones locales",
            ),
            note: builder
                .explanation("Las excepciones se separan con «;». Por ejemplo: *.casa;192.168.*"),
            save: builder.button("Guardar", SAVE),
            shown: RefCell::default(),
            is_dirty: Cell::new(false),
            is_filling: Cell::new(false),
        };
        page.refresh();
        page
    }

    pub fn refresh(&self) {
        if self.is_dirty.get() {
            return;
        }
        // What fails is said when saving.
        let now = Settings::read().unwrap_or_default();
        if self.shown.borrow().as_ref() == Some(&now) {
            return;
        }
        self.is_filling.set(true);
        if let Some(automatic) = &self.automatic {
            let check = |control: Window, is_on: bool| control.send(cb::SET_CHECK, is_on.into(), 0);
            check(automatic.detect, now.detects);
            check(automatic.by_script, now.by_script);
            automatic.script.set_text(&now.script);
        }
        let (server, port) = split_server(&now.server);
        let (exceptions, is_local) = split_bypass(&now.bypass);
        self.is_on.send(cb::SET_CHECK, now.is_on.into(), 0);
        self.server.set_text(&server);
        self.port.set_text(&port);
        self.exceptions.set_text(&exceptions);
        self.local.send(cb::SET_CHECK, is_local.into(), 0);
        self.is_filling.set(false);
        *self.shown.borrow_mut() = Some(now);
        self.enable();
    }

    fn enable(&self) {
        let is_on = is_checked(self.is_on);
        for control in [self.server, self.port, self.exceptions, self.local] {
            control.enable(is_on);
            control.set_visible(is_on);
        }
        self.note.set_visible(is_on);
        if let Some(automatic) = &self.automatic {
            let by_script = is_checked(automatic.by_script);
            automatic.script.enable(by_script);
            automatic.script.set_visible(by_script);
        }
        self.save.enable(self.is_dirty.get());
    }

    pub fn command(&self, window: Window, id: u16, notice: u16) {
        if self.is_filling.get() {
            return;
        }
        match id {
            SAVE if notice == 0 => {
                if let Err(problem) = self.save() {
                    window.error(&problem);
                }
            }
            DETECT | BY_SCRIPT | IS_ON | LOCAL if notice == 0 => self.look_for_changes(),
            SCRIPT | SERVER | PORT | EXCEPTIONS if notice == field::CHANGED => {
                self.look_for_changes();
            }
            _ => {}
        }
    }

    fn look_for_changes(&self) {
        let is_same = match (&*self.shown.borrow(), self.read()) {
            (Some(shown), Ok(wanted)) => *shown == wanted,
            _ => false,
        };
        self.is_dirty.set(!is_same);
        self.enable();
    }

    /// What is written, or what is wrong with it.
    fn read(&self) -> Result<Settings, String> {
        let shown = self.shown.borrow().clone().unwrap_or_default();
        let (detects, by_script, script) = match &self.automatic {
            Some(automatic) => (
                is_checked(automatic.detect),
                is_checked(automatic.by_script),
                automatic.script.text().trim().into(),
            ),
            None => (shown.detects, shown.by_script, shown.script),
        };
        if by_script && self.automatic.is_some() && String::is_empty(&script) {
            return Err("Falta la dirección del script.".into());
        }
        let is_on = is_checked(self.is_on);
        let server = join_server(&self.server.text(), &self.port.text())?;
        if is_on && server.is_empty() {
            return Err("Falta el servidor proxy.".into());
        }
        Ok(Settings {
            detects,
            by_script,
            script,
            is_on,
            server,
            bypass: join_bypass(&self.exceptions.text(), is_checked(self.local)),
        })
    }

    fn save(&self) -> Result<(), String> {
        self.read()?.save()?;
        self.is_dirty.set(false);
        self.shown.take();
        self.refresh();
        Ok(())
    }
}

fn is_checked(control: Window) -> bool {
    control.send(cb::GET_CHECK, 0, 0) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn servers() {
        let both = |host: &str, port: &str| (host.to_string(), port.to_string());
        assert_eq!(split_server("casa:8080"), both("casa", "8080"));
        assert_eq!(split_server("casa"), both("casa", ""));
        assert_eq!(split_server("[::1]:80"), both("[::1]", "80"));
        let many = "http=uno:80;https=otro:81";
        assert_eq!(split_server(many), both(many, ""));
        assert_eq!(join_server(" casa ", "8080").as_deref(), Ok("casa:8080"));
        assert_eq!(join_server(many, "").as_deref(), Ok(many));
        assert!(join_server("casa", "0").is_err());
        assert!(join_server("casa", "x").is_err());
    }

    #[test]
    fn exceptions() {
        assert_eq!(split_bypass("*.casa; <LOCAL>"), ("*.casa".into(), true));
        assert_eq!(split_bypass(""), (String::new(), false));
        assert_eq!(join_bypass("*.casa;;10.*", true), "*.casa;10.*;<local>");
        assert_eq!(join_bypass("", true), "<local>");
        assert_eq!(join_bypass("a", false), "a");
    }
}
