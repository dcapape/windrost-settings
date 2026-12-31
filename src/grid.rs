//! A grid of tiles to choose one of them: colors, pictures, themes or pointers. It is a list of the
//! system, so it is used with the mouse and the keyboard like the others, and only the tiles are
//! drawn here.

use crate::native::{
    Rect, Window, color, delete_images, draw_pixels, draw_pointer, draw_wrapped, fill, font_of,
    icon_font_text, new_images, set_text_color, system_color, wide,
};
use crate::thumbs;
use crate::tree::Header;
use std::cell::{Cell, RefCell};

/// `LVITEMW`.
#[repr(C)]
#[derive(Default)]
struct Item {
    mask: u32,
    at: i32,
    column: i32,
    state: u32,
    state_mask: u32,
    text: usize,
    text_size: i32,
    image: i32,
    data: usize,
    rest: [usize; 4],
}

/// `NMLVCUSTOMDRAW`, up to what is used here.
#[repr(C)]
struct Drawing {
    header: Header,
    stage: u32,
    context: usize,
    area: Rect,
    item: usize,
}

/// `NMLISTVIEW`, up to what is used here, and `NMITEMACTIVATE`, which starts the same.
#[repr(C)]
struct Changed {
    header: Header,
    item: i32,
    column: i32,
    new: u32,
    old: u32,
}

/// `NMLVKEYDOWN`, up to the key.
#[repr(C)]
struct Key {
    header: Header,
    key: u16,
}

#[cfg(target_pointer_width = "64")]
const _: () = {
    use std::mem::offset_of;
    assert!(offset_of!(Drawing, context) == 32 && offset_of!(Drawing, item) == 56);
    assert!(offset_of!(Changed, item) == 24 && offset_of!(Key, key) == 24);
    assert!(offset_of!(Item, text) == 24 && offset_of!(Item, data) == 40);
};

mod lvm {
    pub const SET_BACK: u32 = 0x1001;
    pub const SET_IMAGES: u32 = 0x1003;
    pub const DELETE_ALL: u32 = 0x1009;
    pub const NEXT: u32 = 0x100C;
    pub const RECT: u32 = 0x100E;
    pub const SET_STATE: u32 = 0x102B;
    pub const SET_SPACING: u32 = 0x1035;
    pub const SET_EXTENDED: u32 = 0x1036;
    pub const INSERT: u32 = 0x104D;
}

/// The notices with which a page is told what is done in a grid.
pub const CHOSEN: u16 = 1;
pub const OTHER: u16 = 100;

/// What a tile shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    /// `0xRRGGBB`.
    Color(u32),
    /// To choose another one, which is not in the grid. It is never the chosen one.
    Other,
    Picture(String),
    Theme(Theme),
    /// The file, or nothing for the one of the system with that number.
    Pointer(String, usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub picture: Option<String>,
    pub color: u32,
    pub accent: u32,
    pub is_system_dark: bool,
    pub are_programs_dark: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub name: String,
    pub look: Look,
}

impl Tile {
    pub fn new(name: impl Into<String>, look: Look) -> Self {
        let name = name.into();
        Self { name, look }
    }
}

/// How big the tiles of a grid are.
#[derive(Clone, Copy, PartialEq)]
pub enum Size {
    /// Without names, which are only for those who read the window aloud.
    Swatch,
    Picture,
    Pointer,
}

impl Size {
    const fn tile(self) -> (i32, i32) {
        match self {
            Self::Swatch => (36, 36),
            Self::Picture => (112, 63),
            Self::Pointer => (88, 44),
        }
    }

    /// Each tile with what is around it.
    const fn cell(self) -> (i32, i32) {
        /// Of the names, which have two lines at most.
        const NAME: i32 = 36;
        let (width, height) = self.tile();
        match self {
            Self::Swatch => (width + 10, height + 10),
            Self::Picture | Self::Pointer => (width + 14, height + 8 + NAME),
        }
    }
}

/// What a notice of a grid means for its page.
pub enum Told {
    Nothing,
    /// What the list has to be answered.
    Answer(isize),
    /// Another tile has been chosen, or none, and the page has to say which one it is.
    Chosen,
    /// Another one, which is not in the grid, is wanted.
    Other,
}

