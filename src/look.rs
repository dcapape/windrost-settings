//! How everything looks: what is behind the icons, the colors and the pointer. It is where Windows
//! keeps it, and what Windows does not have, where RustShell and the kernel of windrost look for it.
//! Every page reads it whole and changes its part, and a theme is all of it in a file.

use crate::explorer;
use crate::native::{announce, find_in, wide};
use crate::registry::{Place, Root};
use crate::system;
use std::ffi::c_void;
use std::path::PathBuf;

const fn user(path: &'static str, name: &'static str) -> Place {
    Place {
        root: Root::User,
        path,
        name,
    }
}

const DESKTOP: &str = r"Control Panel\Desktop";
const DWM: &str = r"Software\Microsoft\Windows\DWM";
const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const TURNS: &str = r"Control Panel\Personalization\Desktop Slideshow";
/// The folder of the pictures that take turns, which Windows does not keep as text.
const OWN: &str = r"Software\RustShell\Background";
const CURSORS: &str = r"Control Panel\Cursors";

const PICTURE: Place = user(DESKTOP, "WallPaper");
const STYLE: Place = user(DESKTOP, "WallpaperStyle");
const TILE: Place = user(DESKTOP, "TileWallpaper");
const AUTO_ACCENT: Place = user(DESKTOP, "AutoColorization");
const COLOR: Place = user(r"Control Panel\Colors", "Background");
const KIND: Place = user(
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\Wallpapers",
    "BackgroundType",
);
const FOLDER: Place = user(OWN, "Folder");
/// In milliseconds.
const INTERVAL: Place = user(TURNS, "Interval");
const SHUFFLE: Place = user(TURNS, "Shuffle");
/// Where they were before, the first one in seconds.
const OLD_INTERVAL: Place = user(OWN, "Interval");
const OLD_SHUFFLE: Place = user(OWN, "Shuffle");
const ACCENT: Place = user(DWM, "AccentColor");
const TINT: Place = user(DWM, "ColorizationColor");
const TITLES: Place = user(DWM, "ColorPrevalence");
const MENU_ACCENT: Place = user(
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent",
    "AccentColorMenu",
);
const START_ACCENT: Place = user(
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent",
    "StartColorMenu",
);
const PALETTE: Place = user(
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent",
    "AccentPalette",
);
const LIGHT_SYSTEM: Place = user(PERSONALIZE, "SystemUsesLightTheme");
const LIGHT_PROGRAMS: Place = user(PERSONALIZE, "AppsUseLightTheme");

/// The accent when none has been chosen, as `0xRRGGBB`.
pub const USUAL_ACCENT: u32 = 0x00_78D7;
/// The color of the desktop when none has been chosen, which is that of RustShell.
pub const USUAL_COLOR: u32 = 0x25_3956;

/// The pointers that can be changed: how Windows calls them and what they are for.
pub const POINTERS: [(&str, &str); 13] = [
    ("Arrow", "Selección normal"),
    ("Help", "Selección de ayuda"),
    ("AppStarting", "Trabajando en segundo plano"),
    ("Wait", "Ocupado"),
    ("Crosshair", "Selección de precisión"),
    ("IBeam", "Selección de texto"),
    ("No", "No disponible"),
    ("SizeNS", "Cambiar el alto"),
    ("SizeWE", "Cambiar el ancho"),
    ("SizeNWSE", "Cambiar en diagonal 1"),
    ("SizeNESW", "Cambiar en diagonal 2"),
    ("SizeAll", "Mover"),
    ("Hand", "Selección de vínculo"),
];

/// The files that Windows uses when no others are chosen, in the same order. Without a name, it draws
/// the oldest ones.
const FILES_OF_WINDOWS: [&str; POINTERS.len()] = [
    "aero_arrow.cur",
    "aero_helpsel.cur",
    "aero_working.ani",
    "aero_busy.ani",
    "",
    "",
    "aero_unavail.cur",
    "aero_ns.cur",
    "aero_ew.cur",
    "aero_nwse.cur",
    "aero_nesw.cur",
    "aero_move.cur",
    "aero_link.cur",
];

/// The usual file of that pointer, which windrost does not need.
fn usual_file(which: usize) -> String {
    let name = FILES_OF_WINDOWS[which];
    if name.is_empty() || system::is_mi_os() {
        return String::new();
    }
    let path = system::folder().join("Cursors").join(name);
    match path.is_file() {
        true => path.to_string_lossy().into_owned(),
        false => String::new(),
    }
}

/// The file of each pointer. The usual ones are left empty.
fn read_cursors() -> Vec<String> {
    let all = POINTERS.iter().enumerate();
    all.map(|(which, (name, _))| {
        let file = user(CURSORS, name).text().unwrap_or_default();
        match file.eq_ignore_ascii_case(&usual_file(which)) {
            true => String::new(),
            false => file,
        }
    })
    .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    Picture,
    #[default]
    Color,
    Slides,
}

