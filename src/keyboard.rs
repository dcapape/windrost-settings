//! The keyboards that can be typed with and how they behave. The functions of `input.dll` are in
//! Windows and in windrost; only the list of all the layouts there are is asked in another way.

use crate::formats::data;
use crate::native::{find_in, until_null, wide};
use std::ffi::{CStr, c_void};
use std::ptr::{null, null_mut};

#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetKeyboardLayout(thread: u32) -> usize;
    fn SystemParametersInfoW(action: u32, value: u32, target: *mut c_void, flags: u32) -> i32;
}

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn LCIDToLocaleName(number: u32, target: *mut u16, size: i32, flags: u32) -> i32;
}

#[link(name = "advapi32", kind = "raw-dylib")]
unsafe extern "system" {
    fn RegCloseKey(key: usize) -> u32;
    fn RegEnumKeyExW(
        key: usize,
        index: u32,
        name: *mut u16,
        size: *mut u32,
        reserved: usize,
        class: *mut u16,
        class_size: *mut u32,
        time: *mut u64,
    ) -> u32;
    fn RegLoadMUIStringW(
        key: usize,
        name: *const u16,
        text: *mut u16,
        size: u32,
        written: *mut u32,
        flags: u32,
        folder: *const u16,
    ) -> u32;
    fn RegOpenKeyExW(
        key: isize,
        path: *const u16,
        options: u32,
        access: u32,
        opened: *mut usize,
    ) -> u32;
}

/// One that can be typed with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Keyboard {
    pub language: u16,
    pub layout: u32,
}

/// One that there is, even if it is not used.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub id: u32,
    pub name: String,
}

/// `LAYOUTORTIPPROFILE`
#[repr(C)]
#[derive(Clone, Copy)]
struct Profile {
    kind: u32,
    language: u16,
    guids: [[u32; 4]; 3],
    substitute: u32,
    flags: u32,
    id: [u16; 260],
}

/// What windrost says of each layout.
#[repr(C)]
#[derive(Clone, Copy)]
struct Described {
    id: u32,
    handle: u32,
    title: [u16; 96],
    english: [u16; 96],
}

fn find<T>(library: &str, name: &CStr) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<*const c_void>()) };
    // SAFETY: whoever calls gives the type of that function.
    find_in(library, name).map(|address| unsafe { std::mem::transmute_copy(&address) })
}

impl Keyboard {
    /// The other way to write it is that of the input methods, which are not keyboards.
    fn parse(text: &str) -> Option<Self> {
        let (language, layout) = text.split_once(':')?;
        let number = |text: &str| {
            let digits = text.strip_prefix("0x").or(text.strip_prefix("0X"));
            u32::from_str_radix(digits.unwrap_or(text), 16).ok()
        };
        Some(Self {
            language: number(language)?.try_into().ok()?,
            layout: number(layout)?,
        })
    }

    fn write(self) -> String {
        format!("{:04X}:{:08X}", self.language, self.layout)
    }

    /// A layout with the language it is made for.
    pub fn usual(layout: u32) -> Self {
        /// That of Spain has two numbers, and the layout has the old one.
        const OLD_SPANISH: u16 = 0x040A;
        const SPANISH: u16 = 0x0C0A;
        let language = match layout as u16 {
            OLD_SPANISH => SPANISH,
            language => language,
        };
        Self { language, layout }
    }

    /// Those that can be typed with. The first one is the usual one.
    pub fn enabled() -> Vec<Self> {
        type Enumerate =
            unsafe extern "system" fn(*const u16, *const u16, *const u16, *mut Profile, u32) -> u32;
        const KEYBOARD: u32 = 2;
        const DEFAULT: u32 = 1;
        let Some(enumerate) = find::<Enumerate>("input.dll", c"EnumEnabledLayoutOrTip") else {
            return Vec::new();
        };
        let empty = Profile {
            kind: 0,
            language: 0,
            guids: [[0; 4]; 3],
            substitute: 0,
            flags: 0,
            id: [0; 260],
        };
        // SAFETY: with no names it is the current user, and the room is given.
        let mut found = unsafe {
            let count = enumerate(null(), null(), null(), null_mut(), 0);
            let mut found = vec![empty; count as usize];
            let count = enumerate(null(), null(), null(), found.as_mut_ptr(), count);
            found.truncate(count as usize);
            found
        };
        found.retain(|one| one.kind == KEYBOARD);
        found.sort_by_key(|one| one.flags & DEFAULT == 0);
        let all = found.iter().map(|one| until_null(&one.id));
        all.filter_map(|id| Self::parse(&id)).collect()
    }

    /// The one that is being typed with right now.
    pub fn current(enabled: &[Self]) -> Option<Self> {
        // SAFETY: it carries no pointers.
        let handle = unsafe { GetKeyboardLayout(0) };
        let (language, device) = (handle as u16, (handle >> 16) as u16);
        const IS_VARIANT: u16 = 0xF000;
        let same = |one: &&Self| one.language == language;
        // Of a variant only the language is known: with two of the same, it is not said.
        let mut own = enabled.iter().filter(same);
        let exact = |one: &&Self| one.layout == u32::from(device);
        let found = enabled.iter().filter(same).find(exact);
        match found {
            Some(one) => Some(*one),
            None if device >= IS_VARIANT => {
                let one = own.find(|one| one.layout >> 16 != 0)?;
                let is_alone = own.all(|one| one.layout >> 16 == 0);
                is_alone.then_some(*one)
            }
            None => None,
        }
    }

