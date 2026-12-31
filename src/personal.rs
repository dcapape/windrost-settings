//! The pages of the background, the colors, the desktop, Start and the pointer. What they choose is in
//! `look.rs`.

use crate::look::{FITS, Kind, Look, POINTERS, Pointer, USUAL_ACCENT, name_of, own_pictures};
use crate::native::{Window, announce_change, choose_color, choose_file, choose_folder};
use crate::registry::{Place, Root};
use crate::system;
use crate::themes::Link;
use crate::window::{Builder, Custom, Slider, cb};
use std::cell::RefCell;

const KIND: u16 = 370;
const PICTURE: u16 = 371;
const BROWSE: u16 = 372;
const FIT: u16 = 373;
const COLOR: u16 = 374;
const OTHER_COLOR: u16 = 375;
const FOLDER: u16 = 376;
const INTERVAL: u16 = 377;
const SHUFFLE: u16 = 378;
const SYSTEM_MODE: u16 = 380;
const PROGRAMS_MODE: u16 = 381;
const ACCENT: u16 = 382;
const OTHER_ACCENT: u16 = 383;
const TITLES: u16 = 384;
const ICON_SIZE: u16 = 390;
const ICON_SORT: u16 = 391;
const ICONS: u16 = 392;
const EXTENSIONS: u16 = 393;
const PLAYING: u16 = 394;
const POINTER_COLOR: u16 = 400;
const OTHER_POINTER_COLOR: u16 = 401;
const WHICH_POINTER: u16 = 402;
const POINTER_FILE: u16 = 403;
const USUAL_POINTER: u16 = 404;
const ALL_USUAL_POINTERS: u16 = 405;

const CUSTOM: &str = "Personalizado";

fn is_open(control: Window) -> bool {
    control.send(cb::IS_OPEN, 0, 0) != 0
}

/// The chosen row, unless the list is open: with the arrows one only moves through it.
fn chosen(control: Window) -> Option<usize> {
    let row = control.send(cb::GET_SELECTED, 0, 0);
    usize::try_from(row).ok().filter(|_| !is_open(control))
}

fn choose(control: Window, row: usize) {
    if !is_open(control) && chosen(control) != Some(row) {
        control.send(cb::SET_SELECTED, row, 0);
    }
}

fn fill_list<'a>(control: Window, rows: impl IntoIterator<Item = &'a str>) {
    for row in rows {
        control.send_text(cb::ADD, row);
    }
}

fn is_checked(control: Window) -> bool {
    control.send(cb::GET_CHECK, 0, 0) != 0
}

fn check(control: Window, is_on: bool) {
    control.send(cb::SET_CHECK, is_on.into(), 0);
}

/// Changes the look because of a button, which has nowhere else to say what went wrong.
fn change(window: Window, how: impl FnOnce(&mut Look)) {
    if let Err(problem) = Look::change(how) {
        window.error(&problem);
    }
}

/// A color of a list, or the last row if it is none of them.
fn row_of(colors: &[(&str, u32)], color: u32) -> usize {
    let known = colors.iter().position(|&(_, one)| one == color);
    known.unwrap_or(colors.len())
}

const COLORS: [(&str, u32); 12] = [
    ("Azul (predeterminado)", crate::look::USUAL_COLOR),
    ("Negro", 0x00_0000),
    ("Gris oscuro", 0x4C_4A48),
    ("Gris", 0x7A_7574),
    ("Azul", 0x00_63B1),
    ("Verde azulado", 0x03_8387),
    ("Verde", 0x10_7C10),
    ("Oliva", 0x52_5E54),
    ("Morado", 0x6B_69D6),
    ("Granate", 0x8E_2A3C),
    ("Marrón", 0x7E_735F),
    ("Naranja", 0xCA_5010),
];

/// How long each picture stays.
const INTERVALS: [(&str, u32); 7] = [
    ("1 minuto", 60),
    ("10 minutos", 600),
    ("30 minutos", 1800),
    ("1 hora", 3600),
    ("6 horas", 6 * 3600),
    ("12 horas", 12 * 3600),
    ("1 día", 24 * 3600),
];

/// What is behind the icons.
pub struct Background {
    kind: Window,
    picture: Window,
    /// The files of its rows.
    pictures: RefCell<Vec<String>>,
    browse: Window,
    fit: Window,
    color: Window,
    folder: Window,
    folder_button: Window,
    interval: Window,
    shuffle: Window,
}

const KINDS: [(&str, Kind); 3] = [
    ("Imagen", Kind::Picture),
    ("Color liso", Kind::Color),
    ("Presentación", Kind::Slides),
];