/// How a picture that is not like the screen is placed, with the two values of Windows.
pub const FITS: [(&str, &str, &str); 5] = [
    ("Rellenar", "10", "0"),
    ("Ajustar", "6", "0"),
    ("Estirar", "2", "0"),
    ("Centrar", "0", "0"),
    ("Mosaico", "0", "1"),
];

/// How the pointer is drawn: how many times its size, and its two colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointer {
    pub size: u32,
    pub fill: u32,
    pub line: u32,
}

impl Default for Pointer {
    fn default() -> Self {
        Self {
            size: 1,
            fill: 0xFF_FFFF,
            line: 0,
        }
    }
}

impl Pointer {
    pub const LARGEST: u32 = 6;

    /// Of that color, with an edge that is seen on it.
    pub fn painted(self, fill: u32) -> Self {
        let line = match lightness(fill) > 100 {
            true => 0,
            false => 0xFF_FFFF,
        };
        Self { fill, line, ..self }
    }

    fn read() -> Option<Self> {
        let address = find_in("user32.dll", c"MiosGetPointerLook")?;
        let mut look = [0_u32; 3];
        // SAFETY: it is the type of that function of windrost.
        let found = unsafe {
            let get: unsafe extern "system" fn(*mut [u32; 3]) -> i32 = std::mem::transmute(address);
            get(&mut look)
        };
        let [size, fill, line] = look;
        (found != 0).then_some(Self { size, fill, line })
    }

    fn write(self) -> bool {
        let Some(address) = find_in("user32.dll", c"MiosSetPointerLook") else {
            return false;
        };
        let look = [self.size.clamp(1, Self::LARGEST), self.fill, self.line];
        // SAFETY: it is the type of that function of windrost.
        unsafe {
            let set: unsafe extern "system" fn(*const [u32; 3]) -> i32 =
                std::mem::transmute(address);
            set(&look) != 0
        }
    }
}

/// How light it looks, up to 255.
fn lightness(color: u32) -> u32 {
    let [_, red, green, blue] = color.to_be_bytes().map(u32::from);
    (red * 299 + green * 587 + blue * 114) / 1000
}

#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub kind: Kind,
    /// The picture, which is kept while it is not used.
    pub picture: String,
    /// Which of `FITS`.
    pub fit: usize,
    /// `0xRRGGBB`, like the others.
    pub color: u32,
    pub folder: String,
    pub seconds: u32,
    pub shuffles: bool,
    pub accent: u32,
    /// The accent comes from the picture.
    pub is_auto: bool,
    pub has_colored_titles: bool,
    pub is_system_dark: bool,
    pub are_programs_dark: bool,
    pub pointer: Pointer,
    /// The files of the pointers, in the order of `POINTERS`. The empty ones are those of
    /// the system.
    pub cursors: Vec<String>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            kind: Kind::Color,
            picture: String::new(),
            fit: 0,
            color: USUAL_COLOR,
            folder: String::new(),
            seconds: 1800,
            shuffles: false,
            accent: USUAL_ACCENT,
            is_auto: false,
            has_colored_titles: false,
            is_system_dark: false,
            are_programs_dark: false,
            pointer: Pointer::default(),
            cursors: vec![String::new(); POINTERS.len()],
        }
    }
}

pub const fn swapped(color: u32) -> u32 {
    color >> 16 & 0xFF | color & 0xFF00 | (color & 0xFF) << 16
}

/// The three numbers of `Control Panel\Colors`.
fn parse_color(text: &str) -> Option<u32> {
    let mut parts = text.split_whitespace().map(|part| part.parse::<u8>().ok());
    let mut next = || parts.next().flatten();
    Some(u32::from_be_bytes([0, next()?, next()?, next()?]))
}

fn write_color(color: u32) -> String {
    let [_, red, green, blue] = color.to_be_bytes();
    format!("{red} {green} {blue}")
}

fn is_on(place: &Place, usual: bool) -> bool {
    place.number().map_or(usual, |number| number != 0)
}

fn fit_of(style: &str, tile: &str) -> usize {
    let is_tiled = style == "0" && tile == "1";
    let found = FITS.iter().position(|fit| {
        // The mosaic is told apart from the centered one by the other value.
        fit.1 == style && (style != "0" || (fit.2 == "1") == is_tiled)
    });
    found.unwrap_or(0)
}

