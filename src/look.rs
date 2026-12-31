//! How everything looks: what is behind the icons, the colors and the pointer. It is where Windows
//! keeps it, and what Windows does not have, where RustShell and the kernel of windrost look for it.
//! Every page reads it whole and changes its part, and a theme is all of it in a file.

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
const INTERVAL: Place = user(OWN, "Interval");
const SHUFFLE: Place = user(OWN, "Shuffle");
const ACCENT: Place = user(DWM, "AccentColor");
const TINT: Place = user(DWM, "ColorizationColor");
const TITLES: Place = user(DWM, "ColorPrevalence");
const MENU_ACCENT: Place = user(
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent",
    "AccentColorMenu",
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
    /// The files of the pointers, in the order of `POINTERS`. The empty ones are those of windrost.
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
        let picture = PICTURE.text().unwrap_or_default();
        let read = |place: &Place| place.text().unwrap_or_default();
        Self {
            kind: match KIND.number() {
                Some(2) => Kind::Slides,
                Some(1) => Kind::Color,
                _ if picture.is_empty() => Kind::Color,
                _ => Kind::Picture,
            },
            picture,
            fit: fit_of(&read(&STYLE), &read(&TILE)),
            color: COLOR
                .text()
                .and_then(|text| parse_color(&text))
                .unwrap_or(usual.color),
            folder: read(&FOLDER),
            seconds: INTERVAL.number().unwrap_or(usual.seconds),
            shuffles: is_on(&SHUFFLE, false),
            // With red in the low bits.
            accent: ACCENT.number().map_or(usual.accent, swapped),
            is_auto: is_on(&AUTO_ACCENT, false),
            has_colored_titles: is_on(&TITLES, false),
            is_system_dark: !is_on(&LIGHT_SYSTEM, true),
            are_programs_dark: !is_on(&LIGHT_PROGRAMS, true),
            pointer: Pointer::read().unwrap_or_default(),
            cursors: POINTERS
                .iter()
                .map(|(name, _)| read(&user(CURSORS, name)))
                .collect(),
        }
    }

    /// Changes something of it, and tells everyone. Outside windrost it does nothing: there the pages
    /// open those of Windows.
    pub fn change(change: impl FnOnce(&mut Self)) -> Result<(), String> {
        let old = Self::read();
        let mut new = old.clone();
        change(&mut new);
        new.write(&old)
    }

    /// Sets what is not as in `old`.
    pub fn write(&self, old: &Self) -> Result<(), String> {
        if self == old || !system::is_mi_os() {
            return Ok(());
        }
        let result = self.set(old);
        // Also if it could not all be done.
        announce("ImmersiveColorSet");
        result
    }

    fn set(&self, old: &Self) -> Result<(), String> {
        let check = |result: std::io::Result<()>| result.map_err(|error| error.to_string());
        let text = |place: &Place, now: &str| check(place.set_text(now));
        let number = |place: &Place, now: u32| check(place.set_number(now));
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
            number(&INTERVAL, self.seconds)?;
        }
        if self.shuffles != old.shuffles {
            number(&SHUFFLE, self.shuffles.into())?;
        }
        if self.picture != old.picture || self.kind != old.kind {
            match self.kind {
                Kind::Picture => set_wallpaper(&self.picture)?,
                Kind::Color | Kind::Slides => {
                    text(&PICTURE, &self.picture)?;
                    number(&KIND, if self.kind == Kind::Color { 1 } else { 2 })?;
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
        if self.pointer != old.pointer && !self.pointer.write() {
            return Err("No se puede cambiar el puntero.".into());
        }
        if self.cursors != old.cursors {
            for ((name, _), (now, before)) in
                POINTERS.iter().zip(self.cursors.iter().zip(&old.cursors))
            {
                if now != before {
                    text(&user(CURSORS, name), now)?;
                }
            }
            const SET_CURSORS: u32 = 0x57;
            parameters(SET_CURSORS, None);
        }
        Ok(())
    }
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

/// The pictures that come with the system, which are in the folders of that one.
pub fn own_pictures() -> Vec<String> {
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let files_of = |folder: PathBuf| std::fs::read_dir(folder).into_iter().flatten().flatten();
    let folders = files_of(PathBuf::from(windows).join(r"Web\Wallpaper"));
    let mut all: Vec<_> = folders
        .flat_map(|folder| files_of(folder.path()))
        .map(|file| file.path().to_string_lossy().into_owned())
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