pub struct Grid {
    pub window: Window,
    pub id: u16,
    size: Size,
    dpi: Cell<u32>,
    tiles: RefCell<Vec<Tile>>,
    /// It is being changed from here.
    is_changing: Cell<bool>,
}

const SELECTED: u32 = 2;
const FOCUSED: u32 = 1;

impl Grid {
    pub fn new(parent: Window, id: u16, size: Size, dpi: u32) -> Self {
        /// With one chosen, which is seen without the focus, in order and without bars.
        const STYLE: u32 = 0x4 | 0x8 | 0x100 | 0x2000;
        const TAB_STOP: u32 = 0x0001_0000;
        const HIDE_LABELS: usize = 0x2_0000;
        const DOUBLE_BUFFER: usize = 0x1_0000;
        let window = parent.control("SysListView32", "", STYLE | TAB_STOP, id);
        let extended = match size {
            Size::Swatch => HIDE_LABELS | DOUBLE_BUFFER,
            _ => DOUBLE_BUFFER,
        };
        window.send(lvm::SET_EXTENDED, extended, extended as isize);
        let grid = Self {
            window,
            id,
            size,
            dpi: Cell::new(0),
            tiles: RefCell::default(),
            is_changing: Cell::new(false),
        };
        grid.set_scale(dpi);
        grid
    }

    fn scaled(&self, pixels: i32) -> i32 {
        pixels * self.dpi.get() as i32 / 96
    }

    pub fn set_scale(&self, dpi: u32) {
        const NORMAL: usize = 0;
        if self.dpi.replace(dpi) == dpi {
            return;
        }
        // They are empty: they only say how big what is drawn here is.
        let (width, height) = self.size.tile();
        let images = new_images(self.scaled(width), self.scaled(height));
        // The list deletes them when it ends, but not the ones it had before.
        let old = self.window.send(lvm::SET_IMAGES, NORMAL, images as isize);
        delete_images(old as usize);
        let (width, height) = self.size.cell();
        let (width, height) = (self.scaled(width), self.scaled(height));
        let both = height << 16 | width;
        self.window.send(lvm::SET_SPACING, 0, both as isize);
    }

    /// The color of what it is on, as `0xBBGGRR`.
    pub fn set_back(&self, color: u32) {
        self.window.send(lvm::SET_BACK, 0, color as isize);
        self.window.repaint();
    }

    fn columns(&self, width: i32) -> i32 {
        (width / self.scaled(self.size.cell().0)).max(1)
    }

    /// How tall all the rows are, in a control that is that wide.
    pub fn height(&self, width: i32) -> i32 {
        let count = self.tiles.borrow().len() as i32;
        let columns = self.columns(width);
        (count + columns - 1) / columns * self.scaled(self.size.cell().1)
    }

    /// The top and the bottom of the row that has the focus.
    pub fn focused_row(&self) -> (i32, i32) {
        let row = self.at(FOCUSED).unwrap_or(0) as i32 / self.columns(self.window.client().right);
        let height = self.scaled(self.size.cell().1);
        (row * height, (row + 1) * height)
    }

    /// Changes the tiles, if they are others.
    pub fn show(&self, tiles: Vec<Tile>, chosen: Option<usize>) {
        const TEXT: u32 = 1;
        if *self.tiles.borrow() != tiles {
            self.is_changing.set(true);
            let names: Vec<_> = tiles.iter().map(|tile| wide(&tile.name)).collect();
            *self.tiles.borrow_mut() = tiles;
            self.window.send(lvm::DELETE_ALL, 0, 0);
            for (at, name) in (0..).zip(&names) {
                let item = Item {
                    mask: TEXT,
                    at,
                    text: name.as_ptr() as usize,
                    ..Item::default()
                };
                self.window.send(lvm::INSERT, 0, (&raw const item) as isize);
            }
            self.is_changing.set(false);
            self.window.repaint();
        }
        self.choose(chosen);
    }

