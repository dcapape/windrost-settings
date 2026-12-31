//! The page of the taskbar. That of windrost is RustShell, which reads these values when it is told that
//! a setting has changed. Windows does not document its own: there, a button opens its page.

use crate::drawing::{Canvas, Draw};
use crate::look::{Kind, Look, swapped};
use crate::native::{Rect, Window, announce_change, color, draw_pixels, fill, system_color};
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

/// A list: its name, where it is kept, the number it starts with and its rows, by their number.
struct List {
    name: &'static str,
    place: Place,
    usual: u32,
    rows: &'static [&'static str],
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
        place: own("Side"),
        usual: 0,
        rows: &["Abajo", "Arriba", "Izquierda", "Derecha"],
    },
    List {
        name: "Alineación",
        place: windows("TaskbarAl"),
        usual: 1,
        rows: &["A la izquierda", "En el centro"],
    },
    List {
        name: "Tamaño",
        place: own("Small"),
        usual: 0,
        rows: &["Normal", "Pequeño"],
    },
    List {
        name: "Búsqueda",
        place: own("Search"),
        usual: 3,
        rows: &[
            "Oculta",
            "Solo el icono",
            "Icono y etiqueta",
            "Cuadro de búsqueda",
        ],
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
    },
    List {
        name: "Iconos pequeños",
        place: own("SmallIcons"),
        usual: 1,
        rows: &["Siempre", "Cuando se llene la barra", "Nunca"],
    },
];

/// With the taskbar at a side, the start is above.
const PLACES_AT_A_SIDE: [&str; 2] = ["Arriba", "En el centro"];

/// The boxes: their name, their text, where they are kept and whether they start checked.
const ALL_BOXES: [(&str, &str, Place, bool); 5] = [
    ("Ocultar", "Automáticamente", own("AutoHide"), false),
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
    fn row(&self) -> u32 {
        let kept = self.place.number();
        let known = kept.filter(|&row| (row as usize) < self.rows.len());
        known.unwrap_or(self.usual)
    }
}

fn is_at_a_side() -> bool {
    ALL_LISTS[SIDE].row() >= 2
}

fn is_checked(place: &Place, usual: bool) -> bool {
    place.number().map_or(usual, |number| number != 0)
}

/// What is seen of the taskbar in its drawing.
#[derive(Clone, PartialEq, Default)]
struct Preview {
    side: u32,
    is_centered: bool,
    is_small: bool,
    search: u32,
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
        Self {
            side: ALL_LISTS[SIDE].row(),
            is_centered: ALL_LISTS[PLACE].row() == 1,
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
    /// What is drawn, and where. Nothing outside windrost.
    preview: Option<(Window, Rc<RefCell<Preview>>)>,
    /// None outside windrost.
    lists: Vec<Window>,
    boxes: Vec<Window>,
}

impl Page {
    pub fn build(builder: &mut Builder) -> Self {
        if !system::is_mi_os() {
            builder.note("Disponible en la Configuración de Windows.");
            builder.button("Barra de tareas de Windows", LINK);
            return Self {
                preview: None,
                lists: Vec::new(),
                boxes: Vec::new(),
            };
        }
        const HEIGHT: i32 = 148;
        let preview = Rc::new(RefCell::new(Preview::read()));
        let shown = preview.clone();
        let draw: Draw = Rc::new(move |canvas| shown.borrow().draw(canvas));
        let drawing = builder.drawing(0, None, HEIGHT, draw);
        let mut lists = Vec::new();
        let mut boxes = Vec::new();
        let add_list = |builder: &mut Builder, at: usize| {
            let list = &ALL_LISTS[at];
            let control = builder.choice(list.name, LISTS + at as u16);
            for row in list.rows {
                control.send_text(cb::ADD, row);
            }
            control
        };
        let add_box = |builder: &mut Builder, at: usize| {
            let (name, text, _, _) = &ALL_BOXES[at];
            builder.switch(name, BOXES + at as u16, text)
        };
        lists.extend((0..GROUP).map(|at| add_list(builder, at)));
        builder.heading("Comportamiento");
        lists.extend((GROUP..ALL_LISTS.len()).map(|at| add_list(builder, at)));
        boxes.extend((0..FIRST_ICON).map(|at| add_box(builder, at)));
        builder.heading("Área de notificación");
        boxes.extend((FIRST_ICON..ALL_BOXES.len()).map(|at| add_box(builder, at)));
        let page = Self {
            preview: Some((drawing, preview)),
            lists,
            boxes,
        };
        page.refresh();
        page
    }

    pub fn refresh(&self) {
        if let Some((drawing, shown)) = &self.preview {
            let now = Preview::read();
            if *shown.borrow() != now {
                shown.replace(now);
                drawing.repaint();
            }
        }
        let is_open = |list: &Window| list.send(cb::IS_OPEN, 0, 0) != 0;
        if self.lists.iter().any(is_open) {
            return;
        }
        if let Some(control) = self.lists.get(PLACE) {
            let rows = match is_at_a_side() {
                true => &PLACES_AT_A_SIDE,
                false => ALL_LISTS[PLACE].rows,
            };
            control.send(cb::RESET, 0, 0);
            for row in rows {
                control.send_text(cb::ADD, row);
            }
        }
        for (control, list) in self.lists.iter().zip(&ALL_LISTS) {
            control.send(cb::SET_SELECTED, list.row() as usize, 0);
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
            let result = place.set_number(number);
            result.map_err(|error| error.to_string())
        };
        for (control, list) in self.lists.iter().zip(&ALL_LISTS) {
            let row = control.send(cb::GET_SELECTED, 0, 0);
            let is_open = control.send(cb::IS_OPEN, 0, 0) != 0;
            if let Ok(row) = u32::try_from(row)
                && !is_open
                && row != list.row()
            {
                set(&list.place, row)?;
            }
        }
        for (control, (_, _, place, usual)) in self.boxes.iter().zip(&ALL_BOXES) {
            let is_on = control.send(cb::GET_CHECK, 0, 0) != 0;
            if is_on != is_checked(place, *usual) {
                set(place, is_on.into())?;
            }
        }
        if has_changed {
            announce_change();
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
            assert!((list.usual as usize) < list.rows.len(), "{}", list.name);
        }
        assert_eq!(ALL_LISTS[PLACE].rows.len(), PLACES_AT_A_SIDE.len());
        assert!(LISTS + ALL_LISTS.len() as u16 <= BOXES);
        assert!(BOXES + ALL_BOXES.len() as u16 <= LINK);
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