impl Background {
    pub fn build(builder: &mut Builder) -> Box<dyn Custom> {
        if !system::is_mi_os() {
            let address = "ms-settings:personalization-background";
            return Link::build(builder, "Fondo de Windows", address);
        }
        let kind = builder.choice("Tipo", KIND);
        fill_list(kind, KINDS.iter().map(|kind| kind.0));
        let picture = builder.choice("Imagen", PICTURE);
        let fit = builder.choice("Ajuste", FIT);
        fill_list(fit, FITS.iter().map(|fit| fit.0));
        let color = builder.choice("Color", COLOR);
        fill_list(color, COLORS.iter().map(|color| color.0).chain([CUSTOM]));
        let buttons = [
            ("Buscar una imagen…", BROWSE),
            ("Elegir otro color…", OTHER_COLOR),
        ];
        let browse = builder.buttons(&buttons)[0];
        builder.heading("Presentación");
        let folder = builder.row("Carpeta", "");
        let interval = builder.choice("Cambiar cada", INTERVAL);
        fill_list(interval, INTERVALS.iter().map(|interval| interval.0));
        let shuffle = builder.check("Orden", SHUFFLE);
        shuffle.set_text("Aleatorio");
        let folder_button = builder.button("Elegir la carpeta…", FOLDER);
        let page = Self {
            kind,
            picture,
            pictures: RefCell::default(),
            browse,
            fit,
            color,
            folder,
            folder_button,
            interval,
            shuffle,
        };
        page.refresh();
        Box::new(page)
    }
}

impl Custom for Background {
    fn refresh(&self) {
        let look = Look::read();
        choose(
            self.kind,
            KINDS
                .iter()
                .position(|kind| kind.1 == look.kind)
                .unwrap_or(1),
        );
        // Those of the system, and the one there is if it is another.
        let mut pictures = own_pictures();
        let is_same = |one: &String| one.eq_ignore_ascii_case(&look.picture);
        if !look.picture.is_empty() && !pictures.iter().any(is_same) {
            pictures.push(look.picture.clone());
        }
        if !is_open(self.picture) && *self.pictures.borrow() != pictures {
            self.picture.send(cb::RESET, 0, 0);
            for path in &pictures {
                self.picture.send_text(cb::ADD, &name_of(path));
            }
            *self.pictures.borrow_mut() = pictures;
        }
        let at = self.pictures.borrow().iter().position(is_same);
        choose(self.picture, at.unwrap_or(usize::MAX));
        choose(self.fit, look.fit);
        choose(self.color, row_of(&COLORS, look.color));
        let folder = match look.folder.as_str() {
            "" => "Ninguna",
            folder => folder,
        };
        self.folder.set_text(folder);
        let interval = INTERVALS.iter().position(|one| one.1 == look.seconds);
        choose(self.interval, interval.unwrap_or(usize::MAX));
        check(self.shuffle, look.shuffles);
        let has_pictures = look.kind != Kind::Color;
        self.picture.enable(look.kind == Kind::Picture);
        self.browse.enable(look.kind == Kind::Picture);
        self.fit.enable(has_pictures);
        for control in [self.folder_button, self.interval, self.shuffle] {
            control.enable(look.kind == Kind::Slides);
        }
    }

    fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        const PICTURES: &str = "*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.webp";
        match id {
            KIND | PICTURE | FIT | COLOR | INTERVAL => return cb::has_chosen(notice),
            _ if notice != 0 => return false,
            SHUFFLE => {
                let is_on = is_checked(self.shuffle);
                change(window, |look| look.shuffles = is_on);
            }
            BROWSE => {
                if let Some(path) = choose_file(window, "Imágenes", PICTURES) {
                    change(window, |look| {
                        (look.picture, look.kind) = (path, Kind::Picture);
                    });
                }
            }
            OTHER_COLOR => {
                if let Some(color) = choose_color(window, Look::read().color) {
                    change(window, |look| look.color = color);
                }
            }
            FOLDER => {
                if let Some(folder) = choose_folder(window, "Carpeta de las imágenes") {
                    change(window, |look| {
                        (look.folder, look.kind) = (folder, Kind::Slides);
                    });
                }
            }
            _ => return false,
        }
        self.refresh();
        false
    }

    fn apply(&self) -> Result<(), String> {
        let result = Look::change(|look| {
            let before = look.kind;
            if let Some(&(_, kind)) = chosen(self.kind).and_then(|row| KINDS.get(row)) {
                look.kind = kind;
            }
            let pictures = self.pictures.borrow();
            let picture = chosen(self.picture).and_then(|row| pictures.get(row));
            if let Some(path) = picture.filter(|_| before == Kind::Picture) {
                look.picture = path.clone();
            }
            // Whoever wants a picture and has had none gets the first one.
            if look.kind == Kind::Picture && !std::path::Path::new(&look.picture).is_file() {
                match pictures.first() {
                    Some(first) => look.picture = first.clone(),
                    None => look.kind = before,
                }
            }
            if look.kind == Kind::Slides && look.folder.is_empty() {
                // There, there are some for sure.
                let first = own_pictures().into_iter().next().unwrap_or_default();
                let folder = std::path::Path::new(&first).parent();
                look.folder = folder.map_or(String::new(), |f| f.to_string_lossy().into_owned());
            }
            if let Some(fit) = chosen(self.fit) {
                look.fit = fit;
            }
            if let Some(&(_, color)) = chosen(self.color).and_then(|row| COLORS.get(row)) {
                look.color = color;
            }
            let interval = chosen(self.interval).and_then(|row| INTERVALS.get(row));
            if let Some(&(_, seconds)) = interval {
                look.seconds = seconds;
            }
        });
        self.refresh();
        result
    }
}