    fn choose(&self, chosen: Option<usize>) {
        if self.at(SELECTED) == chosen {
            return;
        }
        let state = |at: usize, state: u32| {
            let item = Item {
                state,
                state_mask: SELECTED | FOCUSED,
                ..Item::default()
            };
            let item = (&raw const item) as isize;
            self.window.send(lvm::SET_STATE, at, item);
        };
        self.is_changing.set(true);
        state(usize::MAX, 0);
        if let Some(at) = chosen {
            state(at, SELECTED | FOCUSED);
        }
        self.is_changing.set(false);
    }

    fn at(&self, state: u32) -> Option<usize> {
        let found = self.window.send(lvm::NEXT, usize::MAX, state as isize);
        usize::try_from(found).ok()
    }

    fn is_other(&self, at: usize) -> bool {
        let tiles = self.tiles.borrow();
        tiles.get(at).is_some_and(|tile| tile.look == Look::Other)
    }

    /// The chosen tile, if it is one that is worth something.
    pub fn chosen(&self) -> Option<usize> {
        self.at(SELECTED).filter(|&at| !self.is_other(at))
    }

    /// Whether the one that has the focus is the one to choose another.
    pub fn is_on_other(&self) -> bool {
        self.at(FOCUSED).is_some_and(|at| self.is_other(at))
    }

    /// A notice of the list, of which only the header is known.
    ///
    /// # Safety
    ///
    /// It is one that has come from this list.
    pub unsafe fn told(&self, notice: *const Header) -> Told {
        const CUSTOM_DRAW: i32 = -12;
        const CLICK: i32 = -2;
        const CHANGED: i32 = -101;
        const KEY_DOWN: i32 = -155;
        const SPACE: u16 = 0x20;
        // SAFETY: each code comes with its structure.
        unsafe {
            match (*notice).code {
                CUSTOM_DRAW => Told::Answer(self.draw(&*notice.cast())),
                CHANGED if !self.is_changing.get() => {
                    let changed = &*notice.cast::<Changed>();
                    let is_new = changed.new & SELECTED != 0 && changed.old & SELECTED == 0;
                    let at = usize::try_from(changed.item);
                    match is_new && at.is_ok_and(|at| !self.is_other(at)) {
                        true => Told::Chosen,
                        false => Told::Nothing,
                    }
                }
                CLICK => match usize::try_from((*notice.cast::<Changed>()).item) {
                    Ok(at) if self.is_other(at) => Told::Other,
                    Ok(_) => Told::Nothing,
                    // Out of the tiles, none stays chosen.
                    Err(_) => Told::Chosen,
                },
                KEY_DOWN if (*notice.cast::<Key>()).key == SPACE && self.is_on_other() => {
                    Told::Other
                }
                _ => Told::Nothing,
            }
        }
    }

    fn draw(&self, drawing: &Drawing) -> isize {
        const BEFORE: u32 = 0x1;
        const BEFORE_ITEM: u32 = 0x1_0001;
        const EACH_ITEM: isize = 0x20;
        const SKIP: isize = 4;
        match drawing.stage {
            BEFORE => EACH_ITEM,
            BEFORE_ITEM => {
                if let Some(tile) = self.tiles.borrow().get(drawing.item) {
                    self.draw_tile(drawing.context, drawing.item, tile);
                }
                SKIP
            }
            _ => 0,
        }
    }

