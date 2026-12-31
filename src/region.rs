//! The page of the region: the country, the language of the formats and how dates and times are
//! written.

use crate::formats::{Formats, data};
use crate::native::{Window, announce_formats, find_function, until_null, wide};
use crate::window::{Builder, cb};
use std::ffi::c_void;
use std::io;
use std::ptr::null;

const COUNTRY: u16 = 200;
const LANGUAGE: u16 = 201;
const MORE: u16 = 202;
const MORE_IN_WINDOWS: &str = "ms-settings:regionformatting";

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn EnumSystemGeoNames(
        class: u32,
        callback: unsafe extern "system" fn(*const u16, *mut c_void) -> i32,
        list: *mut c_void,
    ) -> i32;
    fn EnumSystemLocalesEx(
        callback: unsafe extern "system" fn(*const u16, u32, *mut c_void) -> i32,
        kinds: u32,
        list: *mut c_void,
        reserved: usize,
    ) -> i32;
    fn GetGeoInfoEx(country: *const u16, kind: u32, target: *mut u16, size: i32) -> i32;
    fn GetUserDefaultGeoName(target: *mut u16, size: i32) -> i32;
    fn SetUserGeoName(country: *const u16) -> i32;
}

/// `MiosSetUserLocale`, which only windrost has: Windows does not let programs choose the language of
/// the formats.
type SetLanguage = unsafe extern "system" fn(*const u16) -> i32;

/// `LOCALE_SLOCALIZEDDISPLAYNAME` and `LOCALE_SNAME`.
const SHOWN_NAME: u32 = 0x02;
const NAME: u32 = 0x5C;

/// A name for Windows and another for people.
pub type Named = (String, String);

unsafe extern "system" fn note(name: *const u16, list: *mut c_void) -> i32 {
    // SAFETY: it is the list of whoever asks, and Windows gives a text that ends in a null.
    unsafe {
        let units = (0..).map(|at| *name.add(at));
        let units: Vec<u16> = units.take_while(|&unit| unit != 0).collect();
        (*list.cast::<Vec<String>>()).push(String::from_utf16_lossy(&units));
    }
    1
}

unsafe extern "system" fn note_language(name: *const u16, _: u32, list: *mut c_void) -> i32 {
    // SAFETY: it is what has been received.
    unsafe { note(name, list) }
}

/// So that Åland goes with the A and not after the Z.
fn sorting_key(name: &str) -> String {
    let plain = |c: char| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        other => other,
    };
    name.to_lowercase().chars().map(plain).collect()
}

fn countries() -> Vec<Named> {
    const NATION: u32 = 16;
    const FRIENDLY_NAME: u32 = 8;
    let mut names: Vec<String> = Vec::new();
    // SAFETY: the list lasts for the whole call.
    unsafe { EnumSystemGeoNames(NATION, note, (&raw mut names).cast()) };
    let describe = |name: String| {
        let mut text = [0; 256];
        let (room, size) = (text.as_mut_ptr(), text.len() as i32);
        // SAFETY: the name ends in a null and the room is given.
        unsafe { GetGeoInfoEx(wide(&name).as_ptr(), FRIENDLY_NAME, room, size) };
        let shown = until_null(&text);
        (!shown.is_empty()).then_some((name, shown))
    };
    let mut all: Vec<Named> = names.into_iter().filter_map(describe).collect();
    all.sort_by_cached_key(|(_, shown)| sorting_key(shown));
    all
}

fn country() -> String {
    let mut name = [0; 16];
    // SAFETY: the room is given.
    unsafe { GetUserDefaultGeoName(name.as_mut_ptr(), name.len() as i32) };
    until_null(&name)
}

pub fn languages() -> Vec<Named> {
    const FROM_WINDOWS: u32 = 1;
    let mut names: Vec<String> = Vec::new();
    // SAFETY: the list lasts for the whole call.
    unsafe { EnumSystemLocalesEx(note_language, FROM_WINDOWS, (&raw mut names).cast(), 0) };
    let describe = |name: String| {
        let shown = data(wide(&name).as_ptr(), SHOWN_NAME);
        (name, shown)
    };
    let mut all: Vec<Named> = names.into_iter().map(describe).collect();
    all.sort_by_cached_key(|(_, shown)| sorting_key(shown));
    all
}