impl Look {
    pub fn read() -> Self {
        let usual = Self::default();
        // While they take turns, Windows leaves here a copy of its own.
        let picture = PICTURE.text().unwrap_or_default();
        let picture = Some(picture).filter(|path| !path.ends_with(r"\TranscodedWallpaper"));
        let picture = picture.unwrap_or_default();
        let read = |place: &Place| place.text().unwrap_or_default();
        let kind = match KIND.number() {
            Some(2) => Kind::Slides,
            Some(1) => Kind::Color,
            _ if picture.is_empty() => Kind::Color,
            _ => Kind::Picture,
        };
        Self {
            kind,
            picture,
            fit: fit_of(&read(&STYLE), &read(&TILE)),
            color: COLOR
                .text()
                .and_then(|text| parse_color(&text))
                .unwrap_or(usual.color),
            folder: slides_folder(kind),
            seconds: match INTERVAL.number() {
                Some(interval) => interval / 1000,
                None => OLD_INTERVAL.number().unwrap_or(usual.seconds),
            },
            shuffles: is_on(&SHUFFLE, is_on(&OLD_SHUFFLE, false)),
            // With red in the low bits.
            accent: ACCENT.number().map_or(usual.accent, swapped),
            is_auto: is_on(&AUTO_ACCENT, false),
            has_colored_titles: is_on(&TITLES, false),
            is_system_dark: !is_on(&LIGHT_SYSTEM, true),
            are_programs_dark: !is_on(&LIGHT_PROGRAMS, true),
            pointer: Pointer::read().unwrap_or_default(),
            cursors: read_cursors(),
        }
    }

    /// Changes something of it, and tells everyone.
    pub fn change(change: impl FnOnce(&mut Self)) -> Result<(), String> {
        let old = Self::read();
        let mut new = old.clone();
        change(&mut new);
        new.write(&old)
    }

    /// Sets what is not as in `old`.
    pub fn write(&self, old: &Self) -> Result<(), String> {
        if self == old {
            return Ok(());
        }
        let result = self.set(old);
        // Also if it could not all be done.
        announce("ImmersiveColorSet");
        result
    }

    fn has_other_background(&self, old: &Self) -> bool {
        let background = |look: &Self| {
            let turns = (look.folder.clone(), look.seconds, look.shuffles);
            (look.kind, look.picture.clone(), look.fit, look.color, turns)
        };
        background(self) != background(old)
    }

    fn set(&self, old: &Self) -> Result<(), String> {
        let check = |result: std::io::Result<()>| result.map_err(|error| error.to_string());
        let text = |place: &Place, now: &str| check(place.set_text(now));
        let number = |place: &Place, now: u32| check(place.set_number(now));
        let is_mi_os = system::is_mi_os();
        if !is_mi_os && self.has_other_background(old) {
            explorer::set_background(self, old)?;
        }
        if (self.fit, self.kind) != (old.fit, old.kind) {
            let (_, style, tile) = FITS[self.fit.min(FITS.len() - 1)];
            text(&STYLE, style)?;
            text(&TILE, tile)?;
        }
        if self.color != old.color {
            text(&COLOR, &write_color(self.color))?;
        }
        if self.folder != old.folder {
            text(&FOLDER, &self.folder)?;
        }
        if self.seconds != old.seconds {
            number(&INTERVAL, self.seconds.saturating_mul(1000))?;
        }
        if self.shuffles != old.shuffles {
            number(&SHUFFLE, self.shuffles.into())?;
        }
        if self.picture != old.picture || self.kind != old.kind {
            let kind = match self.kind {
                Kind::Picture => 0,
                Kind::Color => 1,
                Kind::Slides => 2,
            };
            match self.kind {
                // Windows has already put it.
                _ if !is_mi_os => number(&KIND, kind)?,
                Kind::Picture => set_wallpaper(&self.picture)?,
                Kind::Color | Kind::Slides => {
                    text(&PICTURE, &self.picture)?;
                    number(&KIND, kind)?;
                }
            }
        }
        if self.is_auto != old.is_auto {
            number(&AUTO_ACCENT, self.is_auto.into())?;
        }
        if self.accent != old.accent {
            const OPAQUE: u32 = 0xFF00_0000;
            let kept = swapped(self.accent) | OPAQUE;
            number(&ACCENT, kept)?;
            number(&MENU_ACCENT, kept)?;
            // This one, with red in the high bits.
            number(&TINT, 0xC400_0000 | self.accent)?;
            if !is_mi_os {
                let palette = explorer::palette(self.accent);
                let [red, green, blue] = [palette[16], palette[17], palette[18]];
                number(&START_ACCENT, u32::from_le_bytes([red, green, blue, 0xFF]))?;
                check(PALETTE.set_bytes(&palette))?;
            }
        }
        if self.has_colored_titles != old.has_colored_titles {
            number(&TITLES, self.has_colored_titles.into())?;
        }
        if self.is_system_dark != old.is_system_dark {
            number(&LIGHT_SYSTEM, (!self.is_system_dark).into())?;
        }
        if self.are_programs_dark != old.are_programs_dark {
            number(&LIGHT_PROGRAMS, (!self.are_programs_dark).into())?;
        }
        // Windows has no function for its size and its color.
        if is_mi_os && self.pointer != old.pointer && !self.pointer.write() {
            return Err("No se puede cambiar el puntero.".into());
        }
        if self.cursors != old.cursors {
            let files = self.cursors.iter().zip(&old.cursors);
            for (which, ((name, _), (now, before))) in POINTERS.iter().zip(files).enumerate() {
                if now != before {
                    let usual = now.is_empty().then(|| usual_file(which));
                    text(&user(CURSORS, name), usual.as_ref().unwrap_or(now))?;
                }
            }
            const SET_CURSORS: u32 = 0x57;
            parameters(SET_CURSORS, None);
        }
        Ok(())
    }
}

