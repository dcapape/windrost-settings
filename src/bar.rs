//! The page of the taskbar. Windows and RustShell, which is that of windrost, read the same values when
//! they are told that a setting has changed. The ones that only RustShell has are under its own name.

use crate::drawing::{Canvas, Draw};
use crate::explorer;
use crate::look::{Kind, Look, swapped};
use crate::native::{
    Rect, Window, announce, announce_change, color, draw_pixels, fill, system_color,
};
use crate::registry::{Place, Root};
use crate::system;
use crate::thumbs;
use crate::window::{Builder, cb};
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

/// The first of the lists, and of the boxes.
const LISTS: u16 = 340;
const BOXES: u16 = 350;
const LINK: u16 = 359;

const fn windows(name: &'static str) -> Place {
    Place {
        root: Root::User,
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        name,
    }
}

const fn own(name: &'static str) -> Place {
    Place {
        root: Root::User,
        path: r"Software\RustShell\Taskbar",
        name,
    }
}

const SEARCH_MODE: Place = Place {
    root: Root::User,
    path: r"Software\Microsoft\Windows\CurrentVersion\Search",
    name: "SearchboxTaskbarMode",
};

/// Where Windows keeps the place of the taskbar and whether it hides.
const WINDOWS_PLACE: Place = Place {
    root: Root::User,
    path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3",
    name: "Settings",
};
const AUTO_HIDE: Place = own("AutoHide");

/// A list: its name, where it is kept, the row it starts with, its rows and the number that Windows
/// gives to each one.
struct List {
    name: &'static str,
    place: Place,
    usual: usize,
    rows: &'static [&'static str],
    numbers: &'static [u32],
}

const SIDE: usize = 0;
const PLACE: usize = 1;
const SIZE: usize = 2;
const SEARCH: usize = 3;
/// The lists before this one say how the taskbar looks, and the others what it does.
const GROUP: usize = 4;
/// The boxes from this one on are the icons.
const FIRST_ICON: usize = 1;

const ALL_LISTS: [List; 6] = [
    List {
        name: "Posición",
        place: windows("TaskbarLocation"),
        usual: 0,
        rows: &["Abajo", "Arriba", "Izquierda", "Derecha"],
        numbers: &[3, 1, 0, 2],
    },
    List {
        name: "Alineación",
        place: windows("TaskbarAl"),
        usual: 1,
        rows: &["A la izquierda", "En el centro"],
        numbers: &[0, 1],
    },
    List {
        name: "Tamaño",
        place: windows("TaskbarSize"),
        usual: 0,
        rows: &["Normal", "Pequeño"],
        numbers: &[0, 1],
    },
    List {
        name: "Búsqueda",
        place: SEARCH_MODE,
        usual: 3,
        rows: &[
            "Oculta",
            "Solo el icono",
            "Icono y etiqueta",
            "Cuadro de búsqueda",
        ],
        numbers: &[0, 1, 3, 2],
    },
    List {
        name: "Agrupar ventanas",
        place: windows("TaskbarGlomLevel"),
        usual: 0,
        rows: &[
            "Siempre, sin etiquetas",
            "Cuando se llene la barra",
            "Nunca",
        ],
        numbers: &[0, 1, 2],
    },
    List {
        name: "Iconos pequeños",
        place: windows("IconSizePreference"),
        usual: 1,
        rows: &["Siempre", "Cuando se llene la barra", "Nunca"],
        numbers: &[0, 2, 1],
    },
];

/// With the taskbar at a side, the start is above.
const PLACES_AT_A_SIDE: [&str; 2] = ["Arriba", "En el centro"];

/// The boxes: their name, their text, where they are kept and whether they start checked.
const ALL_BOXES: [(&str, &str, Place, bool); 5] = [
    ("Ocultar", "Automáticamente", AUTO_HIDE, false),
    ("Mostrar", "Red", own("ShowNetwork"), true),
    ("", "Volumen", own("ShowVolume"), true),
    (
        "",
        "Bluetooth (si está disponible)",
        own("ShowBluetooth"),
        true,
    ),
    (
        "",
        "Flecha de los iconos ocultos",
        own("ShowHiddenIcons"),
        true,
    ),
];

