//! The page of the system: the memory and its page file, with the choices of the "Virtual memory"
//! window of Windows. What is chosen is kept where Windows does, and is applied on restarting. It
//! belongs to the whole computer, so changing it needs an administrator. In Windows it is only shown:
//! a button opens the window that changes it.

use crate::native::{Window, until_null};
use crate::netsh;
use crate::registry::{Place, Root};
use crate::system;
use crate::window::{Builder, cb, field};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;

const HOW: u16 = 210;
const SMALLEST: u16 = 211;
const LARGEST: u16 = 212;
const SAVE: u16 = 213;
const IN_WINDOWS: u16 = 214;

/// The window with the page of the virtual memory.
const WINDOWS_PROGRAM: &str = "SystemPropertiesPerformance.exe";

/// A `REG_MULTI_SZ`: each text is a path and, perhaps, two sizes in megabytes.
const FILES: Place = Place {
    root: Root::Machine,
    path: r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management",
    name: "PagingFiles",
};
/// The drive `?` is the one the system prefers.
const AUTOMATIC: &str = r"?:\pagefile.sys";
const PATH: &str = r"C:\pagefile.sys";

/// How the order for the program with permission starts.
const ORDER: &str = "memoria ";

/// The limits, in megabytes: that of Windows and what fits in a file of FAT32.
const LEAST: u32 = 16;
const MOST: u32 = 4095;

