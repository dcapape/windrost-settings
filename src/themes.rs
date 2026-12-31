//! The page of the themes: everything that is chosen in the others, with a name. They are the files
//! `.theme` that Windows documents, with a section for what only windrost has.

use crate::grid::{self, Grid, Size, Theme, Tile};
use crate::look::{FITS, Kind, Look, POINTERS, swapped};
use crate::native::{Window, wide};
use crate::system;
use crate::window::{Builder, Custom, cb, field};
use std::path::{Path, PathBuf};
use std::rc::Rc;

const CHOICE: u16 = 360;
const NAME: u16 = 361;
const SAVE: u16 = 362;
const DELETE: u16 = 363;
const LINK: u16 = 364;

/// The names that come with the program: the usual look and the same one in dark.
const OWN: [&str; 2] = ["Claro", "Oscuro"];

fn own(at: usize) -> Look {
    let is_dark = at == 1;
    Look {
        is_system_dark: is_dark,
        are_programs_dark: is_dark,
        ..Look::default()
    }
}

fn folder() -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA").unwrap_or_default();
    PathBuf::from(local).join(r"Microsoft\Windows\Themes")
}

fn file_of(name: &str) -> PathBuf {
    folder().join(format!("{name}.theme"))
}

/// The names of those that have been saved.
fn saved() -> Vec<String> {
    let files = std::fs::read_dir(folder()).into_iter().flatten().flatten();
    let files = files.map(|file| file.path()).filter(|path| {
        let extension = path.extension().unwrap_or_default();
        extension.eq_ignore_ascii_case("theme")
    });
    let mut all: Vec<String> = files
        .filter_map(|path| Some(path.file_stem()?.to_string_lossy().into_owned()))
        .collect();
    all.sort_by_key(|name| name.to_lowercase());
    all
}

/// Whether it can be the name of a file.
fn is_valid(name: &str) -> bool {
    let is_own = OWN.iter().any(|own| own.eq_ignore_ascii_case(name));
    let is_strange = |letter: char| letter.is_control() || r#"\/:*?"<>|"#.contains(letter);
    !name.is_empty()
        && name.chars().count() <= 60
        && !name.ends_with('.')
        && !name.contains(is_strange)
        && !is_own
}

fn write(name: &str, look: &Look) -> String {
    let mode = |is_dark: bool| if is_dark { "Dark" } else { "Light" };
    let [_, red, green, blue] = look.color.to_be_bytes();
    let (_, style, tile) = FITS[look.fit.min(FITS.len() - 1)];
    // The plain color is that there is no picture. With turns, it is the one there is now.
    let picture = match look.kind {
        Kind::Color => "",
        Kind::Picture | Kind::Slides => &look.picture,
    };
    let mut lines = vec![
        "[Theme]".to_owned(),
        format!("DisplayName={name}"),
        String::new(),
        r"[Control Panel\Colors]".to_owned(),
        format!("Background={red} {green} {blue}"),
        String::new(),
        r"[Control Panel\Cursors]".to_owned(),
    ];
    let cursors = POINTERS.iter().zip(&look.cursors);
    lines.extend(cursors.map(|((name, _), file)| format!("{name}={file}")));
    lines.extend([
        String::new(),
        r"[Control Panel\Desktop]".to_owned(),
        format!("Wallpaper={picture}"),
        format!("TileWallpaper={tile}"),
        format!("WallpaperStyle={style}"),
        String::new(),
    ]);
    if look.kind == Kind::Slides {
        lines.extend([
            "[Slideshow]".to_owned(),
            format!("Interval={}", u64::from(look.seconds) * 1000),
            format!("Shuffle={}", u32::from(look.shuffles)),
            format!("ImagesRootPath={}", look.folder),
            String::new(),
        ]);
    }
    lines.extend([
        "[VisualStyles]".to_owned(),
        format!("AutoColorization={}", u32::from(look.is_auto)),
        format!("ColorizationColor=0XC4{:06X}", look.accent),
        format!("SystemMode={}", mode(look.is_system_dark)),
        format!("AppMode={}", mode(look.are_programs_dark)),
        String::new(),
        "[Appearance]".to_owned(),
        format!("ColorPrevalence={}", u32::from(look.has_colored_titles)),
        format!("PointerSize={}", look.pointer.size),
        format!("PointerFill={}", swapped(look.pointer.fill)),
        format!("PointerLine={}", swapped(look.pointer.line)),
        String::new(),
        "[MasterThemeSelector]".to_owned(),
        "MTSM=RJSPBS".to_owned(),
        String::new(),
    ]);
    lines.join("\r\n")
}