/// Those that Windows offers, with the usual one first.
const ACCENTS: [(&str, u32); 16] = [
    ("Azul", USUAL_ACCENT),
    ("Azul marino", 0x00_63B1),
    ("Azul claro", 0x00_99BC),
    ("Turquesa", 0x00_B7C3),
    ("Verde azulado", 0x03_8387),
    ("Verde menta", 0x00_CC6A),
    ("Verde", 0x10_7C10),
    ("Oro", 0xFF_B900),
    ("Naranja", 0xF7_630C),
    ("Rojo", 0xE8_1123),
    ("Rosa", 0xE3_008C),
    ("Orquídea", 0xC2_39B3),
    ("Violeta", 0x88_1798),
    ("Morado", 0x74_4DA9),
    ("Gris azulado", 0x51_5C6B),
    ("Gris", 0x76_7676),
];

const MODES: [&str; 2] = ["Claro", "Oscuro"];

pub struct Colors {
    system: Window,
    programs: Window,
    accent: Window,
    titles: Window,
}

impl Colors {
    pub fn build(builder: &mut Builder) -> Box<dyn Custom> {
        if !system::is_mi_os() {
            return Link::build(builder, "Colores de Windows", "ms-settings:colors");
        }
        let system = builder.choice("Barra e Inicio", SYSTEM_MODE);
        fill_list(system, MODES);
        let programs = builder.choice("Aplicaciones", PROGRAMS_MODE);
        fill_list(programs, MODES);
        let accent = builder.choice("Color de énfasis", ACCENT);
        let names = ACCENTS.iter().map(|accent| accent.0);
        fill_list(
            accent,
            ["Automático (según el fondo)"].into_iter().chain(names),
        );
        accent.send_text(cb::ADD, CUSTOM);
        let titles = builder.check("Mostrar en", TITLES);
        titles.set_text("Barras de título");
        builder.note("Las aplicaciones sin modo oscuro se muestran en claro.");
        builder.button("Elegir otro color…", OTHER_ACCENT);
        let page = Self {
            system,
            programs,
            accent,
            titles,
        };
        page.refresh();
        Box::new(page)
    }
}

impl Custom for Colors {
    fn refresh(&self) {
        let look = Look::read();
        choose(self.system, look.is_system_dark.into());
        choose(self.programs, look.are_programs_dark.into());
        let row = match look.is_auto {
            true => 0,
            false => 1 + row_of(&ACCENTS, look.accent),
        };
        choose(self.accent, row);
        check(self.titles, look.has_colored_titles);
    }

    fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        match id {
            SYSTEM_MODE | PROGRAMS_MODE | ACCENT => return cb::has_chosen(notice),
            TITLES if notice == 0 => {
                let is_on = is_checked(self.titles);
                change(window, |look| look.has_colored_titles = is_on);
            }
            OTHER_ACCENT if notice == 0 => {
                if let Some(accent) = choose_color(window, Look::read().accent) {
                    change(window, |look| {
                        (look.accent, look.is_auto) = (accent, false);
                    });
                    self.refresh();
                }
            }
            _ => {}
        }
        false
    }

    fn apply(&self) -> Result<(), String> {
        let result = Look::change(|look| {
            if let Some(row) = chosen(self.system) {
                look.is_system_dark = row == 1;
            }
            if let Some(row) = chosen(self.programs) {
                look.are_programs_dark = row == 1;
            }
            match chosen(self.accent) {
                Some(0) => look.is_auto = true,
                Some(row) => {
                    look.is_auto = false;
                    if let Some(&(_, accent)) = ACCENTS.get(row - 1) {
                        look.accent = accent;
                    }
                }
                None => {}
            }
        });
        self.refresh();
        result
    }
}