/// In Windows, the one that is in use may have been chosen in its own page.
fn slides_folder(kind: Kind) -> String {
    let found = match kind {
        Kind::Slides if !system::is_mi_os() => explorer::slideshow_folder(),
        _ => None,
    };
    found.or_else(|| FOLDER.text()).unwrap_or_default()
}

/// `SystemParametersInfoW`, with a text or nothing.
fn parameters(what: u32, text: Option<&str>) -> bool {
    const KEEP_AND_TELL: u32 = 1 | 2;
    let Some(address) = find_in("user32.dll", c"SystemParametersInfoW") else {
        return false;
    };
    let text = text.map(wide);
    let text = text.as_ref().map_or(std::ptr::null(), |text| text.as_ptr());
    // SAFETY: it is the type of that function, and the text ends in a null.
    unsafe {
        let set: unsafe extern "system" fn(u32, u32, *const c_void, u32) -> i32 =
            std::mem::transmute(address);
        set(what, 0, text.cast(), KEEP_AND_TELL) != 0
    }
}

fn set_wallpaper(path: &str) -> Result<(), String> {
    const SET_WALLPAPER: u32 = 0x14;
    match parameters(SET_WALLPAPER, Some(path)) {
        true => Ok(()),
        false => Err(format!("No se puede poner la imagen.\r\n\r\n{path}")),
    }
}

/// The folders of Windows also have a `Desktop.ini`.
fn is_picture(path: &std::path::Path) -> bool {
    let extension = path.extension().unwrap_or_default();
    let known = ["jpg", "jpeg", "png", "bmp", "gif", "webp"];
    known.iter().any(|one| extension.eq_ignore_ascii_case(one))
}

/// The pictures that come with the system, which are in the folders of that one.
pub fn own_pictures() -> Vec<String> {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let files_of = |folder: PathBuf| std::fs::read_dir(folder).into_iter().flatten().flatten();
    let folders = files_of(PathBuf::from(windows).join(r"Web\Wallpaper"));
    let mut all: Vec<_> = folders
        .flat_map(|folder| files_of(folder.path()))
        .map(|file| file.path())
        .filter(|path| is_picture(path))
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    all.sort();
    all
}

/// The name of a file, without its folder or its extension.
pub fn name_of(path: &str) -> String {
    let path = std::path::Path::new(path);
    let name = path.file_stem().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_pictures_are_offered() {
        let is_picture = |name: &str| is_picture(std::path::Path::new(name));
        assert!(is_picture("img0.JPG") && is_picture("a.png"));
        assert!(!is_picture("Desktop.ini") && !is_picture("jpg"));
    }

    #[test]
    fn colors_are_written_as_windows_does() {
        assert_eq!(write_color(0x25_3956), "37 57 86");
        assert_eq!(parse_color("37 57 86"), Some(0x25_3956));
        assert_eq!(parse_color("37 57"), None);
        assert_eq!(parse_color("37 57 256"), None);
        assert_eq!(swapped(0x12_3456), 0x56_3412);
    }

    #[test]
    fn fits_are_told_apart() {
        for (at, (_, style, tile)) in FITS.iter().enumerate() {
            assert_eq!(fit_of(style, tile), at);
        }
        assert_eq!(fit_of("", ""), 0);
        assert_eq!(fit_of("10", "1"), 0);
    }

    #[test]
    fn the_edge_of_the_pointer_is_seen() {
        let pointer = Pointer::default();
        assert_eq!(pointer.painted(0xFF_FFFF), pointer);
        assert_eq!(pointer.painted(0).line, 0xFF_FFFF);
        assert_eq!(pointer.painted(0xFF_FF00).line, 0);
        assert_eq!(pointer.painted(0x00_00A0).line, 0xFF_FFFF);
    }
}
