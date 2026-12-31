//! The page of the taskbar. That of windrost is RustShell, which reads these values when it is told that
//! a setting has changed. Windows does not document its own: there, a button opens its page.

use crate::native::{Window, announce_change};
use crate::registry::{Place, Root};
use crate::system;
use crate::window::{Builder, cb};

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

pub struct Page {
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
                lists: Vec::new(),
                boxes: Vec::new(),
            };
        }
        let lists = (LISTS..).zip(&ALL_LISTS);
        let lists = lists
            .map(|(id, list)| {
                let control = builder.choice(list.name, id);
                for row in list.rows {
                    control.send_text(cb::ADD, row);
                }
                control
            })
            .collect();
        let boxes = (BOXES..).zip(&ALL_BOXES);
        let boxes = boxes
            .map(|(id, (name, text, _, _))| {
                let control = builder.check(name, id);
                control.set_text(text);
                control
            })
            .collect();
        let page = Self { lists, boxes };
        page.refresh();
        page
    }

    pub fn refresh(&self) {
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
}