    fn change(self, function: &CStr, flags: u32) -> Result<(), String> {
        type Change = unsafe extern "system" fn(*const u16, u32) -> i32;
        let change = find::<Change>("input.dll", function);
        // SAFETY: the text ends in a null.
        let done = change
            .is_some_and(|change| unsafe { change(wide(&self.write()).as_ptr(), flags) != 0 });
        done.then_some(())
            .ok_or_else(|| "No se puede cambiar la lista de teclados.".into())
    }

    pub fn install(self) -> Result<(), String> {
        self.change(c"InstallLayoutOrTip", 0)
    }

    pub fn remove(self) -> Result<(), String> {
        const UNINSTALL: u32 = 1;
        self.change(c"InstallLayoutOrTip", UNINSTALL)
    }

    pub fn set_default(self) -> Result<(), String> {
        self.change(c"SetDefaultLayoutOrTip", 0)
    }

    pub fn language_name(self) -> String {
        const SHOWN_NAME: u32 = 0x02;
        let mut name = [0; 85];
        // SAFETY: the room is given.
        let size = unsafe {
            LCIDToLocaleName(
                self.language.into(),
                name.as_mut_ptr(),
                name.len() as i32,
                0,
            )
        };
        match size {
            0 => String::new(),
            _ => data(name.as_ptr(), SHOWN_NAME),
        }
    }
}

impl Layout {
    /// All those there are, by name.
    pub fn all() -> Vec<Self> {
        let mut all = Self::of_mi_os().unwrap_or_else(Self::of_windows);
        all.sort_by_cached_key(|layout| (layout.name.to_lowercase(), layout.id));
        all
    }

    fn of_mi_os() -> Option<Vec<Self>> {
        type List = unsafe extern "system" fn(*mut Described, u32) -> u32;
        let list = find::<List>("user32.dll", c"MiosListKeyboards")?;
        let empty = Described {
            id: 0,
            handle: 0,
            title: [0; 96],
            english: [0; 96],
        };
        // SAFETY: the room is given.
        let found = unsafe {
            let count = list(null_mut(), 0);
            let mut found = vec![empty; count as usize];
            let count = list(found.as_mut_ptr(), count);
            found.truncate(count as usize);
            found
        };
        let named = found.iter().map(|one| Self {
            id: one.id,
            name: until_null(&one.title),
        });
        Some(named.collect())
    }

    /// No function of Windows says them: its own settings read them from here.
    fn of_windows() -> Vec<Self> {
        const MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
        const PATH: &str = r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts";
        const READ: u32 = 0x2_0019;
        /// Those of the old input methods, which are not keyboards.
        const METHODS: u32 = 0xE;
        let open = |parent: isize, path: &str| {
            let mut key = 0;
            // SAFETY: the path ends in a null.
            let status = unsafe { RegOpenKeyExW(parent, wide(path).as_ptr(), 0, READ, &mut key) };
            (status == 0).then_some(key)
        };
        let Some(root) = open(MACHINE, PATH) else {
            return Vec::new();
        };
        let mut all = Vec::new();
        for index in 0.. {
            let mut name = [0; 64];
            let mut size = name.len() as u32;
            // SAFETY: the room is given, and the rest is not asked for.
            let status = unsafe {
                let target = name.as_mut_ptr();
                let (class, class_size, time) = (null_mut(), null_mut(), null_mut());
                RegEnumKeyExW(root, index, target, &mut size, 0, class, class_size, time)
            };
            if status != 0 {
                break;
            }
            let id = u32::from_str_radix(&until_null(&name), 16).ok();
            let Some(id) = id.filter(|id| id >> 28 != METHODS) else {
                continue;
            };
            let Some(key) = open(root as isize, &until_null(&name)) else {
                continue;
            };
            let mut text = [0; 256];
            // SAFETY: the size goes in bytes.
            let status = unsafe {
                let value = wide("Layout Display Name");
                let bytes = size_of_val(&text) as u32;
                let target = text.as_mut_ptr();
                let status =
                    RegLoadMUIStringW(key, value.as_ptr(), target, bytes, null_mut(), 0, null());
                RegCloseKey(key);
                status
            };
            if status == 0 {
                all.push(Self {
                    id,
                    name: until_null(&text),
                });
            }
        }
        // SAFETY: it was opened here.
        unsafe { RegCloseKey(root) };
        all
    }
}

// --- How it behaves ---

/// Saves it and tells everybody.
const KEEP: u32 = 3;

pub const LONGEST_DELAY: i32 = 3;
pub const FASTEST: i32 = 31;