const fn place(path: &'static str, name: &'static str) -> Place {
    Place {
        root: Root::User,
        path,
        name,
    }
}

const SIZE: Place = place(r"Software\RustShell\Desktop", "IconSize");
const SORT: Place = place(r"Software\RustShell\Desktop", "Sort");
const SHOWS_PLAYING: Place = place(r"Software\RustShell\Start", "ShowPlaying");
const ADVANCED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const HIDES_ICONS: Place = place(ADVANCED, "HideIcons");
const HIDES_EXTENSIONS: Place = place(ADVANCED, "HideFileExt");

/// Sets a number and tells the desktop, which is who reads it.
fn set(place: &Place, number: u32) -> Result<(), String> {
    if place.number() == Some(number) {
        return Ok(());
    }
    place
        .set_number(number)
        .map_err(|error| error.to_string())?;
    announce_change();
    Ok(())
}

/// The icons of the desktop. RustShell keeps these values when it starts, so there are always some.
pub struct Desktop {
    size: Window,
    sort: Window,
    icons: Window,
    extensions: Window,
}

impl Desktop {
    pub fn build(builder: &mut Builder) -> Box<dyn Custom> {
        let icons = builder.check("Mostrar", ICONS);
        icons.set_text("Iconos del escritorio");
        let extensions = builder.check("", EXTENSIONS);
        extensions.set_text("Extensiones de nombre de archivo");
        let size = builder.choice("Tamaño", ICON_SIZE);
        fill_list(size, ["Pequeño", "Mediano", "Grande"]);
        let sort = builder.choice("Ordenar por", ICON_SORT);
        fill_list(sort, ["Nombre", "Tamaño", "Fecha de modificación"]);
        builder.note("Al cambiar el orden se restablece la posición de los iconos.");
        let page = Self {
            size,
            sort,
            icons,
            extensions,
        };
        page.refresh();
        Box::new(page)
    }
}

impl Custom for Desktop {
    fn refresh(&self) {
        let row = |place: &Place, usual: u32| place.number().filter(|&n| n < 3).unwrap_or(usual);
        choose(self.size, row(&SIZE, 1) as usize);
        choose(self.sort, row(&SORT, 0) as usize);
        check(self.icons, HIDES_ICONS.number().is_none_or(|n| n == 0));
        check(self.extensions, HIDES_EXTENSIONS.number() == Some(0));
    }

    fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        let (place, control) = match id {
            ICON_SIZE | ICON_SORT => return cb::has_chosen(notice),
            ICONS => (HIDES_ICONS, self.icons),
            EXTENSIONS => (HIDES_EXTENSIONS, self.extensions),
            _ => return false,
        };
        if notice == 0
            && let Err(problem) = set(&place, (!is_checked(control)).into())
        {
            window.error(&problem);
        }
        false
    }

    fn apply(&self) -> Result<(), String> {
        for (place, control) in [(&SIZE, self.size), (&SORT, self.sort)] {
            if let Some(row) = chosen(control) {
                set(place, row as u32)?;
            }
        }
        Ok(())
    }
}

pub struct Start {
    playing: Window,
}

impl Start {
    pub fn build(builder: &mut Builder) -> Box<dyn Custom> {
        if !system::is_mi_os() {
            let address = "ms-settings:personalization-start";
            return Link::build(builder, "Inicio de Windows", address);
        }
        let playing = builder.check("Mostrar", PLAYING);
        playing.set_text("Contenido en reproducción");
        builder.note("Si se oculta, hay más espacio para los programas anclados.");
        let page = Self { playing };
        page.refresh();
        Box::new(page)
    }
}

impl Custom for Start {
    fn refresh(&self) {
        check(self.playing, SHOWS_PLAYING.number() != Some(0));
    }

    fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        if (id, notice) == (PLAYING, 0)
            && let Err(problem) = set(&SHOWS_PLAYING, is_checked(self.playing).into())
        {
            window.error(&problem);
        }
        false
    }
}

const POINTER_COLORS: [(&str, u32); 9] = [
    ("Blanco", 0xFF_FFFF),
    ("Negro", 0x00_0000),
    ("Amarillo", 0xFF_FF00),
    ("Verde", 0x00_FF00),
    ("Turquesa", 0x00_FFFF),
    ("Azul", 0x00_78D7),
    ("Morado", 0xB1_46C2),
    ("Rosa", 0xFF_00AA),
    ("Rojo", 0xFF_0000),
];