impl List {
    /// The chosen row. A number that is none of them is as if there were none.
    fn row(&self) -> usize {
        let kept = self.place.number();
        let known = kept.and_then(|kept| self.numbers.iter().position(|&one| one == kept));
        known.unwrap_or(self.usual)
    }
}

/// The builds of Windows from which each thing can be chosen.
const WINDOWS_11: (u32, u32) = (22000, 0);
const GROUPS: (u32, u32) = (22631, 0);
const SMALL_ICONS: (u32, u32) = (26100, 4652);
/// With the update that lets the taskbar be moved, which is the same number for 26200.
const MOVES: (u32, u32) = (26100, 9278);
/// Windows Server 2025 is also 26100, with its own updates from this one on, and it cannot be moved.
const SERVER_UPDATES: u32 = 30000;

/// Whether the taskbar of that Windows has what is in that list.
fn is_offered(list: usize, (build, update): (u32, u32)) -> bool {
    let has = |(first, first_update): (u32, u32)| match build {
        // These two have the same updates.
        26100 | 26200 if first == 26100 => update >= first_update,
        _ => build >= first,
    };
    match list {
        SIDE | SIZE => has(MOVES) && !(build == MOVES.0 && update >= SERVER_UPDATES),
        PLACE => has(WINDOWS_11),
        SEARCH => true,
        // Windows 10 has it, and the first ones of 11 do not.
        GROUP => build < WINDOWS_11.0 || has(GROUPS),
        _ => has(SMALL_ICONS),
    }
}

/// The rows of that list that are offered. The search of Windows 10 has no label.
fn rows_of(list: usize, is_windows_10: bool) -> Vec<usize> {
    const LABEL: usize = 2;
    let all = 0..ALL_LISTS[list].rows.len();
    all.filter(|&row| !(is_windows_10 && list == SEARCH && row == LABEL))
        .collect()
}

fn is_at_a_side() -> bool {
    ALL_LISTS[SIDE].row() >= 2
}

fn is_checked(place: &Place, usual: bool) -> bool {
    if place.name == AUTO_HIDE.name && !system::is_mi_os() {
        return match WINDOWS_PLACE.bytes() {
            Some(data) if system::has_rust_shell() => data.get(8).is_some_and(|&n| n & 1 != 0),
            _ => explorer::taskbar_hides(),
        };
    }
    place.number().map_or(usual, |number| number != 0)
}

/// Windows keeps it with a function, and RustShell looks for it where Windows leaves it.
fn hide(hides: bool) -> std::io::Result<()> {
    if !system::is_mi_os() {
        explorer::hide_taskbar(hides);
        // Without Explorer, nobody else would write it.
        if system::has_rust_shell()
            && let Some(mut data) = WINDOWS_PLACE.bytes()
            && let Some(state) = data.get_mut(8)
        {
            *state = *state & !1 | u8::from(hides);
            return WINDOWS_PLACE.set_bytes(&data);
        }
    }
    AUTO_HIDE.set_number(hides.into())
}

/// What is seen of the taskbar in its drawing.
#[derive(Clone, PartialEq, Default)]
struct Preview {
    side: usize,
    is_centered: bool,
    is_small: bool,
    search: usize,
    /// How many icons there are at its end.
    icons: i32,
    look: Look,
}

/// The parts of the taskbar, from its start to its end.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Part {
    Start,
    Search,
    Program,
    Icon,
    Clock,
}

impl Preview {
    fn read() -> Self {
        let icons = ALL_BOXES[FIRST_ICON..].iter();
        let icons = icons.filter(|(_, _, place, usual)| is_checked(place, *usual));
        let has_place = system::has_rust_shell() || is_offered(PLACE, system::build());
        Self {
            side: ALL_LISTS[SIDE].row(),
            is_centered: has_place && ALL_LISTS[PLACE].row() == 1,
            is_small: ALL_LISTS[SIZE].row() == 1,
            search: ALL_LISTS[SEARCH].row(),
            icons: icons.count() as i32,
            look: Look::read(),
        }
    }