/// A drop-down list with names.
struct List {
    control: Window,
    all: Vec<Named>,
}

impl List {
    fn new(control: Window, all: Vec<Named>) -> Self {
        for (_, shown) in &all {
            control.send_text(cb::ADD, shown);
        }
        Self { control, all }
    }

    fn is_open(&self) -> bool {
        self.control.send(cb::IS_OPEN, 0, 0) != 0
    }

    fn select(&self, name: &str) {
        if !self.is_open() {
            let index = self.all.iter().position(|(own, _)| own == name);
            // None if it is not in the list.
            let index = index.unwrap_or(usize::MAX);
            self.control.send(cb::SET_SELECTED, index, 0);
        }
    }

    /// The selected one, if it is another one.
    fn chosen(&self, current: &str) -> Option<&str> {
        let index = self.control.send(cb::GET_SELECTED, 0, 0) as usize;
        let (name, _) = self.all.get(index).filter(|_| !self.is_open())?;
        (name != current).then_some(name)
    }
}

pub struct Region {
    country: List,
    /// In Windows it is only shown.
    language: Option<(List, SetLanguage)>,
    shown: Option<Window>,
    formats: Formats,
}

impl Region {
    pub fn build(builder: &mut Builder) -> Self {
        let example = Formats::example(builder);
        let country = List::new(builder.choice("País o región", COUNTRY), countries());
        // SAFETY: it is the type of that function.
        let set = find_function(c"MiosSetUserLocale")
            .map(|address| unsafe { std::mem::transmute::<*const c_void, SetLanguage>(address) });
        const NAME: &str = "Formato regional";
        let language = set.map(|set| {
            let control = builder.choice(NAME, LANGUAGE);
            (List::new(control, languages()), set)
        });
        let shown = match language {
            Some(_) => None,
            None => Some(builder.row(NAME, "")),
        };
        let formats = Formats::dates(builder, example);
        if shown.is_some() {
            builder.button("Más opciones en Windows", MORE);
        }
        let mut region = Self {
            country,
            language,
            shown,
            formats,
        };
        region.refresh();
        region
    }

    pub fn refresh(&mut self) {
        self.country.select(&country());
        if let Some((list, _)) = &self.language {
            list.select(&data(null(), NAME));
        }
        if let Some(shown) = self.shown {
            shown.set_text(&data(null(), SHOWN_NAME));
        }
        self.formats.refresh();
    }

    /// Says whether something has been chosen.
    pub fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        match id {
            MORE => {
                window.open(MORE_IN_WINDOWS);
                false
            }
            COUNTRY | LANGUAGE => cb::has_chosen(notice),
            _ => self.formats.command(id, notice),
        }
    }

    pub fn apply(&mut self) -> Result<(), String> {
        let done = |result: i32, what: &str| match result {
            0 => {
                let error = io::Error::last_os_error();
                Err(format!("No se puede cambiar {what}.\r\n\r\n{error}"))
            }
            _ => Ok(()),
        };
        let mut result = Ok(());
        let mut changed = false;
        if let Some(name) = self.country.chosen(&country()) {
            // SAFETY: the name ends in a null.
            result = done(unsafe { SetUserGeoName(wide(name).as_ptr()) }, "el país");
            changed = true;
        }
        if let Some((list, set)) = &self.language
            && let Some(name) = list.chosen(&data(null(), NAME))
        {
            // SAFETY: same as above.
            result = done(unsafe { set(wide(name).as_ptr()) }, "el formato regional");
            changed = true;
        }
        if changed {
            announce_formats();
            self.refresh();
            return result;
        }
        self.formats.apply()
    }
}

#[cfg(test)]
mod tests {
    use super::sorting_key;

    #[test]
    fn sorted_without_accents() {
        let mut names = ["Zambia", "Åland", "España", "Alemania", "Églises"];
        names.sort_by_key(|name| sorting_key(name));
        assert_eq!(names, ["Åland", "Alemania", "Églises", "España", "Zambia"]);
    }
}
