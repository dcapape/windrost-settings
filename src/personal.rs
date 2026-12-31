//! The pages of the background, the colors, the desktop, Start and the pointer. What they choose is in
//! `look.rs`.

use crate::explorer;
use crate::grid::{self, Grid, Size, Tile};
use crate::look::{FITS, Kind, Look, POINTERS, Pointer, USUAL_ACCENT, name_of, own_pictures};
use crate::native::{Window, announce_change, choose_color, choose_file, choose_folder};
use crate::registry::{Place, Root};
use crate::system;
use crate::themes::Link;
use crate::window::{Builder, Custom, Slider, cb};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const KIND: u16 = 370;
const PICTURE: u16 = 371;
const FIT: u16 = 373;
const COLOR: u16 = 374;
const FOLDER: u16 = 376;
const INTERVAL: u16 = 377;
const SHUFFLE: u16 = 378;
const SYSTEM_MODE: u16 = 380;
const PROGRAMS_MODE: u16 = 381;
const ACCENT: u16 = 382;
const AUTO_ACCENT: u16 = 383;
const TITLES: u16 = 384;
const ICON_SIZE: u16 = 390;
const ICON_SORT: u16 = 391;
const ICONS: u16 = 392;
const EXTENSIONS: u16 = 393;
const PLAYING: u16 = 394;
const POINTER_COLOR: u16 = 400;
const WHICH_POINTER: u16 = 402;
const POINTER_FILE: u16 = 403;
const USUAL_POINTER: u16 = 404;
const ALL_USUAL_POINTERS: u16 = 405;

const LINK: u16 = 409;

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

/// In Windows, a button that opens its own page, which has more.
fn more_in_windows(builder: &mut Builder, text: &str) {
    if !system::is_mi_os() {
        builder.heading("Más opciones");
        builder.button(text, LINK);
    }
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

/// The tiles of a list of colors, with the one there is if it is another, and which one it is.
fn swatches(colors: &[(&str, u32)], color: u32) -> (Vec<Tile>, usize) {
    let known = colors.iter();
    let mut tiles: Vec<_> = known
        .map(|&(name, color)| Tile::new(name, grid::Look::Color(color)))
        .collect();
    let at = row_of(colors, color);
    if at == colors.len() {
        tiles.push(Tile::new(CUSTOM, grid::Look::Color(color)));
    }
    tiles.push(Tile::new("Otro color…", grid::Look::Other));
    (tiles, at)
}

/// A grid of colors, with the name of the chosen one above.
pub struct Swatches {
    name: Window,
    grid: Rc<Grid>,
    colors: &'static [(&'static str, u32)],
    shown: Cell<u32>,
}

impl Swatches {
    pub fn build(
        builder: &mut Builder,
        name: &str,
        id: u16,
        colors: &'static [(&'static str, u32)],
    ) -> Self {
        Self {
            name: builder.row(name, ""),
            grid: builder.grid(id, Size::Swatch),
            colors,
            shown: Cell::new(0),
        }
    }

    pub fn show(&self, color: u32) {
        let (tiles, at) = swatches(self.colors, color);
        self.name.set_text(&tiles[at].name);
        self.shown.set(color);
        self.grid.show(tiles, Some(at));
    }

    /// The color that has just been chosen, if it is not the one that was shown.
    pub fn chosen(&self) -> Option<u32> {
        let (_, color) = self.colors.get(self.grid.chosen()?)?;
        Some(*color).filter(|&color| color != self.shown.get())
    }
}

/// What is behind the icons. It only has the controls of the kind there is.
pub struct Background {
    shown: Kind,
    kind: Window,
    picture: Option<Pictures>,
    fit: Option<Window>,
    color: Swatches,
    slides: Option<Slides>,
}

struct Pictures {
    name: Window,
    grid: Rc<Grid>,
    /// The files of its tiles.
    files: RefCell<Vec<String>>,
}

