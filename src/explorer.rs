//! What Windows has a function for, and windrost only a place in the registry: the background, the
//! icons of the desktop and hiding the taskbar. It is only used in Windows.

use crate::com::{ANYWHERE, Guid, Object, create, free, guid};
use crate::look::{FITS, Kind, Look, swapped};
use crate::native::{find_in, read_wide, wide};
use std::ffi::c_void;
use std::path::Path;
use std::ptr::{null, null_mut};

type This = *mut c_void;

fn check(status: i32) -> Result<(), String> {
    match status {
        0.. => Ok(()),
        error => Err(std::io::Error::from_raw_os_error(error).to_string()),
    }
}

fn missing() -> String {
    "Windows no ofrece esta función.".into()
}

// --- The background ---

const WALLPAPER_CLASS: Guid = guid(0xC2CF3110_460E_4FC1_B9D0_8A1C0C9CC4BD);
const WALLPAPER: Guid = guid(0xB92B56A9_8B55_4E14_9A89_0199BBB6F93B);
const ITEM: Guid = guid(0x43826D1E_E718_42EE_BC55_A1E261C37BFE);
const ITEMS: Guid = guid(0xB63EA76D_1F85_456F_A19C_48159EFA858B);

/// What `IDesktopWallpaper` calls each of `FITS`.
const POSITIONS: [u32; FITS.len()] = [4, 3, 2, 0, 1];

fn wallpaper() -> Option<Object> {
    create(&WALLPAPER_CLASS, ANYWHERE, &WALLPAPER)
}

/// The folder, as the list that a slideshow takes.
fn items_of(folder: &str) -> Option<Object> {
    type Parse = unsafe extern "system" fn(*const u16, This, *const Guid, *mut This) -> i32;
    type Gather = unsafe extern "system" fn(This, *const Guid, *mut This) -> i32;
    let parse = find_in("shell32.dll", c"SHCreateItemFromParsingName")?;
    let gather = find_in("shell32.dll", c"SHCreateShellItemArrayFromShellItem")?;
    let folder = wide(folder);
    // SAFETY: they are the types of those functions, and the text ends in a null.
    unsafe {
        let parse = std::mem::transmute::<*const c_void, Parse>(parse);
        let gather = std::mem::transmute::<*const c_void, Gather>(gather);
        let item = Object::given(|target| parse(folder.as_ptr(), null_mut(), &ITEM, target))?;
        Object::given(|target| gather(item.0, &ITEMS, target))
    }
}

/// The folder of the pictures that take turns.
pub fn slideshow_folder() -> Option<String> {
    type Slides = unsafe extern "system" fn(This, *mut This) -> i32;
    type At = unsafe extern "system" fn(This, u32, *mut This) -> i32;
    type Name = unsafe extern "system" fn(This, u32, *mut usize) -> i32;
    const FILE_PATH: u32 = 0x8005_8000;
    let wallpaper = wallpaper()?;
    // SAFETY: they are `GetSlideshow`, `GetItemAt` and `GetDisplayName`, whose text has to be freed.
    let path = unsafe {
        let items = Object::given(|target| wallpaper.method::<Slides>(13)(wallpaper.0, target))?;
        let item = Object::given(|target| items.method::<At>(8)(items.0, 0, target))?;
        let mut text = 0;
        if item.method::<Name>(5)(item.0, FILE_PATH, &mut text) < 0 {
            return None;
        }
        let path = read_wide(text as *const u16);
        free(text);
        path
    };
    let path = Path::new(&path);
    // It may be the folder, or the pictures that were chosen one by one.
    let folder = if path.is_dir() { path } else { path.parent()? };
    Some(folder.to_string_lossy().into_owned())
}

/// Puts the background of `look`, where it is not that of `old`.
pub fn set_background(look: &Look, old: &Look) -> Result<(), String> {
    type Number = unsafe extern "system" fn(This, u32) -> i32;
    type Picture = unsafe extern "system" fn(This, *const u16, *const u16) -> i32;
    type Slides = unsafe extern "system" fn(This, This) -> i32;
    type Turns = unsafe extern "system" fn(This, u32, u32) -> i32;
    let wallpaper = wallpaper().ok_or_else(missing)?;
    let this = wallpaper.0;
    let has_other_kind = look.kind != old.kind;
    // SAFETY: they are the functions of `IDesktopWallpaper` in those places.
    unsafe {
        if has_other_kind && old.kind == Kind::Color {
            check(wallpaper.method::<Number>(18)(this, 1))?;
        }
        if look.color != old.color {
            check(wallpaper.method::<Number>(8)(this, swapped(look.color)))?;
        }
        if look.fit != old.fit {
            let position = POSITIONS[look.fit.min(POSITIONS.len() - 1)];
            check(wallpaper.method::<Number>(10)(this, position))?;
        }
        match look.kind {
            Kind::Picture if has_other_kind || look.picture != old.picture => {
                let path = wide(&look.picture);
                // In all the screens.
                check(wallpaper.method::<Picture>(3)(this, null(), path.as_ptr()))?;
            }
            // `Enable`.
            Kind::Color if has_other_kind => check(wallpaper.method::<Number>(18)(this, 0))?,
            Kind::Slides => {
                if has_other_kind || look.folder != old.folder {
                    let items = items_of(&look.folder)
                        .ok_or_else(|| format!("No se puede abrir «{}».", look.folder))?;
                    check(wallpaper.method::<Slides>(12)(this, items.0))?;
                }
                let is_same = (look.seconds, look.shuffles) == (old.seconds, old.shuffles);
                if has_other_kind || !is_same {
                    let every = look.seconds.saturating_mul(1000);
                    let options = wallpaper.method::<Turns>(14);
                    check(options(this, look.shuffles.into(), every))?;
                }
            }
            Kind::Picture | Kind::Color => {}
        }
    }
    Ok(())
}