/// The look of a file. What it does not say is the usual, except the fields that do nothing with it.
fn parse(text: &str) -> Option<Look> {
    let mut section = "";
    let mut values = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name;
        } else if let Some((name, value)) = line.split_once('=') {
            values.push((section, name.trim(), value.trim()));
        }
    }
    let get = |section: &str, name: &str| {
        let mut same = values.iter().filter(|(of, own, _)| {
            of.eq_ignore_ascii_case(section) && own.eq_ignore_ascii_case(name)
        });
        same.next().map(|&(_, _, value)| value)
    };
    // It is what every theme has.
    get("MasterThemeSelector", "MTSM")?;
    let number = |section, name| get(section, name)?.parse::<u32>().ok();
    let is_on = |section, name| number(section, name) == Some(1);
    let is_dark = |name| get("VisualStyles", name).is_some_and(|m| m.eq_ignore_ascii_case("dark"));
    let mut look = Look::default();
    let picture = expand(get(r"Control Panel\Desktop", "Wallpaper").unwrap_or_default());
    look.kind = match (get("Slideshow", "ImagesRootPath"), picture.is_empty()) {
        (Some(_), _) => Kind::Slides,
        (None, true) => Kind::Color,
        (None, false) => Kind::Picture,
    };
    look.picture = picture;
    let style = get(r"Control Panel\Desktop", "WallpaperStyle").unwrap_or("10");
    let tile = get(r"Control Panel\Desktop", "TileWallpaper").unwrap_or("0");
    let fit = FITS.iter().position(|fit| (fit.1, fit.2) == (style, tile));
    look.fit = fit.unwrap_or(0);
    if let Some(color) = get(r"Control Panel\Colors", "Background") {
        let mut parts = color
            .split_whitespace()
            .filter_map(|part| part.parse().ok());
        if let (Some(red), Some(green), Some(blue)) = (parts.next(), parts.next(), parts.next()) {
            look.color = u32::from_be_bytes([0, red, green, blue]);
        }
    }
    if let Some(folder) = get("Slideshow", "ImagesRootPath") {
        look.folder = expand(folder);
        look.seconds = number("Slideshow", "Interval").map_or(1800, |ms| (ms / 1000).max(10));
        look.shuffles = is_on("Slideshow", "Shuffle");
    }
    let accent = get("VisualStyles", "ColorizationColor");
    let accent = accent.and_then(|text| text.get(2..));
    if let Some(accent) = accent.and_then(|digits| u32::from_str_radix(digits, 16).ok()) {
        look.accent = accent & 0xFF_FFFF;
    }
    look.is_auto = is_on("VisualStyles", "AutoColorization");
    look.is_system_dark = is_dark("SystemMode");
    look.are_programs_dark = is_dark("AppMode");
    look.has_colored_titles = is_on("Appearance", "ColorPrevalence");
    let pointer = look.pointer;
    let color = |name, usual| number("Appearance", name).map_or(usual, swapped);
    look.pointer.size = number("Appearance", "PointerSize").unwrap_or(pointer.size);
    look.pointer.fill = color("PointerFill", pointer.fill);
    look.pointer.line = color("PointerLine", pointer.line);
    for ((name, _), file) in POINTERS.iter().zip(&mut look.cursors) {
        *file = expand(get(r"Control Panel\Cursors", name).unwrap_or_default());
    }
    Some(look)
}

/// The themes of Windows write `%SystemRoot%`.
fn expand(path: &str) -> String {
    let Some((start, rest)) = path.split_once('%') else {
        return path.to_owned();
    };
    let Some((name, end)) = rest.split_once('%') else {
        return path.to_owned();
    };
    match std::env::var(name) {
        Ok(value) => format!("{start}{value}{end}"),
        Err(_) => path.to_owned(),
    }
}

