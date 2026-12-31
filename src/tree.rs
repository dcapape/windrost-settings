//! The pages, as a tree.

use crate::native::{Window, color, find_in, icon, system_color, wide};
use std::cell::{Cell, RefCell};
use std::ffi::c_void;

/// `TVITEMEXW`.
#[repr(C)]
#[derive(Default)]
struct Item {
    mask: u32,
    item: usize,
    state: [u32; 2],
    text: usize,
    text_size: i32,
    image: i32,
    selected_image: i32,
    children: i32,
    data: usize,
    rest: [u32; 6],
}

/// `TVINSERTSTRUCTW`.
#[repr(C)]
struct New {
    parent: usize,
    after: usize,
    item: Item,
}

/// `NMHDR`. It goes apart because in 64 bits it ends with a gap, and what follows it does not fill
/// that gap.
#[repr(C)]
pub struct Header {
    pub window: usize,
    id: usize,
    pub code: i32,
}

/// `TVITEMW`.
#[repr(C)]
struct Told {
    mask: u32,
    item: usize,
    state: [u32; 2],
    text: usize,
    text_size: i32,
    image: i32,
    selected_image: i32,
    children: i32,
    data: usize,
}

/// `NMTREEVIEWW`, up to the row that is now selected.
#[repr(C)]
pub struct Notice {
    pub header: Header,
    action: u32,
    old: Told,
    new: Told,
}

// The places that Windows gives them.
#[cfg(target_pointer_width = "64")]
const _: () = {
    use std::mem::offset_of;
    assert!(size_of::<Item>() == 80 && offset_of!(Item, data) == 48);
    assert!(offset_of!(New, item) == 16);
    assert!(offset_of!(Notice, action) == 24);
    assert!(offset_of!(Notice, new) == 88);
    assert!(offset_of!(Notice, new) + offset_of!(Told, data) == 136);
};

impl Notice {
    /// `TVN_SELCHANGEDW`.
    pub const SELECTED: i32 = -451;
    /// `TVN_ITEMEXPANDEDW`: with its mark or with the keys.
    pub const EXPANDED: i32 = -455;
    /// `NM_DBLCLK`.
    pub const DOUBLE_CLICK: i32 = -3;

    /// Whether what has been expanded is open now.
    pub fn is_open(&self) -> bool {
        const OPEN: u32 = 2;
        self.action & 3 == OPEN
    }

    /// The number that row was added with.
    pub fn row(&self) -> usize {
        self.new.data
    }
}

#[link(name = "comctl32", kind = "raw-dylib")]
unsafe extern "system" {
    fn ImageList_Create(width: i32, height: i32, flags: u32, count: i32, grow: i32) -> usize;
    fn ImageList_Destroy(list: usize) -> i32;
    fn ImageList_ReplaceIcon(list: usize, at: i32, icon: usize) -> i32;
}

#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn DestroyIcon(icon: usize) -> i32;
}

pub struct Tree {
    pub window: Window,
    /// The one of each page, or nothing if it is not among those that are shown.
    rows: RefCell<Vec<Option<usize>>>,
    /// Those of the pages, in order.
    icons: Vec<char>,
    /// It is being changed from here.
    is_filling: Cell<bool>,
    images: Cell<usize>,
    /// The row that was opened the last time, or none yet.
    open: Cell<Option<usize>>,
}

impl Tree {
    pub fn new(parent: Window, id: u16, icons: Vec<char>) -> Self {
        /// With the marks that open and close, the selection seen without the focus and as wide as
        /// the tree, and without a horizontal bar.
        const STYLE: u32 = 0x1 | 0x4 | 0x20 | 0x1000 | 0x8000;
        const TAB_STOP: u32 = 0x0001_0000;
        type SetTheme = unsafe extern "system" fn(usize, *const u16, *const u16) -> i32;
        let window = parent.control("SysTreeView32", "", STYLE | TAB_STOP, id);
        if let Some(address) = find_in("uxtheme.dll", c"SetWindowTheme") {
            // SAFETY: it is the type of that function, and the text ends in a null.
            unsafe {
                let set_theme = std::mem::transmute::<*const c_void, SetTheme>(address);
                set_theme(window.0, wide("Explorer").as_ptr(), std::ptr::null());
            }
        }
        Self {
            window,
            rows: RefCell::default(),
            icons,
            is_filling: Cell::new(false),
            images: Cell::new(0),
            open: Cell::new(None),
        }
    }

    /// Whether what it tells is only because it is being filled in.
    pub fn is_filling(&self) -> bool {
        self.is_filling.get()
    }