    fn draw_tile(&self, context: usize, at: usize, tile: &Tile) {
        const ICON: i32 = 1;
        let mut place = Rect {
            left: ICON,
            ..Rect::default()
        };
        self.window.send(lvm::RECT, at, (&raw mut place) as isize);
        let (width, height) = self.size.tile();
        let (width, height) = (self.scaled(width), self.scaled(height));
        let left = (place.left + place.right - width) / 2;
        let top = place.top + self.scaled(4);
        let area = Rect {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        let text = system_color(color::WINDOW_TEXT);
        match &tile.look {
            Look::Color(color) => fill(context, area, swap(*color)),
            Look::Other => {
                const PLUS: char = '\u{E710}';
                set_text_color(context, text);
                icon_font_text(context, PLUS, self.scaled(16), area);
            }
            Look::Picture(path) => self.draw_picture(context, path, area),
            Look::Theme(theme) => self.draw_theme(context, theme, area),
            Look::Pointer(file, which) => {
                let side = self.scaled(32);
                let x = (area.left + area.right - side) / 2;
                let y = (area.top + area.bottom - side) / 2;
                draw_pointer(context, file, *which, (x, y), side);
            }
        }
        let line = self.scaled(1).max(1);
        frame(context, area, line, system_color(color::LINE));
        if self.at(SELECTED) == Some(at) && tile.look != Look::Other || self.is_marked(at) {
            // With the focus it is thicker.
            let thickness = self.scaled(2 + i32::from(self.window.has_focus()));
            let around = grown(area, self.scaled(4));
            frame(context, around, thickness, system_color(color::HIGHLIGHT));
        }
        if self.size != Size::Swatch {
            let name = Rect {
                left: place.left,
                top: area.bottom + self.scaled(6),
                right: place.right,
                bottom: area.bottom + self.scaled(6 + 32),
            };
            set_text_color(context, text);
            draw_wrapped(context, font_of(self.window), &tile.name, name);
        }
    }

    /// Whether it has the keyboard, although it is not a choice.
    fn is_marked(&self, at: usize) -> bool {
        self.window.has_focus() && self.at(FOCUSED) == Some(at)
    }

    fn draw_picture(&self, context: usize, path: &str, area: Rect) {
        let size = (area.right - area.left, area.bottom - area.top);
        match thumbs::get(self.window.parent(), path, size) {
            Some(pixels) => draw_pixels(context, (area.left, area.top), size, &pixels),
            None => fill(context, area, system_color(color::LINE)),
        }
    }

    /// Its background, with a window and the taskbar.
    fn draw_theme(&self, context: usize, theme: &Theme, area: Rect) {
        const LIGHT: u32 = 0xFA_FAFA;
        const DARK: u32 = 0x20_2020;
        let back = |is_dark: bool| if is_dark { DARK } else { LIGHT };
        match &theme.picture {
            Some(path) => self.draw_picture(context, path, area),
            None => fill(context, area, swap(theme.color)),
        }
        let bar = Rect {
            top: area.bottom - self.scaled(8),
            ..area
        };
        fill(context, bar, back(theme.is_system_dark));
        let side = self.scaled(4);
        let middle = (bar.left + bar.right - side) / 2;
        let start = Rect {
            left: middle,
            top: bar.top + self.scaled(2),
            right: middle + side,
            bottom: bar.top + self.scaled(2) + side,
        };
        fill(context, start, swap(theme.accent));
        let window = Rect {
            left: area.right - self.scaled(58),
            top: area.top + self.scaled(10),
            right: area.right - self.scaled(10),
            bottom: bar.top - self.scaled(9),
        };
        fill(context, window, back(theme.are_programs_dark));
        let text = Rect {
            left: window.left + self.scaled(5),
            top: window.top + self.scaled(6),
            right: window.right - self.scaled(12),
            bottom: window.top + self.scaled(9),
        };
        fill(context, text, swap(0x80_8080));
        let button = Rect {
            left: window.right - self.scaled(22),
            top: window.bottom - self.scaled(12),
            right: window.right - self.scaled(5),
            bottom: window.bottom - self.scaled(5),
        };
        fill(context, button, swap(theme.accent));
    }
}

fn swap(color: u32) -> u32 {
    crate::look::swapped(color)
}

fn grown(area: Rect, by: i32) -> Rect {
    Rect {
        left: area.left - by,
        top: area.top - by,
        right: area.right + by,
        bottom: area.bottom + by,
    }
}

/// The edge of a place, inwards.
fn frame(context: usize, area: Rect, thickness: i32, color: u32) {
    let sides = [
        Rect {
            bottom: area.top + thickness,
            ..area
        },
        Rect {
            top: area.bottom - thickness,
            ..area
        },
        Rect {
            right: area.left + thickness,
            ..area
        },
        Rect {
            left: area.right - thickness,
            ..area
        },
    ];
    for side in sides {
        fill(context, side, color);
    }
}