/// Until a key repeats, and how fast it does.
pub fn repeat() -> (i32, i32) {
    const GET_SPEED: u32 = 0x0A;
    const GET_DELAY: u32 = 0x16;
    let (mut delay, mut speed) = (0i32, 0i32);
    // SAFETY: each one fills in a number.
    unsafe {
        SystemParametersInfoW(GET_DELAY, 0, (&raw mut delay).cast(), 0);
        SystemParametersInfoW(GET_SPEED, 0, (&raw mut speed).cast(), 0);
    }
    (delay, speed)
}

pub fn set_repeat(delay: i32, speed: i32) {
    const SET_SPEED: u32 = 0x0B;
    const SET_DELAY: u32 = 0x17;
    let now = repeat();
    // SAFETY: the number goes in the parameter.
    unsafe {
        if now.0 != delay {
            SystemParametersInfoW(SET_DELAY, delay as u32, null_mut(), KEEP);
        }
        if now.1 != speed {
            SystemParametersInfoW(SET_SPEED, speed as u32, null_mut(), KEEP);
        }
    }
}

/// `STICKYKEYS` and `TOGGLEKEYS`.
#[derive(Clone, Copy, PartialEq)]
pub enum Aid {
    Sticky = 0x3A,
    Toggle = 0x34,
}

pub mod aid {
    pub const ON: u32 = 1;
    /// Only of the sticky keys: twice in a row, and two at once.
    pub const LOCKS: u32 = 0x80;
    pub const TOGETHER_OFF: u32 = 0x100;
}

impl Aid {
    pub fn flags(self) -> u32 {
        let mut structure = [size_of::<[u32; 2]>() as u32, 0];
        // SAFETY: the structure says its size.
        unsafe {
            let target = (&raw mut structure).cast();
            SystemParametersInfoW(self as u32, structure[0], target, 0);
        }
        structure[1]
    }

    pub fn set(self, flag: u32, is_on: bool) {
        let flags = self.flags();
        let flags = if is_on { flags | flag } else { flags & !flag };
        let mut structure = [size_of::<[u32; 2]>() as u32, flags];
        // SAFETY: same as above. The action that sets goes after the one that asks.
        unsafe {
            let target = (&raw mut structure).cast();
            SystemParametersInfoW(self as u32 + 1, structure[0], target, KEEP);
        }
    }
}

/// `FILTERKEYS`, with the times in milliseconds.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Filter {
    size: u32,
    pub flags: u32,
    /// What a key has to be held for.
    pub wait: u32,
    pub delay: u32,
    pub repeat: u32,
    /// What has to go by before the same key counts again.
    pub bounce: u32,
}

impl Filter {
    const GET: u32 = 0x32;

    pub fn read() -> Self {
        let size = size_of::<Self>() as u32;
        let mut filter = Self {
            size,
            ..Self::default()
        };
        // SAFETY: the structure says its size.
        unsafe { SystemParametersInfoW(Self::GET, size, (&raw mut filter).cast(), 0) };
        filter
    }

    pub fn is_on(&self) -> bool {
        self.flags & aid::ON != 0
    }

    /// Windows only takes one of the two: with this one, the other times have to be zero.
    pub fn with_bounce(self, bounce: u32) -> Self {
        match bounce {
            0 => self.with_wait(self.wait),
            _ => Self {
                wait: 0,
                delay: 0,
                repeat: 0,
                bounce,
                ..self
            },
        }
    }

    pub fn with_wait(self, wait: u32) -> Self {
        const DELAY: u32 = 1000;
        const REPEAT: u32 = 500;
        let or_usual = |now: u32, usual: u32| if now == 0 { usual } else { now };
        Self {
            wait,
            delay: or_usual(self.delay, DELAY),
            repeat: or_usual(self.repeat, REPEAT),
            bounce: 0,
            ..self
        }
    }

    pub fn set(mut self) {
        // SAFETY: same as when reading.
        unsafe {
            let target = (&raw mut self).cast();
            SystemParametersInfoW(Self::GET + 1, self.size, target, KEEP);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_and_read() {
        let one = Keyboard {
            language: 0x0C0A,
            layout: 0x0001_040A,
        };
        assert_eq!(one.write(), "0C0A:0001040A");
        assert_eq!(Keyboard::parse(&one.write()), Some(one));
        assert_eq!(Keyboard::parse("0x0C0A:0x0001040a"), Some(one));
        // That of an input method.
        let method =
            "0411:{03B5835F-F03C-411B-9CE2-AA23E1171E36}{A76C93D9-5523-4E90-AAFA-4DB112F9AC76}";
        assert_eq!(Keyboard::parse(method), None);
        assert_eq!(Keyboard::usual(0x040A).language, 0x0C0A);
        assert_eq!(Keyboard::usual(0x0002_0409).language, 0x0409);
    }

    #[test]
    fn only_one_of_the_two_filters() {
        let filter = Filter::default().with_wait(300);
        assert_eq!((filter.wait, filter.delay, filter.bounce), (300, 1000, 0));
        let filter = filter.with_bounce(500);
        assert_eq!((filter.wait, filter.delay, filter.bounce), (0, 0, 500));
        let filter = filter.with_bounce(0);
        assert_eq!((filter.wait, filter.repeat, filter.bounce), (0, 500, 0));
    }
}