    fn is_at_a_side(&self) -> bool {
        self.side >= 2
    }

    /// Where each part starts and how long it is, in a taskbar of that length.
    fn parts(&self, length: i32) -> Vec<(Part, i32, i32)> {
        const GAP: i32 = 4;
        const ICON: i32 = 3;
        const PROGRAMS: usize = 3;
        let item = self.item();
        // At a side there is only room for the icon.
        let search = match self.search {
            0 => 0,
            1 => item,
            _ if self.is_at_a_side() => item,
            2 => 3 * item,
            _ => 7 * item,
        };
        let mut first = vec![(Part::Start, item)];
        if search > 0 {
            first.push((Part::Search, search));
        }
        first.extend([(Part::Program, item); PROGRAMS]);
        let total = first.iter().map(|(_, size)| size + GAP).sum::<i32>() - GAP;
        let clock = if self.is_at_a_side() { item } else { 2 * item };
        // Where the end of the taskbar starts: what is in the middle stays before it.
        let end = length - GAP - clock - self.icons * (ICON + 3);
        let mut at = match self.is_centered {
            true => ((length - total) / 2).min(end - GAP - total),
            false => GAP,
        };
        let mut all = Vec::new();
        for (part, size) in first {
            all.push((part, at, size));
            at += size + GAP;
        }
        let mut at = length - GAP - clock;
        all.push((Part::Clock, at, clock));
        for _ in 0..self.icons {
            at -= ICON + 3;
            all.push((Part::Icon, at, ICON));
        }
        all
    }

    /// How big the parts are, and the taskbar with what is left around them.
    fn item(&self) -> i32 {
        if self.is_small { 5 } else { 8 }
    }

    fn thickness(&self) -> i32 {
        self.item() + 6
    }