// --- The icons of the desktop ---

const WINDOWS_CLASS: Guid = guid(0x9BA05972_F6A8_11CF_A442_00A0C90A8F39);
const WINDOWS: Guid = guid(0x85CB6900_4D95_11CF_960C_0080C7F4EE85);
const PROVIDER: Guid = guid(0x6D5140C1_7436_11CE_8034_00AA006009FA);
const TOP_BROWSER: Guid = guid(0x4C96BE40_915C_11CF_99D3_00AA004AE837);
const BROWSER: Guid = guid(0x000214E2_0000_0000_C000_000000000046);
const FOLDER_VIEW: Guid = guid(0x1AF3A467_214F_4298_908E_06B03E0B39F9);

/// `VARIANT`.
#[repr(C)]
#[derive(Default)]
struct Variant {
    kind: u16,
    rest: [u16; 3],
    data: [usize; 2],
}

/// `SORTCOLUMN`: a `PROPERTYKEY` and the direction.
#[repr(C)]
#[derive(Clone, Copy)]
struct Column(Guid, u32, i32);

/// The columns that can be chosen, in the order of the page.
const STORAGE: Guid = guid(0xB725F130_47EF_101A_A5F1_02608C9EEBAC);
const COLUMNS: [u32; 3] = [10, 12, 14];

/// The view that shows the desktop, `IFolderView2`, which is in the process of Explorer.
pub struct Desktop(Object);

impl Desktop {
    pub fn open() -> Option<Self> {
        type Find = unsafe extern "system" fn(
            This,
            *const Variant,
            *const Variant,
            i32,
            *mut i32,
            i32,
            *mut This,
        ) -> i32;
        type Service = unsafe extern "system" fn(This, *const Guid, *const Guid, *mut This) -> i32;
        type View = unsafe extern "system" fn(This, *mut This) -> i32;
        const LONG: u16 = 3;
        const DESKTOP: i32 = 8;
        const NEEDS_OBJECT: i32 = 1;
        // Its folder is the number zero.
        let place = Variant {
            kind: LONG,
            ..Variant::default()
        };
        let nothing = Variant::default();
        let mut window = 0;
        let all = create(&WINDOWS_CLASS, ANYWHERE, &WINDOWS)?;
        // SAFETY: they are `FindWindowSW`, `QueryService` and `QueryActiveShellView`.
        unsafe {
            let find = all.method::<Find>(15);
            let found = Object::given(|target| {
                let (place, nothing) = (&raw const place, &raw const nothing);
                find(
                    all.0,
                    place,
                    nothing,
                    DESKTOP,
                    &mut window,
                    NEEDS_OBJECT,
                    target,
                )
            })?;
            let provider = found.query(&PROVIDER)?;
            let service = provider.method::<Service>(3);
            let browser =
                Object::given(|target| service(provider.0, &TOP_BROWSER, &BROWSER, target))?;
            let view = Object::given(|target| browser.method::<View>(15)(browser.0, target))?;
            view.query(&FOLDER_VIEW).map(Self)
        }
    }

    /// In pixels.
    pub fn icon_size(&self) -> Option<u32> {
        type Get = unsafe extern "system" fn(This, *mut u32, *mut i32) -> i32;
        let (mut mode, mut size) = (0, 0);
        // SAFETY: it is `GetViewModeAndIconSize`.
        let status = unsafe { self.0.method::<Get>(36)(self.0.0, &mut mode, &mut size) };
        (status >= 0).then(|| u32::try_from(size).ok())?
    }

    pub fn set_icon_size(&self, pixels: u32) -> Result<(), String> {
        type Set = unsafe extern "system" fn(This, u32, i32) -> i32;
        const ICONS: u32 = 1;
        // SAFETY: it is `SetViewModeAndIconSize`.
        check(unsafe { self.0.method::<Set>(35)(self.0.0, ICONS, pixels as i32) })
    }

    /// Which of the three columns gives the order, if it is one of them.
    pub fn sort(&self) -> Option<usize> {
        type Get = unsafe extern "system" fn(This, *mut Column, i32) -> i32;
        let mut column = Column(STORAGE, 0, 0);
        // SAFETY: it is `GetSortColumns`, with room for one.
        let status = unsafe { self.0.method::<Get>(28)(self.0.0, &mut column, 1) };
        let is_known = status >= 0 && column.0 == STORAGE;
        COLUMNS.iter().position(|&one| is_known && one == column.1)
    }