const HOWS: [&str; 3] = [
    "Administrado por el sistema",
    "Personalizado",
    "Sin archivo de paginación",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Choice {
    Automatic,
    /// Its smallest and its largest size, in megabytes.
    Custom(u32, u32),
    Nothing,
}

impl Choice {
    /// Nothing written is the same as automatic.
    fn parse(texts: Option<&[String]>) -> Self {
        let Some(texts) = texts else {
            return Self::Automatic;
        };
        let Some(text) = texts.iter().find(|text| !text.trim().is_empty()) else {
            return Self::Nothing;
        };
        let mut parts = text.rsplit(' ').map(str::parse);
        match (parts.next(), parts.next()) {
            (Some(Ok(largest)), Some(Ok(smallest))) if (smallest, largest) != (0, 0) => {
                Self::Custom(smallest, largest)
            }
            _ => Self::Automatic,
        }
    }

    fn write(self) -> Vec<String> {
        match self {
            Self::Automatic => vec![AUTOMATIC.into()],
            Self::Custom(smallest, largest) => vec![format!("{PATH} {smallest} {largest}")],
            Self::Nothing => Vec::new(),
        }
    }

    fn read() -> Self {
        Self::parse(FILES.texts().as_deref())
    }

    /// What is written in the two fields, or what is wrong with it.
    fn custom(smallest: &str, largest: &str) -> Result<Self, String> {
        let size = |text: &str| {
            let number = text.trim().parse().ok();
            let number = number.filter(|size| (LEAST..=MOST).contains(size));
            number.ok_or_else(|| format!("El tamaño va de {LEAST} a {MOST} MB."))
        };
        let (smallest, largest) = (size(smallest)?, size(largest)?);
        match smallest <= largest {
            true => Ok(Self::Custom(smallest, largest)),
            false => Err("El tamaño máximo no puede ser menor que el inicial.".into()),
        }
    }

    /// For the program that has permission, which only takes what this window could have written.
    fn order(self) -> String {
        match self {
            Self::Automatic => format!("{ORDER}automatico"),
            Self::Custom(smallest, largest) => format!("{ORDER}{smallest} {largest}"),
            Self::Nothing => format!("{ORDER}ninguno"),
        }
    }

    pub fn from_order(order: &str) -> Option<Self> {
        match order.strip_prefix(ORDER)? {
            "automatico" => Some(Self::Automatic),
            "ninguno" => Some(Self::Nothing),
            sizes => {
                let (smallest, largest) = sizes.split_once(' ')?;
                Self::custom(smallest, largest).ok()
            }
        }
    }

    /// Keeps it for the next start.
    pub fn keep(self) -> Result<(), String> {
        if !system::is_mi_os() {
            return Err(
                "En este sistema, la memoria virtual se cambia en Opciones de rendimiento.".into(),
            );
        }
        let result = FILES.set_texts(&self.write());
        result.map_err(|error| format!("No se puede guardar: {error}"))
    }

    fn index(self) -> usize {
        match self {
            Self::Automatic => 0,
            Self::Custom(..) => 1,
            Self::Nothing => 2,
        }
    }
}

/// A page file that is being used, with its sizes in bytes.
struct File {
    path: String,
    total: u64,
    used: u64,
}

fn files() -> Vec<File> {
    /// `ENUM_PAGE_FILE_INFORMATION`, in pages.
    #[repr(C)]
    struct Information {
        size: [u32; 2],
        total: usize,
        used: usize,
        peak: usize,
    }
    type Visitor = unsafe extern "system" fn(*mut c_void, &Information, *const u16) -> i32;
    #[link(name = "psapi", kind = "raw-dylib")]
    unsafe extern "system" {
        fn EnumPageFilesW(visit: Visitor, context: *mut c_void) -> i32;
    }
    unsafe extern "system" fn visit(
        context: *mut c_void,
        file: &Information,
        name: *const u16,
    ) -> i32 {
        const PAGE: u64 = 4096;
        // SAFETY: it is the list below, which nobody else uses in the meantime.
        let all = unsafe { &mut *context.cast::<Vec<File>>() };
        // SAFETY: the name ends in a null.
        let units = (0..).map(|at| unsafe { *name.add(at) });
        let name: Vec<u16> = units.take_while(|&unit| unit != 0).collect();
        let path = until_null(&name);
        all.push(File {
            // Windows gives it as the kernel sees it.
            path: path.strip_prefix(r"\??\").unwrap_or(&path).into(),
            total: file.total as u64 * PAGE,
            used: file.used as u64 * PAGE,
        });
        1
    }
    let mut all: Vec<File> = Vec::new();
    // SAFETY: the list is only used during the call.
    unsafe { EnumPageFilesW(visit, (&raw mut all).cast()) };
    all
}

fn write_files(all: &[File]) -> String {
    let all = all.iter().map(|file| {
        let (total, used) = (system::size(file.total), system::size(file.used));
        format!("{}, {total}, {used} en uso", file.path)
    });
    let all: Vec<String> = all.collect();
    match all.is_empty() {
        true => "No hay".into(),
        false => all.join("\r\n"),
    }
}

/// What can only be changed here in windrost.
struct Form {
    how: Window,
    smallest: Window,
    largest: Window,
    save: Window,
}

pub struct Page {
    memory: Window,
    files: Window,
    form: Option<Form>,
    shown: Cell<Option<Choice>>,
    is_dirty: Cell<bool>,
    is_filling: Cell<bool>,
    /// What was written the last time: with the same thing it is not painted again.
    texts: RefCell<[String; 2]>,
}

impl Page {
    pub fn build(builder: &mut Builder) -> Self {
        let memory = builder.row("Memoria", "");
        builder.heading("Memoria virtual");
        let files = builder.lines("Archivo de paginación");
        let form = system::is_mi_os().then(|| {
            let how = builder.choice("Tamaño", HOW);
            for name in HOWS {
                how.send_text(cb::ADD, name);
            }
            let form = Form {
                how,
                smallest: builder.field("Tamaño inicial (MB)", SMALLEST),
                largest: builder.field("Tamaño máximo (MB)", LARGEST),
                save: {
                    builder.note("El sistema usa este archivo cuando falta memoria.");
                    builder.note("Los cambios se aplican al reiniciar.");
                    builder.button("Guardar", SAVE)
                },
            };
            form
        });
        if form.is_none() {
            builder.button("Cambiar en Windows", IN_WINDOWS);
        }
        let page = Self {
            memory,
            files,
            form,
            shown: Cell::new(None),
            is_dirty: Cell::new(false),
            is_filling: Cell::new(false),
            texts: RefCell::default(),
        };
        page.refresh();
        page
    }

    pub fn refresh(&self) {
        let memory = system::memory().map(|(total, free)| {
            let used = system::size(total - free);
            format!("{}, {used} en uso", system::size(total))
        });
        let new = [memory.unwrap_or_default(), write_files(&files())];
        let mut texts = self.texts.borrow_mut();
        for ((control, old), new) in [self.memory, self.files].iter().zip(&mut *texts).zip(new) {
            if *old != new {
                control.set_text(&new);
                *old = new;
            }
        }
        let Some(form) = self.form.as_ref().filter(|_| !self.is_dirty.get()) else {
            return;
        };
        let now = Choice::read();
        if self.shown.replace(Some(now)) == Some(now) {
            return;
        }
        self.is_filling.set(true);
        form.how.send(cb::SET_SELECTED, now.index(), 0);
        let sizes = match now {
            Choice::Custom(smallest, largest) => [smallest, largest].map(|size| size.to_string()),
            _ => Default::default(),
        };
        form.smallest.set_text(&sizes[0]);
        form.largest.set_text(&sizes[1]);
        self.is_filling.set(false);
        self.enable(form);
    }

    fn enable(&self, form: &Form) {
        let is_custom = form.how.send(cb::GET_SELECTED, 0, 0) == 1;
        form.smallest.enable(is_custom);
        form.largest.enable(is_custom);
        form.save.enable(self.is_dirty.get());
    }

    fn wanted(form: &Form) -> Result<Choice, String> {
        match form.how.send(cb::GET_SELECTED, 0, 0) {
            1 => Choice::custom(&form.smallest.text(), &form.largest.text()),
            2 => Ok(Choice::Nothing),
            _ => Ok(Choice::Automatic),
        }
    }

    pub fn command(&self, window: Window, id: u16, notice: u16) {
        if id == IN_WINDOWS && notice == 0 {
            window.open(WINDOWS_PROGRAM);
        }
        let Some(form) = self.form.as_ref().filter(|_| !self.is_filling.get()) else {
            return;
        };
        match id {
            SAVE if notice == 0 => match Self::wanted(form) {
                Ok(wanted) => netsh::start(window, vec![wanted.order()]),
                Err(problem) => window.error(&problem),
            },
            HOW if cb::has_chosen(notice) => self.look_for_changes(form),
            SMALLEST | LARGEST if notice == field::CHANGED => self.look_for_changes(form),
            _ => {}
        }
    }

    fn look_for_changes(&self, form: &Form) {
        let is_same = Self::wanted(form).is_ok_and(|wanted| self.shown.get() == Some(wanted));
        self.is_dirty.set(!is_same);
        self.enable(form);
    }

    /// The change has ended, or nobody has given permission for it.
    pub fn done(&self) {
        if let Some(form) = &self.form {
            self.shown.set(Some(Choice::read()));
            self.look_for_changes(form);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(texts: &[&str]) -> Choice {
        let texts: Vec<String> = texts.iter().map(|text| text.to_string()).collect();
        Choice::parse(Some(&texts))
    }

    #[test]
    fn what_windows_writes() {
        assert_eq!(Choice::parse(None), Choice::Automatic);
        assert_eq!(parse(&[AUTOMATIC]), Choice::Automatic);
        assert_eq!(parse(&[r"C:\pagefile.sys 0 0"]), Choice::Automatic);
        let custom = Choice::Custom(512, 2048);
        assert_eq!(parse(&[r"c:\pagefile.sys 512 2048"]), custom);
        assert_eq!(parse(&[""]), Choice::Nothing);
        assert_eq!(parse(&[]), Choice::Nothing);
        for choice in [Choice::Automatic, custom, Choice::Nothing] {
            assert_eq!(Choice::from_order(&choice.order()), Some(choice));
            assert_eq!(Choice::parse(Some(&choice.write())), choice);
        }
    }

    #[test]
    fn sizes() {
        assert_eq!(Choice::custom(" 16", "4095"), Ok(Choice::Custom(16, 4095)));
        assert!(Choice::custom("15", "100").is_err());
        assert!(Choice::custom("200", "100").is_err());
        assert!(Choice::custom("100", "4096").is_err());
        assert!(Choice::custom("", "100").is_err());
        for bad in ["memoria", "memoria 1 2", "memoria 100", "netsh interface"] {
            assert_eq!(Choice::from_order(bad), None, "{bad}");
        }
    }
}