pub struct Pointers {
    size: Slider,
    color: Window,
    which: Window,
    file: Window,
    usual: Window,
}

impl Pointers {
    pub fn build(builder: &mut Builder) -> Box<dyn Custom> {
        if !system::is_mi_os() {
            let address = "ms-settings:easeofaccess-mousepointer";
            return Link::build(builder, "Puntero de Windows", address);
        }
        let size = builder.slider("Tamaño", (1, Pointer::LARGEST as i32));
        let color = builder.choice("Color", POINTER_COLOR);
        let names = POINTER_COLORS.iter().map(|color| color.0);
        fill_list(color, names.chain([CUSTOM]));
        builder.button("Elegir otro color…", OTHER_POINTER_COLOR);
        builder.heading("Punteros personalizados");
        let which = builder.choice("Tipo de puntero", WHICH_POINTER);
        fill_list(which, POINTERS.iter().map(|pointer| pointer.1));
        which.send(cb::SET_SELECTED, 0, 0);
        let file = builder.row("Archivo", "");
        let buttons = builder.buttons(&[
            ("Buscar…", POINTER_FILE),
            ("Restablecer", USUAL_POINTER),
            ("Restablecer todos", ALL_USUAL_POINTERS),
        ]);
        let page = Self {
            size,
            color,
            which,
            file,
            usual: buttons[1],
        };
        page.refresh();
        Box::new(page)
    }

    fn which(&self) -> usize {
        let row = self.which.send(cb::GET_SELECTED, 0, 0);
        usize::try_from(row).unwrap_or(0).min(POINTERS.len() - 1)
    }
}

impl Custom for Pointers {
    fn refresh(&self) {
        let look = Look::read();
        let size = look.pointer.size as i32;
        self.size.show(size, &size.to_string());
        choose(self.color, row_of(&POINTER_COLORS, look.pointer.fill));
        let file = &look.cursors[self.which()];
        // Only its name: with the folder it would not fit.
        self.file.set_text(match file.rsplit('\\').next() {
            None | Some("") => "Predeterminado",
            Some(name) => name,
        });
        self.usual.enable(!file.is_empty());
    }

    fn slide(&self) {
        let size = self.size.position();
        // There is no window here to say anything in: the slider goes back.
        _ = Look::change(|look| look.pointer.size = size as u32);
        self.refresh();
    }

    fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        match id {
            POINTER_COLOR | WHICH_POINTER => return cb::has_chosen(notice),
            _ if notice != 0 => return false,
            OTHER_POINTER_COLOR => {
                if let Some(color) = choose_color(window, Look::read().pointer.fill) {
                    change(window, |look| look.pointer = look.pointer.painted(color));
                }
            }
            POINTER_FILE => {
                if let Some(path) = choose_file(window, "Punteros", "*.cur;*.ani") {
                    let which = self.which();
                    change(window, |look| look.cursors[which] = path);
                }
            }
            USUAL_POINTER => {
                let which = self.which();
                change(window, |look| look.cursors[which].clear());
            }
            ALL_USUAL_POINTERS => {
                change(window, |look| {
                    look.cursors.iter_mut().for_each(String::clear);
                });
            }
            _ => return false,
        }
        self.refresh();
        false
    }

    fn apply(&self) -> Result<(), String> {
        let color = chosen(self.color).and_then(|row| POINTER_COLORS.get(row));
        let result = match color {
            Some(&(_, color)) => Look::change(|look| {
                if look.pointer.fill != color {
                    look.pointer = look.pointer.painted(color);
                }
            }),
            None => Ok(()),
        };
        self.refresh();
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_not_repeated() {
        fn check(all: &[(&str, u32)]) {
            for (at, &(name, color)) in all.iter().enumerate() {
                assert_eq!(row_of(all, color), at, "{name}");
                assert!(all[..at].iter().all(|other| other.0 != name), "{name}");
            }
        }
        check(&COLORS);
        check(&ACCENTS);
        check(&POINTER_COLORS);
        assert_eq!(row_of(&COLORS, 0x12_3456), COLORS.len());
    }

    #[test]
    fn what_starts_chosen_is_in_the_lists() {
        let usual = Look::default();
        assert!(row_of(&COLORS, usual.color) < COLORS.len());
        assert_eq!(row_of(&ACCENTS, usual.accent), 0);
        assert_eq!(row_of(&POINTER_COLORS, usual.pointer.fill), 0);
        assert!(INTERVALS.iter().any(|one| one.1 == usual.seconds));
    }
}