    fn draw(&self, canvas: &Canvas) {
        const SCREEN: (i32, i32) = (224, 126);
        const EDGE: i32 = 3;
        const LIGHT: u32 = 0xF3_F3F3;
        const DARK: u32 = 0x20_2020;
        const GRAY: u32 = 0x80_8080;
        let context = canvas.context;
        let (width, height) = (canvas.scaled(SCREEN.0), canvas.scaled(SCREEN.1));
        let left = (canvas.area.right - width) / 2;
        let top = (canvas.area.bottom - height) / 2;
        let screen = Rect {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        let edge = canvas.scaled(EDGE);
        let around = Rect {
            left: left - edge,
            top: top - edge,
            right: screen.right + edge,
            bottom: screen.bottom + edge,
        };
        fill(context, around, system_color(color::LINE));
        let look = &self.look;
        let has_picture = look.kind != Kind::Color && Path::new(&look.picture).is_file();
        let picture = has_picture
            .then(|| thumbs::get(canvas.window, &look.picture, (width, height)))
            .flatten();
        match picture {
            Some(pixels) => draw_pixels(context, (left, top), (width, height), &pixels),
            None => fill(context, screen, swapped(look.color)),
        }
        let thickness = canvas.scaled(self.thickness());
        let bar = match self.side {
            1 => Rect {
                bottom: top + thickness,
                ..screen
            },
            2 => Rect {
                right: left + thickness,
                ..screen
            },
            3 => Rect {
                left: screen.right - thickness,
                ..screen
            },
            _ => Rect {
                top: screen.bottom - thickness,
                ..screen
            },
        };
        let back = if look.is_system_dark { DARK } else { LIGHT };
        fill(context, bar, back);
        let length = match self.is_at_a_side() {
            true => SCREEN.1,
            false => SCREEN.0,
        };
        for (part, at, size) in self.parts(length) {
            // The icons are as thin as they are short.
            let across = match part {
                Part::Icon => size,
                Part::Clock | Part::Search if !self.is_at_a_side() => self.item() - 2,
                _ => self.item(),
            };
            let before = (self.thickness() - across) / 2;
            let [at, size, across, before] = [at, size, across, before].map(|n| canvas.scaled(n));
            let (x, y, width, height) = match self.is_at_a_side() {
                true => (bar.left + before, bar.top + at, across, size),
                false => (bar.left + at, bar.top + before, size, across),
            };
            let area = Rect {
                left: x,
                top: y,
                right: x + width,
                bottom: y + height,
            };
            let color = match part {
                Part::Start => swapped(look.accent),
                _ => GRAY,
            };
            fill(context, area, color);
        }
    }
}

pub struct Page {
    /// What is drawn, and where.
    drawing: Window,
    shown: Rc<RefCell<Preview>>,
    lists: Vec<Shown>,
    /// The first ones of `ALL_BOXES`: Windows does not have the icons.
    boxes: Vec<Window>,
}

/// A list that is offered: which one, its control and its rows.
struct Shown {
    at: usize,
    control: Window,
    rows: Vec<usize>,
}

impl Page {
    pub fn build(builder: &mut Builder) -> Self {
        let has_all = system::has_rust_shell();
        let windows = system::build();
        let is_windows_10 = !has_all && windows.0 < WINDOWS_11.0;
        const HEIGHT: i32 = 148;
        let preview = Rc::new(RefCell::new(Preview::read()));
        let shown = preview.clone();
        let draw: Draw = Rc::new(move |canvas| shown.borrow().draw(canvas));
        let drawing = builder.drawing(0, None, HEIGHT, draw);
        let mut lists = Vec::new();
        let mut boxes = Vec::new();
        let mut add_list = |builder: &mut Builder, at: usize| {
            if !has_all && !is_offered(at, windows) {
                return;
            }
            let list = &ALL_LISTS[at];
            let control = builder.choice(list.name, LISTS + at as u16);
            let rows = rows_of(at, is_windows_10);
            for &row in &rows {
                control.send_text(cb::ADD, list.rows[row]);
            }
            lists.push(Shown { at, control, rows });
        };
        let add_box = |builder: &mut Builder, at: usize| {
            let (name, text, _, _) = &ALL_BOXES[at];
            builder.switch(name, BOXES + at as u16, text)
        };
        (0..GROUP).for_each(|at| add_list(builder, at));
        builder.heading("Comportamiento");
        (GROUP..ALL_LISTS.len()).for_each(|at| add_list(builder, at));
        boxes.extend((0..FIRST_ICON).map(|at| add_box(builder, at)));
        if has_all {
            builder.heading("Área de notificación");
            boxes.extend((FIRST_ICON..ALL_BOXES.len()).map(|at| add_box(builder, at)));
        }
        if !system::is_mi_os() {
            builder.heading("Más opciones");
            builder.button("Barra de tareas de Windows", LINK);
        }
        let page = Self {
            drawing,
            shown: preview,
            lists,
            boxes,
        };
        page.refresh();
        page
    }

    pub fn refresh(&self) {
        let now = Preview::read();
        if *self.shown.borrow() != now {
            self.shown.replace(now);
            self.drawing.repaint();
        }
        let is_open = |list: &Shown| list.control.send(cb::IS_OPEN, 0, 0) != 0;
        if self.lists.iter().any(is_open) {
            return;
        }
        if let Some(Shown { control, .. }) = self.lists.iter().find(|list| list.at == PLACE) {
            let rows = match is_at_a_side() {
                true => &PLACES_AT_A_SIDE,
                false => ALL_LISTS[PLACE].rows,
            };
            control.send(cb::RESET, 0, 0);
            for row in rows {
                control.send_text(cb::ADD, row);
            }
        }
        for Shown { at, control, rows } in &self.lists {
            let row = ALL_LISTS[*at].row();
            let shown = rows.iter().position(|&one| one == row);
            control.send(cb::SET_SELECTED, shown.unwrap_or(usize::MAX), 0);
        }
        for (control, (_, _, place, usual)) in self.boxes.iter().zip(&ALL_BOXES) {
            control.send(cb::SET_CHECK, is_checked(place, *usual).into(), 0);
        }
    }

    /// Says whether something has been chosen.
    pub fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        match id {
            LINK if notice == 0 => {
                window.open("ms-settings:taskbar");
                false
            }
            BOXES.. => notice == 0,
            _ => id >= LISTS && cb::has_chosen(notice),
        }
    }