struct Slides {
    folder: Window,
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
        let shown = Look::read().kind;
        let kind = builder.choice("Tipo", KIND);
        fill_list(kind, KINDS.iter().map(|kind| kind.0));
        builder.separate();
        let slides = (shown == Kind::Slides).then(|| {
            let folder = builder.row_with_button("Carpeta", "", "Examinar…", FOLDER);
            let interval = builder.choice("Cambiar cada", INTERVAL);
            fill_list(interval, INTERVALS.iter().map(|interval| interval.0));
            let shuffle = builder.switch("Orden", SHUFFLE, "Aleatorio");
            Slides {
                folder,
                interval,
                shuffle,
            }
        });
        let picture = (shown == Kind::Picture).then(|| Pictures {
            name: builder.row("Imagen elegida", ""),
            grid: builder.grid(PICTURE, Size::Picture),
            files: RefCell::default(),
        });
        let fit = (shown != Kind::Color).then(|| {
            let fit = builder.choice("Ajuste", FIT);
            fill_list(fit, FITS.iter().map(|fit| fit.0));
            builder.separate();
            fit
        });
        let color = Swatches::build(builder, "Color de fondo", COLOR, &COLORS);
        if shown != Kind::Color {
            builder.hint("Visible donde la imagen no cubre la pantalla.");
        }
        more_in_windows(builder, "Fondo de Windows");
        let page = Self {
            shown,
            kind,
            picture,
            fit,
            color,
            slides,
        };
        page.refresh();
        Box::new(page)
    }
}

impl Custom for Background {
    fn refresh(&self) {
        let look = Look::read();
        let kind = KINDS.iter().position(|kind| kind.1 == look.kind);
        choose(self.kind, kind.unwrap_or(1));
        self.color.show(look.color);
        if let Some(fit) = self.fit {
            choose(fit, look.fit);
        }
        if let Some(page) = &self.picture {
            // Those of the system, and the one there is if it is another.
            let mut files = own_pictures();
            let is_same = |one: &String| one.eq_ignore_ascii_case(&look.picture);
            if !look.picture.is_empty() && !files.iter().any(is_same) {
                files.push(look.picture.clone());
            }
            let at = files.iter().position(is_same);
            page.name.set_text(&name_of(&look.picture));
            let tiles = files.iter();
            let mut tiles: Vec<_> = tiles
                .map(|path| Tile::new(name_of(path), grid::Look::Picture(path.clone())))
                .collect();
            tiles.push(Tile::new("Examinar…", grid::Look::Other));
            *page.files.borrow_mut() = files;
            page.grid.show(tiles, at);
        }
        if let Some(page) = &self.slides {
            page.folder.set_text(match look.folder.as_str() {
                "" => "Ninguna",
                folder => folder,
            });
            let interval = INTERVALS.iter().position(|one| one.1 == look.seconds);
            choose(page.interval, interval.unwrap_or(usize::MAX));
            check(page.shuffle, look.shuffles);
        }
    }

    fn is_outdated(&self) -> bool {
        Look::read().kind != self.shown
    }

    fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        const PICTURES: &str = "*.jpg;*.jpeg;*.png;*.bmp;*.gif;*.webp";
        match (id, notice) {
            (PICTURE, grid::OTHER) => {
                if let Some(path) = choose_file(window, "Imágenes", PICTURES) {
                    change(window, |look| {
                        (look.picture, look.kind) = (path, Kind::Picture);
                    });
                }
            }
            (COLOR, grid::OTHER) => {
                if let Some(color) = choose_color(window, Look::read().color) {
                    change(window, |look| look.color = color);
                }
            }
            (KIND | PICTURE | FIT | COLOR | INTERVAL, _) => return cb::has_chosen(notice),
            (SHUFFLE, 0) => {
                let is_on = self.slides.as_ref().is_some_and(|s| is_checked(s.shuffle));
                change(window, |look| look.shuffles = is_on);
            }
            (FOLDER, 0) => {
                if let Some(folder) = choose_folder(window, "Carpeta de las imágenes") {
                    change(window, |look| {
                        (look.folder, look.kind) = (folder, Kind::Slides);
                    });
                }
            }
            (LINK, 0) => window.open("ms-settings:personalization-background"),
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
            if let Some(page) = &self.picture {
                let files = page.files.borrow();
                if let Some(path) = page.grid.chosen().and_then(|at| files.get(at)) {
                    look.picture = path.clone();
                }
            }
            // Whoever wants a picture and has had none gets the first one.
            if look.kind == Kind::Picture && !std::path::Path::new(&look.picture).is_file() {
                match own_pictures().into_iter().next() {
                    Some(first) => look.picture = first,
                    None => look.kind = before,
                }
            }
            if look.kind == Kind::Slides && look.folder.is_empty() {
                // There, there are some for sure.
                let first = own_pictures().into_iter().next().unwrap_or_default();
                let folder = std::path::Path::new(&first).parent();
                look.folder = folder.map_or(String::new(), |f| f.to_string_lossy().into_owned());
            }
            if let Some(fit) = self.fit.and_then(chosen) {
                look.fit = fit;
            }
            if let Some(color) = self.color.chosen() {
                look.color = color;
            }
            let interval = self.slides.as_ref().and_then(|page| chosen(page.interval));
            if let Some(&(_, seconds)) = interval.and_then(|row| INTERVALS.get(row)) {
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
    automatic: Window,
    accent: Swatches,
    titles: Window,
}

impl Colors {
    pub fn build(builder: &mut Builder) -> Box<dyn Custom> {
        let system = builder.choice("Barra e Inicio", SYSTEM_MODE);
        fill_list(system, MODES);
        let programs = builder.choice("Aplicaciones", PROGRAMS_MODE);
        fill_list(programs, MODES);
        builder.hint("Las que no tienen modo oscuro se muestran en claro.");
        builder.separate();
        let accent = Swatches::build(builder, "Color de énfasis", ACCENT, &ACCENTS);
        let automatic = builder.switch("Automático", AUTO_ACCENT, "Según la imagen de fondo");
        let titles = builder.switch("Mostrar en", TITLES, "Barras de título");
        more_in_windows(builder, "Colores de Windows");
        let page = Self {
            system,
            programs,
            automatic,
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
        self.accent.show(look.accent);
        check(self.automatic, look.is_auto);
        check(self.titles, look.has_colored_titles);
    }

    fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        match (id, notice) {
            (ACCENT, grid::OTHER) => {
                if let Some(accent) = choose_color(window, Look::read().accent) {
                    change(window, |look| {
                        (look.accent, look.is_auto) = (accent, false);
                    });
                }
            }
            (SYSTEM_MODE | PROGRAMS_MODE | ACCENT, _) => return cb::has_chosen(notice),
            (AUTO_ACCENT, 0) => {
                let is_on = is_checked(self.automatic);
                change(window, |look| look.is_auto = is_on);
            }
            (TITLES, 0) => {
                let is_on = is_checked(self.titles);
                change(window, |look| look.has_colored_titles = is_on);
            }
            (LINK, 0) => window.open("ms-settings:colors"),
            _ => return false,
        }
        self.refresh();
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
            if let Some(accent) = self.accent.chosen() {
                (look.accent, look.is_auto) = (accent, false);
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

/// In pixels.
const SIZE: Place = place(
    r"Software\Microsoft\Windows\Shell\Bags\1\Desktop",
    "IconSize",
);
const SIZES: [u32; 3] = [32, 48, 96];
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

/// The size of the list that is most like that one: in Windows there are more.
fn size_row(pixels: u32) -> usize {
    match pixels {
        ..40 => 0,
        40..72 => 1,
        _ => 2,
    }
}

/// The desktop of Windows, which is asked and told directly. That of RustShell reads the registry.
fn windows_desktop() -> Option<explorer::Desktop> {
    match system::has_rust_shell() {
        true => None,
        false => explorer::Desktop::open(),
    }
}

fn show_icons(are_shown: bool) -> Result<(), String> {
    if let Some(desktop) = windows_desktop() {
        desktop.show_icons(are_shown)?;
    }
    set(&HIDES_ICONS, (!are_shown).into())
}

fn show_extensions(are_shown: bool) -> Result<(), String> {
    if !system::is_mi_os() {
        explorer::show_extensions(are_shown)?;
    }
    set(&HIDES_EXTENSIONS, (!are_shown).into())
}

/// The icons of the desktop.
pub struct Desktop {
    size: Window,
    sort: Window,
    icons: Window,
    extensions: Window,
}

impl Desktop {
    pub fn build(builder: &mut Builder) -> Box<dyn Custom> {
        let icons = builder.switch("Mostrar", ICONS, "Iconos del escritorio");
        let extensions = builder.switch("", EXTENSIONS, "Extensiones de nombre de archivo");
        builder.separate();
        let size = builder.choice("Tamaño", ICON_SIZE);
        fill_list(size, ["Pequeño", "Mediano", "Grande"]);
        let sort = builder.choice("Ordenar por", ICON_SORT);
        fill_list(sort, ["Nombre", "Tamaño", "Fecha de modificación"]);
        builder.hint("Al cambiarlo se restablece la posición de los iconos.");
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
        let desktop = windows_desktop();
        let size = desktop.as_ref().and_then(explorer::Desktop::icon_size);
        choose(
            self.size,
            size.or_else(|| SIZE.number()).map_or(1, size_row),
        );
        let sort = match &desktop {
            // It can be another one, which is not in the list.
            Some(desktop) => desktop.sort().unwrap_or(usize::MAX),
            None => SORT.number().filter(|&n| n < 3).unwrap_or(0) as usize,
        };
        choose(self.sort, sort);
        check(self.icons, HIDES_ICONS.number().is_none_or(|n| n == 0));
        check(self.extensions, HIDES_EXTENSIONS.number() == Some(0));
    }

    fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        let result = match (id, notice) {
            (ICON_SIZE | ICON_SORT, _) => return cb::has_chosen(notice),
            (ICONS, 0) => show_icons(is_checked(self.icons)),
            (EXTENSIONS, 0) => show_extensions(is_checked(self.extensions)),
            _ => return false,
        };
        if let Err(problem) = result {
            window.error(&problem);
        }
        false
    }

    fn apply(&self) -> Result<(), String> {
        let desktop = windows_desktop();
        if let Some(row) = chosen(self.size).filter(|&row| row < SIZES.len()) {
            match &desktop {
                Some(desktop) if desktop.icon_size().map(size_row) == Some(row) => {}
                Some(desktop) => desktop.set_icon_size(SIZES[row])?,
                None if SIZE.number().map(size_row) == Some(row) => {}
                None => set(&SIZE, SIZES[row])?,
            }
        }
        if let Some(row) = chosen(self.sort) {
            match &desktop {
                Some(desktop) if desktop.sort() == Some(row) => {}
                Some(desktop) => desktop.set_sort(row)?,
                None => set(&SORT, row as u32)?,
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
        if !system::has_rust_shell() {
            let address = "ms-settings:personalization-start";
            return Link::build(builder, "Inicio de Windows", address);
        }
        let playing = builder.switch("Mostrar", PLAYING, "Contenido en reproducción");
        builder.hint("Si se oculta, hay más espacio para los programas anclados.");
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
    /// Its size and its color, which Windows gives no way to change.
    look: Option<(Slider, Swatches)>,
    /// The name of the chosen one.
    name: Window,
    shapes: Rc<Grid>,
    which: Cell<usize>,
    file: Window,
    usual: Window,
}

impl Pointers {
    pub fn build(builder: &mut Builder) -> Box<dyn Custom> {
        let look = system::is_mi_os().then(|| {
            let size = builder.slider("Tamaño", (1, Pointer::LARGEST as i32));
            let color = Swatches::build(builder, "Color", POINTER_COLOR, &POINTER_COLORS);
            builder.heading("Punteros personalizados");
            (size, color)
        });
        let name = builder.row("Tipo de puntero", "");
        let shapes = builder.grid(WHICH_POINTER, Size::Pointer);
        let buttons = [("Examinar…", POINTER_FILE), ("Restablecer", USUAL_POINTER)];
        let (file, buttons) = builder.row_with_buttons("Archivo", "", &buttons);
        builder.button("Restablecer todos", ALL_USUAL_POINTERS);
        more_in_windows(builder, "Tamaño y color del puntero");
        let page = Self {
            look,
            name,
            shapes,
            which: Cell::new(0),
            file,
            usual: buttons[1],
        };
        page.refresh();
        Box::new(page)
    }
}

impl Custom for Pointers {
    fn refresh(&self) {
        let look = Look::read();
        if let Some((size, color)) = &self.look {
            let now = look.pointer.size as i32;
            size.show(now, &now.to_string());
            color.show(look.pointer.fill);
        }
        let which = self.which.get();
        let tiles = (0..).zip(POINTERS.iter().zip(&look.cursors));
        let tiles = tiles
            .map(|(at, ((_, name), file))| Tile::new(*name, grid::Look::Pointer(file.clone(), at)));
        self.shapes.show(tiles.collect(), Some(which));
        // Those of the system have the size and the color of now.
        self.shapes.window.repaint();
        self.name.set_text(POINTERS[which].1);
        let file = &look.cursors[which];
        // Only its name: with the folder it would not fit.
        self.file.set_text(match file.rsplit('\\').next() {
            None | Some("") => "Predeterminado",
            Some(name) => name,
        });
        self.usual.enable(!file.is_empty());
    }

    fn slide(&self) {
        let Some((size, _)) = &self.look else {
            return;
        };
        let size = size.position();
        // There is no window here to say anything in: the slider goes back.
        _ = Look::change(|look| look.pointer.size = size as u32);
        self.refresh();
    }

    fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        let which = self.which.get();
        match (id, notice) {
            (POINTER_COLOR, grid::OTHER) => {
                if let Some(color) = choose_color(window, Look::read().pointer.fill) {
                    change(window, |look| look.pointer = look.pointer.painted(color));
                }
            }
            (POINTER_COLOR, _) => return cb::has_chosen(notice),
            (WHICH_POINTER, _) => {
                if let Some(at) = self.shapes.chosen() {
                    self.which.set(at);
                }
            }
            (POINTER_FILE, 0) => {
                if let Some(path) = choose_file(window, "Punteros", "*.cur;*.ani") {
                    change(window, |look| look.cursors[which] = path);
                }
            }
            (USUAL_POINTER, 0) => change(window, |look| look.cursors[which].clear()),
            (ALL_USUAL_POINTERS, 0) => {
                change(window, |look| {
                    look.cursors.iter_mut().for_each(String::clear);
                });
            }
            (LINK, 0) => window.open("ms-settings:easeofaccess-mousepointer"),
            _ => return false,
        }
        self.refresh();
        false
    }

    fn apply(&self) -> Result<(), String> {
        let result = match self.look.as_ref().and_then(|look| look.1.chosen()) {
            Some(color) => Look::change(|look| look.pointer = look.pointer.painted(color)),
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
    fn the_sizes_of_the_icons_are_those_of_windows() {
        assert_eq!(SIZES.map(size_row), [0, 1, 2]);
        assert_eq!([16, 64, 256].map(size_row), [0, 1, 2]);
    }

    #[test]
    fn what_starts_chosen_is_in_the_lists() {
        let usual = Look::default();
        assert!(row_of(&COLORS, usual.color) < COLORS.len());
        assert_eq!(row_of(&ACCENTS, usual.accent), 0);
        assert_eq!(row_of(&POINTER_COLORS, usual.pointer.fill), 0);
        // The one that is not in the list has its own tile, before the one to choose another.
        let (tiles, at) = swatches(&COLORS, 0x12_3456);
        assert_eq!((tiles.len(), at), (COLORS.len() + 2, COLORS.len()));
        assert_eq!(tiles[at].look, grid::Look::Color(0x12_3456));
        assert!(INTERVALS.iter().any(|one| one.1 == usual.seconds));
    }
}