/// In UTF-16 or in UTF-8. Those of old programs, letter by letter.
fn decode(bytes: &[u8]) -> String {
    if let Some(units) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let (units, _) = units.as_chunks::<2>();
        let units = units.iter().map(|&unit| u16::from_le_bytes(unit));
        return String::from_utf16_lossy(&units.collect::<Vec<_>>());
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => text.trim_start_matches('\u{FEFF}').to_owned(),
        Err(_) => bytes.iter().map(|&byte| byte as char).collect(),
    }
}

fn load(name: &str) -> Result<Look, String> {
    let bytes = std::fs::read(file_of(name)).map_err(|error| error.to_string())?;
    parse(&decode(&bytes)).ok_or_else(|| format!("«{name}» no es un tema."))
}

fn save(name: &str) -> Result<(), String> {
    let text = wide(&write(name, &Look::read()));
    let units = [0xFEFF].into_iter().chain(text).filter(|&unit| unit != 0);
    let bytes: Vec<u8> = units.flat_map(u16::to_le_bytes).collect();
    std::fs::create_dir_all(folder())
        .and_then(|()| std::fs::write(file_of(name), bytes))
        .map_err(|error| error.to_string())
}

pub struct Page {
    /// The name of the current one.
    current: Window,
    choice: Rc<Grid>,
    name: Window,
    delete: Window,
}

/// What is seen of a theme before setting it.
fn preview(look: &Look) -> grid::Look {
    let has_picture = look.kind != Kind::Color && Path::new(&look.picture).is_file();
    grid::Look::Theme(Theme {
        picture: has_picture.then(|| look.picture.clone()),
        color: look.color,
        accent: look.accent,
        is_system_dark: look.is_system_dark,
        are_programs_dark: look.are_programs_dark,
    })
}

/// Which one it is now: the saved ones are looked at first, because one can be like the usual.
fn current(saved: &[String]) -> Option<usize> {
    let now = Look::read();
    let is_same = |look: &Look| is_same(look, &now);
    let at = saved
        .iter()
        .position(|name| load(name).is_ok_and(|look| is_same(&look)));
    match at {
        Some(at) => Some(OWN.len() + at),
        None => (0..OWN.len()).find(|&at| is_same(&own(at))),
    }
}

/// What is not used does not make them different.
fn is_same(one: &Look, other: &Look) -> bool {
    let used = |look: &Look| {
        let mut look = look.clone();
        // The one that comes from the picture, and the one the turns are at, change on their own.
        if look.is_auto {
            look.accent = 0;
        }
        if look.kind != Kind::Picture {
            look.picture.clear();
        }
        if look.kind == Kind::Color {
            look.fit = 0;
        }
        if look.kind != Kind::Slides {
            look.folder.clear();
            (look.seconds, look.shuffles) = (0, false);
        }
        look
    };
    used(one) == used(other)
}

impl Page {
    pub fn build(builder: &mut Builder) -> Box<dyn Custom> {
        let current = builder.row("Tema", "");
        let choice = builder.grid(CHOICE, Size::Picture);
        let delete = builder.button("Borrar el tema", DELETE);
        builder.heading("Guardar el tema actual");
        let name = builder.field("Nombre", NAME);
        builder.button_beside("Guardar", SAVE);
        builder.note("Un tema incluye el fondo, los colores y el puntero.");
        if !system::is_mi_os() {
            builder.button("Temas de Windows", LINK);
        }
        let page = Self {
            current,
            choice,
            name,
            delete,
        };
        page.refresh();
        Box::new(page)
    }

    /// The name of the one that is chosen, if it is one that has been saved.
    fn chosen(&self) -> Option<String> {
        let at = self.choice.chosen()?.checked_sub(OWN.len())?;
        saved().into_iter().nth(at)
    }
}

impl Custom for Page {
    fn refresh(&self) {
        let saved = saved();
        let own = (0..)
            .zip(OWN)
            .map(|(at, name)| Tile::new(name, preview(&own(at))));
        let others = saved.iter().map(|name| {
            let look = load(name).unwrap_or_default();
            Tile::new(name, preview(&look))
        });
        let tiles: Vec<_> = own.chain(others).collect();
        let current = current(&saved);
        // None of them: it has been changed since.
        let name = current.map_or("Personalizado", |at| &tiles[at].name);
        self.current.set_text(name);
        self.choice.show(tiles, current);
        let is_saved = current.is_some_and(|at| at >= OWN.len());
        self.delete.enable(is_saved);
    }

    fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        match id {
            CHOICE => return cb::has_chosen(notice),
            SAVE if notice == 0 => {
                let name = self.name.text().trim().to_owned();
                if !is_valid(&name) {
                    window.error("El nombre del tema no es válido.");
                    return false;
                }
                match save(&name) {
                    Ok(()) => self.name.set_text(""),
                    Err(problem) => window.error(&problem),
                }
                self.refresh();
            }
            DELETE if notice == 0 => {
                if let Some(name) = self.chosen()
                    && let Err(error) = std::fs::remove_file(file_of(&name))
                {
                    window.error(&error.to_string());
                }
                self.refresh();
            }
            LINK if notice == 0 => window.open("ms-settings:themes"),
            NAME if notice == field::CHANGED => {}
            _ => {}
        }
        false
    }

    fn apply(&self) -> Result<(), String> {
        let Some(row) = self.choice.chosen() else {
            self.refresh();
            return Ok(());
        };
        if current(&saved()) == Some(row) {
            return Ok(());
        }
        let look = match self.chosen() {
            Some(name) => load(&name),
            None => Ok(own(row.min(OWN.len() - 1))),
        };
        let result = look.and_then(|look| look.write(&Look::read()));
        self.refresh();
        result
    }
}

/// In Windows, a button that opens its page.
pub struct Link(&'static str);

impl Link {
    pub fn build(builder: &mut Builder, text: &str, address: &'static str) -> Box<dyn Custom> {
        builder.note("Disponible en la Configuración de Windows.");
        builder.button(text, LINK);
        Box::new(Self(address))
    }
}

impl Custom for Link {
    fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        if (id, notice) == (LINK, 0) {
            window.open(self.0);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Pointer;

    fn sample() -> Look {
        let mut look = Look {
            kind: Kind::Slides,
            picture: r"C:\Fotos\día.jpg".into(),
            fit: 4,
            color: 0x12_3456,
            folder: r"C:\Fotos".into(),
            seconds: 600,
            shuffles: true,
            accent: 0xE8_1123,
            is_auto: false,
            has_colored_titles: true,
            is_system_dark: true,
            are_programs_dark: false,
            pointer: Pointer {
                size: 3,
                fill: 0xFF_0000,
                line: 0xFF_FFFF,
            },
            ..Look::default()
        };
        look.cursors[2] = r"C:\Punteros\ocupado.ani".into();
        look
    }

    #[test]
    fn a_theme_is_read_as_it_was_written() {
        for look in [sample(), own(0), own(1)] {
            assert_eq!(parse(&write("Uno", &look)), Some(look));
        }
        let picture = Look {
            kind: Kind::Picture,
            ..sample()
        };
        let read = parse(&write("Dos", &picture)).unwrap();
        assert!(is_same(&read, &picture));
        assert!(!is_same(&read, &sample()));
        assert_eq!(parse("hola"), None);
    }

    #[test]
    fn one_of_windows_is_understood() {
        let text = "; Copyright\r\n[Theme]\r\nDisplayName=Otro\r\n\
            [Control Panel\\Desktop]\r\nWallpaper=C:\\a.jpg\r\nWallpaperStyle=6\r\n\
            [VisualStyles]\r\nColorizationColor=0XC40078D4\r\nAppMode=Dark\r\n\
            [MasterThemeSelector]\r\nMTSM=DABJDKT\r\n";
        let look = parse(text).unwrap();
        assert_eq!((look.kind, look.fit), (Kind::Picture, 1));
        assert_eq!(look.accent, 0x00_78D4);
        assert!(look.are_programs_dark && !look.is_system_dark);
    }

    #[test]
    fn names_that_can_be_files() {
        for name in ["Verano", "Mi tema 2", "año"] {
            assert!(is_valid(name), "{name}");
        }
        for name in ["", "a/b", "que?", "CLARO", "punto."] {
            assert!(!is_valid(name), "{name}");
        }
    }

    #[test]
    fn the_text_of_a_file() {
        assert_eq!(decode(&[0xFF, 0xFE, b'a', 0, 0xF1, 0]), "añ");
        assert_eq!(decode("año".as_bytes()), "año");
        assert_eq!(decode(&[b'a', 0xF1]), "añ");
    }
}