    /// Leaves only these rows, each with its page and the one it goes inside of. Without any, it says
    /// so.
    pub fn fill<'a>(&self, rows: impl IntoIterator<Item = (usize, Option<usize>, &'a str)>) {
        const DELETE: u32 = 0x1101;
        const EVERYTHING: isize = -0x1_0000;
        const NO_PAGE: usize = usize::MAX;
        const PAINTS: u32 = 0xB;
        self.is_filling.set(true);
        self.window.send(PAINTS, 0, 0);
        self.window.send(DELETE, 0, EVERYTHING);
        *self.rows.borrow_mut() = vec![None; self.icons.len()];
        self.open.set(None);
        let mut is_empty = true;
        for (page, parent, text) in rows {
            self.add(page, parent, text);
            is_empty = false;
        }
        if is_empty {
            self.add(NO_PAGE, None, "Sin resultados");
        }
        self.window.send(PAINTS, 1, 0);
        self.window.repaint();
        self.is_filling.set(false);
    }

    /// Whether that page has a row.
    pub fn has(&self, page: usize) -> bool {
        self.rows.borrow().get(page).is_some_and(Option::is_some)
    }

    /// Adds a row, at the end or inside another one, which stays closed.
    fn add(&self, page: usize, parent: Option<usize>, text: &str) {
        const TEXT_IMAGES_AND_DATA: u32 = 0x1 | 0x2 | 0x4 | 0x20;
        const LAST: usize = -0xFFFE_isize as usize;
        const INSERT: u32 = 0x1132;
        let mut rows = self.rows.borrow_mut();
        /// `I_IMAGENONE`.
        const NO_IMAGE: i32 = -2;
        let image = match page < rows.len() {
            true => 2 * page as i32,
            false => NO_IMAGE,
        };
        let text = wide(text);
        let parent = parent.and_then(|parent| rows[parent]).unwrap_or(0);
        let new = New {
            parent,
            after: LAST,
            item: Item {
                mask: TEXT_IMAGES_AND_DATA,
                text: text.as_ptr() as usize,
                image,
                selected_image: if image < 0 { image } else { image + 1 },
                data: page,
                ..Item::default()
            },
        };
        let added = self.window.send(INSERT, 0, (&raw const new) as isize);
        if let Some(row) = rows.get_mut(page) {
            *row = Some(added as usize);
        }
    }

    /// Opens a row and closes the others. If it was the last one that was opened, it stays as the
    /// user has left it.
    pub fn open_only(&self, row: usize) {
        const EXPAND: u32 = 0x1102;
        const CLOSE: usize = 1;
        const OPEN: usize = 2;
        if self.open.replace(Some(row)) == Some(row) {
            return;
        }
        // Not borrowed while it is sent: the notices of the tree come back here.
        let rows = self.rows.borrow().clone();
        for (at, &item) in rows.iter().enumerate() {
            if let Some(item) = item.filter(|_| at != row) {
                self.window.send(EXPAND, CLOSE, item as isize);
            }
        }
        if let Some(&Some(item)) = rows.get(row) {
            self.window.send(EXPAND, OPEN, item as isize);
        }
    }

    pub fn select(&self, row: usize) {
        const SELECT: u32 = 0x110B;
        const THIS: usize = 9;
        let row = self.rows.borrow().get(row).copied().flatten();
        if let Some(row) = row {
            self.window.send(SELECT, THIS, row as isize);
        }
    }

    /// With the height of the rows and the size of the icons in pixels. `is_plain` says whether what
    /// is selected keeps the color of its text.
    pub fn set_scale(&self, height: i32, side: i32, is_plain: bool) {
        const SET_HEIGHT: u32 = 0x111B;
        const SET_IMAGES: u32 = 0x1109;
        const WITH_ALPHA: u32 = 0x20;
        // They come as `BBGGRR`.
        let swap = |color: u32| color >> 16 & 0xFF | color & 0xFF00 | (color & 0xFF) << 16;
        let normal = swap(system_color(color::WINDOW_TEXT));
        let selected = match is_plain {
            true => normal,
            false => swap(system_color(color::HIGHLIGHT_TEXT)),
        };
        // SAFETY: the icons are copied, and the old list is deleted when it is no longer used.
        unsafe {
            let count = 2 * self.icons.len() as i32;
            let images = ImageList_Create(side, side, WITH_ALPHA, count, 0);
            for &drawing in &self.icons {
                for color in [normal, selected] {
                    let icon = icon(drawing, side, color);
                    ImageList_ReplaceIcon(images, -1, icon);
                    DestroyIcon(icon);
                }
            }
            self.window.send(SET_IMAGES, 0, images as isize);
            let old = self.images.replace(images);
            if old != 0 {
                ImageList_Destroy(old);
            }
        }
        self.window.send(SET_HEIGHT, height as usize, 0);
    }
}
