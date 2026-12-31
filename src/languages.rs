//! The page of the languages of the programs: those the user prefers, in order. In Windows only its
//! own settings can change them.

use crate::native::{Window, find_function, wide};
use crate::region::{self, Named};
use crate::system;
use crate::window::{Builder, cb};
use std::cell::Cell;
use std::ptr::null_mut;

const PREFERRED: u16 = 280;
const NEW: u16 = 281;
const ADD: u16 = 282;
const IN_WINDOWS: u16 = 283;
/// The first of the buttons that remove one.
const REMOVE: u16 = 400;

const PAGE_OF_WINDOWS: &str = "ms-settings:regionlanguage";

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetUserPreferredUILanguages(
        flags: u32,
        count: *mut u32,
        target: *mut u16,
        size: *mut u32,
    ) -> i32;
}

/// `MiosSetUserLanguages`, which only windrost has.
type Set = unsafe extern "system" fn(*const u16) -> i32;

/// The names of those the user prefers, with the first one first.
fn preferred() -> Vec<String> {
    const BY_NAME: u32 = 8;
    let (mut count, mut size) = (0, 0);
    // SAFETY: the first time it only says the size, and the second one the room is given.
    let list = unsafe {
        GetUserPreferredUILanguages(BY_NAME, &mut count, null_mut(), &mut size);
        let mut list = vec![0; size as usize];
        GetUserPreferredUILanguages(BY_NAME, &mut count, list.as_mut_ptr(), &mut size);
        list
    };
    let names = list
        .split(|&unit| unit == 0)
        .filter(|name| !name.is_empty());
    names.map(String::from_utf16_lossy).collect()
}

fn prefer(names: &[String]) -> Result<(), String> {
    let list: String = names.iter().map(|name| format!("{name}\0")).collect();
    let set = find_function(c"MiosSetUserLanguages");
    // SAFETY: it is the function with that name, and the list ends in an empty text.
    let done = set.is_some_and(|set| unsafe {
        let set: Set = std::mem::transmute(set);
        set(wide(&list).as_ptr()) != 0
    });
    done.then_some(())
        .ok_or_else(|| "No se pueden cambiar los idiomas.".into())
}

/// What a button has asked for, which is done once its notice has ended.
#[derive(Clone, Copy)]
enum Asked {
    Add(usize),
    Remove(usize),
}

pub struct Page {
    preferred: Vec<String>,
    /// Those that can be added, and only where they can.
    others: Vec<Named>,
    lists: Option<[Window; 2]>,
    asked: Cell<Option<Asked>>,
}

impl Page {
    pub fn build(builder: &mut Builder) -> Self {
        let preferred = preferred();
        let mut others = region::languages();
        let shown = |name: &String| {
            let found = others.iter().find(|(own, _)| own == name);
            found.map_or_else(|| name.clone(), |(_, shown)| shown.clone())
        };
        let shown: Vec<String> = preferred.iter().map(shown).collect();
        others.retain(|(name, _)| !preferred.contains(name));
        let mut page = Self {
            preferred,
            others,
            lists: None,
            asked: Cell::new(None),
        };
        let place = |at: usize| match at {
            0 => "Idioma preferido".into(),
            _ => format!("Alternativa {}", at + 1),
        };
        if !system::is_mi_os() {
            for (at, shown) in shown.iter().enumerate() {
                builder.row(&place(at), shown);
            }
            builder.heading("En la Configuración de Windows");
            builder.button("Idiomas", IN_WINDOWS);
            return page;
        }
        for ((at, id), shown) in (REMOVE..).enumerate().zip(&shown) {
            let button = builder.row_with_button(&place(at), shown, "Quitar", id);
            // There always has to be one.
            button.enable(shown.len() > 1 && page.preferred.len() > 1);
        }
        let first = builder.choice("Preferido", PREFERRED);
        for shown in &shown {
            first.send_text(cb::ADD, shown);
        }
        first.send(cb::SET_SELECTED, 0, 0);
        builder.note("Cada programa usa el primer idioma de la lista que admite.");
        builder.note("El cambio se aplica al volver a abrirlo.");
        builder.note("Las aplicaciones del sistema solo están disponibles en español.");
        builder.heading("Añadir un idioma");
        let new = builder.choice("Nuevo", NEW);
        for (_, shown) in &page.others {
            new.send_text(cb::ADD, shown);
        }
        builder.button("Añadir", ADD);
        page.lists = Some([first, new]);
        page
    }

    /// Says whether there is something to apply.
    pub fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        let Some([_, new]) = self.lists else {
            if id == IN_WINDOWS && notice == 0 {
                window.open(PAGE_OF_WINDOWS);
            }
            return false;
        };
        match id {
            PREFERRED => return cb::has_chosen(notice),
            ADD if notice == 0 => {
                let at = new.send(cb::GET_SELECTED, 0, 0) as usize;
                self.asked
                    .set((at < self.others.len()).then_some(Asked::Add(at)));
            }
            REMOVE.. if notice == 0 => {
                let at = usize::from(id - REMOVE);
                self.asked.set(Some(Asked::Remove(at)));
            }
            _ => {}
        }
        self.asked.get().is_some()
    }

    /// Says whether they are no longer the ones that it shows.
    pub fn refresh(&self) -> bool {
        let lists = self.lists.iter().flatten();
        let is_open = |list: &Window| list.send(cb::IS_OPEN, 0, 0) != 0;
        !lists.into_iter().any(is_open) && preferred() != self.preferred
    }

    pub fn apply(&self) -> Result<(), String> {
        let Some([first, _]) = self.lists else {
            return Ok(());
        };
        let mut names = self.preferred.clone();
        match self.asked.take() {
            Some(Asked::Add(at)) => names.push(self.others[at].0.clone()),
            Some(Asked::Remove(at)) if at < names.len() && names.len() > 1 => {
                names.remove(at);
            }
            Some(Asked::Remove(_)) => {}
            None => {
                let at = first.send(cb::GET_SELECTED, 0, 0) as usize;
                let is_open = first.send(cb::IS_OPEN, 0, 0) != 0;
                if !is_open && (1..names.len()).contains(&at) {
                    let chosen = names.remove(at);
                    names.insert(0, chosen);
                }
            }
        }
        if names == self.preferred {
            return Ok(());
        }
        prefer(&names)
    }
}