    /// Sets what has been changed, and tells the taskbar.
    pub fn apply(&self) -> Result<(), String> {
        let mut has_changed = false;
        let mut set = |place: &Place, number: u32| {
            has_changed = true;
            let result = match place.name == AUTO_HIDE.name {
                true => hide(number != 0),
                false => place.set_number(number),
            };
            result.map_err(|error| error.to_string())
        };
        for Shown { at, control, rows } in &self.lists {
            let list = &ALL_LISTS[*at];
            let row = control.send(cb::GET_SELECTED, 0, 0);
            let is_open = control.send(cb::IS_OPEN, 0, 0) != 0;
            if let Some(&row) = usize::try_from(row).ok().and_then(|row| rows.get(row))
                && !is_open
                && row != list.row()
            {
                set(&list.place, list.numbers[row])?;
            }
        }
        for (control, (_, _, place, usual)) in self.boxes.iter().zip(&ALL_BOXES) {
            let is_on = control.send(cb::GET_CHECK, 0, 0) != 0;
            if is_on != is_checked(place, *usual) {
                set(place, is_on.into())?;
            }
        }
        if has_changed {
            match system::is_mi_os() {
                true => announce_change(),
                // The name that the taskbar of Windows looks at.
                false => announce("TraySettings"),
            }
            self.refresh();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_start_in_one_of_their_rows() {
        for list in &ALL_LISTS {
            assert!(list.usual < list.rows.len(), "{}", list.name);
            assert_eq!(list.rows.len(), list.numbers.len(), "{}", list.name);
            // Each number belongs to one row.
            let is_used_once = |one| list.numbers.iter().filter(|&n| n == one).count() == 1;
            assert!(list.numbers.iter().all(is_used_once), "{}", list.name);
        }
        assert_eq!(ALL_LISTS[PLACE].rows.len(), PLACES_AT_A_SIDE.len());
        assert!(LISTS + ALL_LISTS.len() as u16 <= BOXES);
        assert!(BOXES + ALL_BOXES.len() as u16 <= LINK);
    }

    #[test]
    fn each_windows_offers_what_it_has() {
        let offered = |windows| -> Vec<usize> {
            let all = 0..ALL_LISTS.len();
            all.filter(|&list| is_offered(list, windows)).collect()
        };
        assert_eq!(offered((19045, 6000)), [SEARCH, GROUP]);
        assert_eq!(offered((22000, 9999)), [PLACE, SEARCH]);
        assert_eq!(offered((22631, 1)), [PLACE, SEARCH, GROUP]);
        assert_eq!(offered((26100, 1)), [PLACE, SEARCH, GROUP]);
        assert_eq!(offered((26200, 9277)), [PLACE, SEARCH, GROUP, 5]);
        for windows in [(26100, 9278), (26200, 9300), (26300, 1)] {
            assert_eq!(offered(windows).len(), ALL_LISTS.len(), "{windows:?}");
        }
        assert_eq!(offered((26100, 34034)), [PLACE, SEARCH, GROUP, 5]);
        assert_eq!(rows_of(SEARCH, true), [0, 1, 3]);
        assert_eq!(rows_of(SEARCH, false), [0, 1, 2, 3]);
    }

    #[test]
    fn the_parts_of_the_drawing_fit() {
        for number in 0..64 {
            let preview = Preview {
                side: number % 4,
                is_centered: number / 4 % 2 == 1,
                is_small: number / 8 % 2 == 1,
                search: number / 16,
                icons: 4,
                look: Look::default(),
            };
            let length = if preview.is_at_a_side() { 126 } else { 224 };
            let mut parts = preview.parts(length);
            parts.sort_by_key(|part| part.1);
            assert!(parts[0].1 >= 0);
            for pair in parts.windows(2) {
                assert!(pair[0].1 + pair[0].2 <= pair[1].1, "{number}: {pair:?}");
            }
            let last = parts.last().unwrap();
            assert!(last.1 + last.2 <= length);
        }
    }
}