    pub fn set_sort(&self, which: usize) -> Result<(), String> {
        type Set = unsafe extern "system" fn(This, *const Column, i32) -> i32;
        const ASCENDING: i32 = 1;
        const DESCENDING: i32 = -1;
        // The names from the A, and the largest and the newest first.
        let direction = if which == 0 { ASCENDING } else { DESCENDING };
        let column = Column(STORAGE, COLUMNS[which.min(2)], direction);
        // SAFETY: it is `SetSortColumns`, with one.
        check(unsafe { self.0.method::<Set>(27)(self.0.0, &column, 1) })
    }

    pub fn show_icons(&self, are_shown: bool) -> Result<(), String> {
        type Set = unsafe extern "system" fn(This, u32, u32) -> i32;
        const NO_ICONS: u32 = 0x1000;
        let flags = if are_shown { 0 } else { NO_ICONS };
        // SAFETY: it is `SetCurrentFolderFlags`.
        check(unsafe { self.0.method::<Set>(24)(self.0.0, NO_ICONS, flags) })
    }
}

/// Shows the extensions of the files, or not, in all the folders.
pub fn show_extensions(are_shown: bool) -> Result<(), String> {
    type Set = unsafe extern "system" fn(*mut [u32; 16], u32, i32);
    type Tell = unsafe extern "system" fn(i32, u32, *const c_void, *const c_void);
    /// `SSF_SHOWEXTENSIONS`, and its bit in `SHELLSTATE`.
    const WHICH: u32 = 0x2;
    const BIT: u32 = 0x2;
    const ALL_CHANGED: i32 = 0x0800_0000;
    let set = find_in("shell32.dll", c"SHGetSetSettings").ok_or_else(missing)?;
    let tell = find_in("shell32.dll", c"SHChangeNotify").ok_or_else(missing)?;
    // With more room than it needs.
    let mut state = [0; 16];
    // SAFETY: they are the types of those functions.
    unsafe {
        let set = std::mem::transmute::<*const c_void, Set>(set);
        set(&mut state, WHICH, 0);
        state[0] = if are_shown {
            state[0] | BIT
        } else {
            state[0] & !BIT
        };
        set(&mut state, WHICH, 1);
        std::mem::transmute::<*const c_void, Tell>(tell)(ALL_CHANGED, 0, null(), null());
    }
    Ok(())
}

// --- The taskbar ---

/// `APPBARDATA`.
#[repr(C)]
#[derive(Default)]
struct Bar {
    size: u32,
    window: usize,
    message: u32,
    edge: u32,
    area: [i32; 4],
    data: isize,
}

fn ask_taskbar(what: u32, data: isize) -> usize {
    type Ask = unsafe extern "system" fn(u32, *mut Bar) -> usize;
    let mut bar = Bar {
        size: size_of::<Bar>() as u32,
        data,
        ..Bar::default()
    };
    find_in("shell32.dll", c"SHAppBarMessage").map_or(0, |address| {
        // SAFETY: it is the type of that function, and the structure says its size.
        unsafe { std::mem::transmute::<*const c_void, Ask>(address)(what, &mut bar) }
    })
}

const HIDES: usize = 1;

pub fn taskbar_hides() -> bool {
    const GET_STATE: u32 = 4;
    ask_taskbar(GET_STATE, 0) & HIDES != 0
}

pub fn hide_taskbar(hides: bool) {
    const SET_STATE: u32 = 10;
    const ON_TOP: usize = 2;
    let state = if hides { ON_TOP | HIDES } else { ON_TOP };
    ask_taskbar(SET_STATE, state as isize);
}

/// The accent and the ones that Windows makes from it, from the lightest to the darkest, and the one
/// that contrasts with them, as `AccentPalette` has them.
pub fn palette(accent: u32) -> Vec<u8> {
    const CONTRAST: u32 = 0xF7_630C;
    let mix = |with: u32, percent: u32| {
        let part = |shift: u32| {
            let (one, other) = (accent >> shift & 0xFF, with >> shift & 0xFF);
            ((one * (100 - percent) + other * percent) / 100) << shift
        };
        part(16) | part(8) | part(0)
    };
    let light = [60, 40, 20].map(|percent| mix(0xFF_FFFF, percent));
    let dark = [20, 40, 60].map(|percent| mix(0, percent));
    let all = light.into_iter().chain([accent]).chain(dark);
    let all = all.chain([CONTRAST]);
    all.flat_map(|color| {
        let [_, red, green, blue] = color.to_be_bytes();
        [red, green, blue, 0]
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_accent_is_in_the_middle_of_its_palette() {
        let palette = palette(0x00_78D7);
        assert_eq!(palette.len(), 32);
        assert_eq!(palette[12..16], [0x00, 0x78, 0xD7, 0]);
        let light = |at: usize| palette[at * 4 + 1];
        assert!((0..6).all(|at| light(at) > light(at + 1)));
    }
}
