//! The window: the tree of pages on the left and the chosen one on the right.

use crate::native::*;
use crate::tree::{Header, Notice, Tree};
use crate::{
    CLASS, Page, TITLE, about, address, bar, bluetooth, cards, clock, devices, formats, languages,
    memory, mouse, netsh, personal, proxy, region, screen, themes, typing, volume, wifi, wireless,
};
use std::cell::{Cell, OnceCell, RefCell};

/// The measures are for a screen at 100 %, and are multiplied by the scale of the one it is on.
const SIZE: (i32, i32) = (760, 560);
const SMALLEST: (i32, i32) = (540, 340);
const TREE_WIDTH: i32 = 190;
const TREE_ROW: i32 = 32;
/// Where the title of the page and its controls start.
const TITLE_TOP: i32 = 14;
const TOP: i32 = 60;
const MARGIN: i32 = 20;
const LABEL_WIDTH: i32 = 150;
const ROW: i32 = 34;
/// Where what goes after the names starts.
const VALUE: i32 = LABEL_WIDTH + 12;
const FIELD_WIDTH: i32 = 220;
const LINE: i32 = 16;
const BUTTON_HEIGHT: i32 = 26;
const BUTTON_GAP: i32 = 12;

mod id {
    pub const TREE: u16 = 100;
    /// The names of what is shown, which are written in gray.
    pub const LABEL: u16 = 101;
    pub const TEXT: u16 = 102;
    pub const SLIDER: u16 = 103;
}

/// The messages and notices of drop-down lists, and those of check boxes.
pub mod cb {
    pub const ADD: u32 = 0x143;
    pub const GET_SELECTED: u32 = 0x147;
    pub const RESET: u32 = 0x14B;
    pub const SET_SELECTED: u32 = 0x14E;
    pub const IS_OPEN: u32 = 0x157;
    pub const GET_CHECK: u32 = 0xF0;
    pub const SET_CHECK: u32 = 0xF1;

    /// Whether the notice is one of those that come when something is chosen in a list. With the
    /// list open, the arrows only move through it: it also has to be looked at when it closes.
    pub fn has_chosen(notice: u16) -> bool {
        const SELECTION_CHANGED: u16 = 1;
        const CLOSED: u16 = 8;
        [SELECTION_CHANGED, CLOSED].contains(&notice)
    }
}

/// The notices of the fields to write in.
pub mod field {
    pub const CHANGED: u16 = 0x300;
}

/// What the pages do that need nothing else from the window.
pub trait Custom {
    /// Some setting has changed, here or in another program.
    fn refresh(&self) {}

    /// Says whether something has been chosen that has to be set with `apply`.
    fn command(&self, window: Window, id: u16, notice: u16) -> bool;

    fn slide(&self) {}

    fn apply(&self) -> Result<(), String> {
        Ok(())
    }
}

/// What a page has inside.
pub enum Content {
    Clock(clock::Clock),
    Region(region::Region),
    Formats(formats::Formats),
    Network(cards::Page),
    Wifi(wireless::Page),
    Address(address::Page),
    Proxy(proxy::Page),
    Bluetooth(devices::Page),
    NewDevice(devices::NewDevice),
    Display(screen::Page),
    Night(screen::Night),
    Tint(screen::Tint),
    Sound(volume::Page),
    Programs(volume::Programs),
    Keyboard(typing::Page),
    Layouts(typing::Layouts),
    Aids(typing::Aids),
    Mouse(mouse::Page),
    Taskbar(bar::Page),
    Custom(Box<dyn Custom>),
    Languages(languages::Page),
    System(memory::Page),
    About(about::About),
}

/// A control and its place inside the page. Without a width, it reaches the margin.
struct Placed {
    control: Window,
    x: i32,
    y: i32,
    width: Option<i32>,
    height: i32,
    /// It is as tall as the lines it has, and moves what is below.
    is_lines: bool,
}

/// A control that slides along a line, and what it is worth written next to it.
pub struct Slider {
    pub control: Window,
    text: Window,
}

impl Slider {
    pub fn position(&self) -> i32 {
        const POSITION: u32 = 0x400;
        self.control.send(POSITION, 0, 0) as i32
    }

    pub fn show(&self, position: i32, text: &str) {
        const SET_POSITION: u32 = 0x405;
        // While it is being dragged, it is already there.
        if self.position() != position {
            self.control.send(SET_POSITION, 1, position as isize);
        }
        self.text.set_text(text);
    }
}

/// Puts the controls of a page one below another.
pub struct Builder<'a> {
    window: Window,
    dpi: u32,
    fonts: &'a Fonts,
    placed: Vec<Placed>,
    y: i32,
    is_after_heading: bool,
}

impl Builder<'_> {
    pub fn dpi(&self) -> u32 {
        self.dpi
    }

    pub fn window(&self) -> Window {
        self.window
    }

    fn add(
        &mut self,
        (class, text, style, id): (&str, &str, u32, u16),
        (x, y): (i32, i32),
        (width, height): (Option<i32>, i32),
    ) -> Window {
        let control = self.window.control(class, text, style, id);
        control.send(wm::SET_FONT, self.fonts.text, 0);
        self.placed.push(Placed {
            control,
            x,
            y,
            width,
            height,
            is_lines: false,
        });
        control
    }

    fn label(&mut self, name: &str) {
        self.is_after_heading = false;
        let what = ("STATIC", name, TEXT_STYLE, id::LABEL);
        self.add(what, (0, self.y), (Some(LABEL_WIDTH), ROW));
    }

    /// A name and what it is worth, which the page can change.
    pub fn row(&mut self, name: &str, value: &str) -> Window {
        self.label(name);
        let what = ("STATIC", value, TEXT_STYLE, id::TEXT);
        let control = self.add(what, (VALUE, self.y), (None, ROW));
        self.y += ROW;
        control
    }

    /// The same with a button next to it.
    pub fn row_with_button(&mut self, name: &str, value: &str, text: &str, id: u16) -> Window {
        self.label(name);
        let what = ("STATIC", value, TEXT_STYLE, id::TEXT);
        self.add(what, (VALUE, self.y), (Some(FIELD_WIDTH), ROW));
        self.y += ROW;
        self.button_beside(text, id)
    }

    /// The same with several, against the margin, from right to left.
    pub fn row_with_buttons(
        &mut self,
        name: &str,
        value: &str,
        buttons: &[(&str, u16)],
    ) -> Vec<Window> {
        /// What there is for the value: the longest one is «Desconectando…».
        const WIDTH: i32 = 110;
        self.label(name);
        let what = ("STATIC", value, TEXT_STYLE, id::TEXT);
        self.add(what, (VALUE, self.y), (Some(WIDTH), ROW));
        let mut x = VALUE + WIDTH + 8;
        let mut added = Vec::new();
        for &(text, id) in buttons {
            let (button, width) = self.button_at(text, id, (x, self.y + 4));
            added.push(button);
            x += width + 8;
        }
        self.y += ROW;
        added
    }

    /// A name and a drop-down list.
    pub fn choice(&mut self, name: &str, id: u16) -> Window {
        const DROP_DOWN_LIST: u32 = 3;
        /// Together with the list that opens.
        const HEIGHT: i32 = 300;
        self.label(name);
        let style = DROP_DOWN_LIST | ws::VSCROLL | ws::TAB_STOP;
        let at = (VALUE, self.y + 5);
        let control = self.add(("COMBOBOX", "", style, id), at, (None, HEIGHT));
        self.y += ROW;
        control
    }

    /// A name and a box that is checked or not.
    pub fn check(&mut self, name: &str, id: u16) -> Window {
        const CHECK_BOX: u32 = 3;
        self.label(name);
        let what = ("BUTTON", "", CHECK_BOX | ws::TAB_STOP, id);
        let control = self.add(what, (VALUE, self.y), (None, ROW));
        self.y += ROW;
        control
    }

    /// A name and several lines, as many as its text has.
    pub fn lines(&mut self, name: &str) -> Window {
        /// `SS_NOPREFIX`: the others are only for one line.
        const STYLE: u32 = 0x80;
        self.label(name);
        // The first one is at the height of the name.
        let at = (VALUE, self.y + (ROW - LINE) / 2);
        let control = self.add(("STATIC", "", STYLE, id::TEXT), at, (None, LINE));
        if let Some(placed) = self.placed.last_mut() {
            placed.is_lines = true;
        }
        self.y += ROW;
        control
    }

    /// A name and a field to write in.
    pub fn field(&mut self, name: &str, id: u16) -> Window {
        const SCROLLS: u32 = 0x80;
        self.label(name);
        let what = ("EDIT", "", SCROLLS | ws::TAB_STOP, id);
        let control = self.add(what, (VALUE, self.y + 5), (Some(FIELD_WIDTH), 24));
        self.y += ROW;
        control
    }

    /// The same, without what is written being seen.
    pub fn password(&mut self, name: &str, id: u16) -> Window {
        let control = self.field(name, id);
        control.show_password(false);
        control
    }

    /// A name and a control that slides between those two ends.
    pub fn slider(&mut self, name: &str, (first, last): (i32, i32)) -> Slider {
        const NO_TICKS: u32 = 0x10;
        const SET_FIRST: u32 = 0x407;
        const SET_LAST: u32 = 0x408;
        const SET_PAGE: u32 = 0x415;
        /// Of what is written next to it.
        const TEXT_WIDTH: i32 = 100;
        self.label(name);
        let what = ("msctls_trackbar32", "", NO_TICKS | ws::TAB_STOP, id::SLIDER);
        let control = self.add(what, (VALUE - 8, self.y + 6), (Some(FIELD_WIDTH), 26));
        control.send(SET_FIRST, 0, first as isize);
        control.send(SET_LAST, 0, last as isize);
        control.send(SET_PAGE, 0, 10);
        let what = ("STATIC", "", TEXT_STYLE, id::TEXT);
        let at = (VALUE + FIELD_WIDTH + 4, self.y);
        let text = self.add(what, at, (Some(TEXT_WIDTH), ROW));
        self.y += ROW;
        Slider { control, text }
    }

    /// An explanation, in gray, below what has just been added.
    pub fn note(&mut self, text: &str) {
        self.add(
            ("STATIC", text, TEXT_STYLE, id::LABEL),
            (0, self.y),
            (None, ROW),
        );
        self.y += ROW;
    }

    /// The name of what comes next.
    pub fn heading(&mut self, text: &str) {
        const BEFORE: i32 = 16;
        let what = ("STATIC", text, TEXT_STYLE, id::TEXT);
        self.add(what, (0, self.y + BEFORE), (None, ROW));
        self.y += BEFORE + ROW;
        self.is_after_heading = true;
    }

    fn button_at(&mut self, text: &str, id: u16, at: (i32, i32)) -> (Window, i32) {
        /// The letters are not all as wide, but there is room to spare.
        const LETTER: i32 = 7;
        let width = 90.max(24 + LETTER * text.chars().count() as i32);
        let what = ("BUTTON", text, ws::TAB_STOP, id);
        (self.add(what, at, (Some(width), BUTTON_HEIGHT)), width)
    }

    /// Next to the field that has just been added.
    pub fn button_beside(&mut self, text: &str, id: u16) -> Window {
        let at = (VALUE + FIELD_WIDTH + 8, self.y - ROW + 4);
        self.button_at(text, id, at).0
    }

    /// One next to another.
    pub fn buttons(&mut self, all: &[(&str, u16)]) -> Vec<Window> {
        // Under a heading there is already room.
        let is_close = core::mem::take(&mut self.is_after_heading);
        let y = self.y + if is_close { 0 } else { BUTTON_GAP };
        let mut x = 0;
        let mut added = Vec::new();
        for &(text, id) in all {
            let (control, width) = self.button_at(text, id, (x, y));
            added.push(control);
            x += width + 8;
        }
        self.y = y + BUTTON_HEIGHT;
        added
    }

    pub fn button(&mut self, text: &str, id: u16) -> Window {
        self.buttons(&[(text, id)])[0]
    }
}

/// `SS_NOPREFIX`, `SS_CENTERIMAGE` and `SS_ENDELLIPSIS`.
const TEXT_STYLE: u32 = 0x80 | 0x200 | 0x4000;

/// What there is to do when the message that something has been chosen arrives.
#[derive(Clone, Copy, PartialEq)]
enum Waiting {
    Nothing,
    /// Set what has been chosen. Until then the page is not read again, because that would undo it:
    /// with an arrow held down, the notice of each change arrives after the next row.
    Choice,
    /// And also read the page again, which was left for later.
    ChoiceAndRefresh,
}

struct App {
    window: Window,
    tree: Tree,
    title: Window,
    page: Cell<Page>,
    content: RefCell<Option<Content>>,
    waiting: Cell<Waiting>,
    /// A slider is being dragged: the page cannot be changed under it.
    is_sliding: Cell<bool>,
    placed: RefCell<Vec<Placed>>,
    /// How much the page takes up, and how much of it has been left above.
    height: Cell<i32>,
    /// The lines that go after the first ones.
    more_lines: RefCell<Vec<i32>>,
    scroll: Cell<i32>,
    dpi: Cell<u32>,
    fonts: RefCell<Fonts>,
}

thread_local! {
    static APP: OnceCell<&'static App> = const { OnceCell::new() };
}

fn app() -> Option<&'static App> {
    APP.with(|app| app.get().copied())
}

impl App {
    fn scaled(&self, pixels: i32) -> i32 {
        pixels * self.dpi.get() as i32 / 96
    }

    fn show(&self, page: Page) {
        let is_first = self.page.get() != page || self.content.borrow().is_none();
        // The focus cannot stay on something that is going to disappear.
        self.tree.window.focus();
        self.page.set(page);
        self.tree.select(page.row());
        self.title.set_text(page.title());
        // What is being asked for stays. The others end before the new one starts.
        let before = match self.content.take() {
            Some(Content::Wifi(before)) if page == Page::Wifi => Some(before),
            _ => None,
        };
        self.tree.open_only(page.branch().row());
        self.is_sliding.set(false);
        for placed in self.placed.take() {
            placed.control.destroy();
        }
        let fonts = self.fonts.borrow();
        let mut builder = Builder {
            window: self.window,
            dpi: self.dpi.get(),
            fonts: &fonts,
            placed: Vec::new(),
            y: 0,
            is_after_heading: false,
        };
        let content = match page {
            Page::Clock => Content::Clock(clock::Clock::build(&mut builder)),
            Page::Region => Content::Region(region::Region::build(&mut builder)),
            Page::Numbers => Content::Formats(formats::Formats::numbers(&mut builder)),
            Page::Money => Content::Formats(formats::Formats::money(&mut builder)),
            Page::Network => Content::Network(cards::Page::build(&mut builder)),
            Page::Wifi => Content::Wifi(wireless::Page::build(&mut builder, before)),
            Page::Short => Content::Address(address::Page::build(&mut builder, false)),
            Page::Long => Content::Address(address::Page::build(&mut builder, true)),
            Page::Proxy => Content::Proxy(proxy::Page::build(&mut builder)),
            Page::Bluetooth => Content::Bluetooth(devices::Page::build(&mut builder)),
            Page::NewDevice => {
                Content::NewDevice(devices::NewDevice::build(&mut builder, is_first))
            }
            Page::Display => Content::Display(screen::Page::build(&mut builder)),
            Page::Night => Content::Night(screen::Night::build(&mut builder)),
            Page::Tint => Content::Tint(screen::Tint::build(&mut builder)),
            Page::Personal => Content::Custom(themes::Page::build(&mut builder)),
            Page::Background => Content::Custom(personal::Background::build(&mut builder)),
            Page::Colors => Content::Custom(personal::Colors::build(&mut builder)),
            Page::Desktop => Content::Custom(personal::Desktop::build(&mut builder)),
            Page::Start => Content::Custom(personal::Start::build(&mut builder)),
            Page::Pointer => Content::Custom(personal::Pointers::build(&mut builder)),
            Page::Taskbar => Content::Taskbar(bar::Page::build(&mut builder)),
            Page::Sound => Content::Sound(volume::Page::build(&mut builder)),
            Page::Programs => Content::Programs(volume::Programs::build(&mut builder)),
            Page::Keyboard => Content::Keyboard(typing::Page::build(&mut builder)),
            Page::Layouts => Content::Layouts(typing::Layouts::build(&mut builder)),
            Page::Aids => Content::Aids(typing::Aids::build(&mut builder)),
            Page::Mouse => Content::Mouse(mouse::Page::build(&mut builder)),
            Page::Languages => Content::Languages(languages::Page::build(&mut builder)),
            Page::System => Content::System(memory::Page::build(&mut builder)),
            Page::About => Content::About(about::About::build(&mut builder)),
        };
        self.height.set(TOP + builder.y + MARGIN);
        self.scroll.set(0);
        *self.placed.borrow_mut() = builder.placed;
        *self.content.borrow_mut() = Some(content);
        self.more_lines.take();
        self.place();
        self.adapt();
    }

    /// The top and the height of each control, with the lines there are now.
    fn tops(&self) -> Vec<(i32, i32)> {
        let more = self.more_lines.borrow();
        let mut more = more.iter();
        let mut below = 0;
        let placed = self.placed.borrow();
        let tops = placed.iter().map(|placed| {
            let y = placed.y + below;
            let own = match placed.is_lines {
                true => LINE * more.next().copied().unwrap_or_default(),
                false => 0,
            };
            below += own;
            (y, placed.height + own)
        });
        tops.collect()
    }

    /// Makes room for the lines there are now.
    fn adapt(&self) {
        let placed = self.placed.borrow();
        let lines = placed.iter().filter(|placed| placed.is_lines);
        let more = lines.map(|placed| placed.control.text().matches('\n').count() as i32);
        let more: Vec<i32> = more.collect();
        drop(placed);
        if *self.more_lines.borrow() != more {
            *self.more_lines.borrow_mut() = more;
            self.place();
            self.window.repaint();
        }
    }

    fn place(&self) {
        let more: i32 = self.more_lines.borrow().iter().sum();
        let height = self.scaled(self.height.get() + LINE * more);
        let page = self.window.client().bottom;
        let scroll = self.scroll.get().clamp(0, (height - page).max(0));
        self.scroll.set(scroll);
        self.window.set_scroll(height, page, scroll);
        // The bar may have appeared or gone away.
        let client = self.window.client();
        let left = self.scaled(TREE_WIDTH + 1 + MARGIN);
        let end = client.right - self.scaled(MARGIN);
        let tree_top = self.scaled(6);
        let tree_width = self.scaled(TREE_WIDTH);
        let tree = self.tree.window;
        tree.place(0, tree_top, tree_width, client.bottom - tree_top);
        let title_top = self.scaled(TITLE_TOP) - scroll;
        self.title
            .place(left, title_top, end - left, self.scaled(32));
        let top = self.scaled(TOP) - scroll;
        for (placed, (y, height)) in self.placed.borrow().iter().zip(self.tops()) {
            let x = left + self.scaled(placed.x);
            let width = placed.width.map_or(end - x, |width| self.scaled(width));
            let height = self.scaled(height);
            let y = top + self.scaled(y);
            placed.control.place(x, y, width, height);
        }
    }

    fn scroll_to(&self, position: i32) {
        let before = self.scroll.replace(position);
        self.place();
        // It may have been at the end already.
        if self.scroll.get() != before {
            self.window.repaint();
        }
    }

    /// What the bar has been asked for.
    fn scroll_by_bar(&self, how: u16) {
        let page = self.window.client().bottom;
        let now = self.scroll.get();
        self.scroll_to(match how {
            0 => now - self.scaled(ROW),
            1 => now + self.scaled(ROW),
            2 => now - page,
            3 => now + page,
            4 | 5 => self.window.dragged_scroll(),
            6 => 0,
            7 => i32::MAX / 2,
            _ => return,
        });
    }

    /// If the control that has the focus is not seen, moves the page until it is.
    fn show_focused(&self) {
        let focused = focused();
        let margin = self.scaled(MARGIN);
        let page = self.window.client().bottom;
        let found = {
            let placed = self.placed.borrow();
            let at = placed.iter().position(|placed| placed.control == focused);
            // The height of a list is that of when it is open.
            at.map(|at| self.tops()[at])
                .map(|(y, height)| (y, height.min(ROW)))
        };
        let Some((y, height)) = found else {
            return;
        };
        let top = self.scaled(TOP + y);
        let bottom = top + self.scaled(height);
        let scroll = self.scroll.get();
        if top - margin < scroll {
            self.scroll_to(top - margin);
        } else if bottom + margin > scroll + page {
            self.scroll_to(bottom + margin - page);
        }
    }

    /// Everything that depends on the scale of the screen, except the places.
    fn set_scale(&self, dpi: u32) {
        const GEAR: char = '\u{E713}';
        const ACCENT: u32 = 0x00_78D7;
        self.dpi.set(dpi);
        let fonts = Fonts::load(dpi);
        self.title.send(wm::SET_FONT, fonts.title, 0);
        self.tree.window.send(wm::SET_FONT, fonts.text, 0);
        for placed in self.placed.borrow().iter() {
            placed.control.send(wm::SET_FONT, fonts.text, 0);
        }
        // The old ones are deleted here, when nobody uses them.
        *self.fonts.borrow_mut() = fonts;
        self.tree.set_scale(
            self.scaled(TREE_ROW),
            self.scaled(16),
            is_plain() || is_dark(),
        );
        for (which, side) in [(0, 16), (1, 32)] {
            let icon = icon(GEAR, self.scaled(side), ACCENT);
            // The old one, if there was one, is lost when the program closes.
            self.window.send(wm::SET_ICON, which, icon as isize);
        }
    }

    fn command(&self, id: u16, notice: u16) {
        // Changing a control from here also gives notice, and then there is nothing to do.
        let Ok(content) = self.content.try_borrow() else {
            return;
        };
        let has_chosen = match &*content {
            Some(Content::Clock(clock)) => clock.command(self.window, id, notice),
            Some(Content::Region(region)) => region.command(self.window, id, notice),
            Some(Content::Formats(formats)) => formats.command(id, notice),
            Some(Content::Network(page)) => {
                page.command(self.window, id, notice);
                self.adapt();
                false
            }
            Some(Content::Address(page)) => {
                page.command(self.window, id, notice);
                false
            }
            Some(Content::Wifi(page)) => {
                // Later: this one is still in use.
                if page.command(self.window, id, notice) {
                    self.window.post(wm::SHOW_PAGE, Page::Wifi.row(), 0);
                }
                false
            }
            Some(Content::Proxy(page)) => {
                page.command(self.window, id, notice);
                false
            }
            Some(Content::Bluetooth(page)) => {
                // Later: this one is still in use.
                if let Some(next) = page.command(self.window, id, notice) {
                    self.window.post(wm::SHOW_PAGE, next.row(), 0);
                }
                false
            }
            Some(Content::NewDevice(page)) => {
                page.command(self.window, id, notice);
                false
            }
            Some(Content::Display(page)) => page.command(self.window, id, notice),
            Some(Content::Night(page)) => page.command(id, notice),
            Some(Content::Tint(page)) => page.command(self.window, id, notice),
            Some(Content::Sound(page)) => {
                page.command(self.window, id, notice);
                false
            }
            Some(Content::Programs(page)) => {
                page.command(id, notice);
                false
            }
            Some(Content::Keyboard(page)) => {
                page.command(self.window, id, notice);
                false
            }
            Some(Content::Layouts(page)) => page.command(self.window, id, notice),
            Some(Content::Taskbar(page)) => page.command(self.window, id, notice),
            Some(Content::Custom(page)) => page.command(self.window, id, notice),
            Some(Content::Languages(page)) => page.command(self.window, id, notice),
            Some(Content::Aids(page)) => {
                page.command(id, notice);
                false
            }
            Some(Content::Mouse(page)) => page.command(self.window, id, notice),
            Some(Content::System(page)) => {
                page.command(self.window, id, notice);
                false
            }
            Some(Content::About(about)) => {
                about.command(self.window, id);
                false
            }
            None => false,
        };
        if has_chosen && self.waiting.get() == Waiting::Nothing {
            self.waiting.set(Waiting::Choice);
            self.window.post(wm::CHOSEN, 0, 0);
        }
    }

    /// Another second has passed.
    fn tick(&self) {
        screen::check_trial();
        let mut is_outdated = false;
        let Ok(content) = self.content.try_borrow() else {
            return;
        };
        match &*content {
            Some(Content::Clock(clock)) => clock.show_time(),
            // Windows has many ways of saying that the network has changed. Looking is enough.
            Some(Content::Network(page)) => page.refresh(),
            Some(Content::Address(page)) => page.refresh(),
            Some(Content::Wifi(page)) => is_outdated = page.refresh(),
            // The devices are turned on and off when they like.
            Some(Content::Bluetooth(page)) => is_outdated = page.refresh(),
            Some(Content::NewDevice(page)) => is_outdated = page.refresh(),
            // Those of the screen are also changed by other programs and by the time of day.
            Some(Content::Display(page)) if !self.is_sliding.get() => is_outdated = page.refresh(),
            Some(Content::Night(page)) if !self.is_sliding.get() => page.refresh(),
            Some(Content::Tint(page)) if !self.is_sliding.get() => page.refresh(),
            // The volume is also changed by the taskbar, the keys and other programs.
            Some(Content::Sound(page)) if !self.is_sliding.get() => is_outdated = page.refresh(),
            Some(Content::Programs(page)) if !self.is_sliding.get() => {
                is_outdated = page.refresh();
            }
            // And the keyboard, by the taskbar and by the keys that change it.
            Some(Content::Keyboard(page)) if !self.is_sliding.get() => page.refresh(),
            Some(Content::Layouts(page)) => is_outdated = page.refresh(),
            Some(Content::System(page)) => page.refresh(),
            Some(Content::Languages(page)) => is_outdated = page.refresh(),
            Some(Content::Aids(page)) if !self.is_sliding.get() => page.refresh(),
            Some(Content::Mouse(page)) if !self.is_sliding.get() => is_outdated = page.refresh(),
            _ => {}
        }
        drop(content);
        if is_outdated {
            self.show(self.page.get());
        }
        self.adapt();
    }

    /// A slider has moved, or has just been released.
    fn slide(&self, how: u16, slider: Window) {
        const DRAGGING: u16 = 5;
        self.is_sliding.set(how == DRAGGING);
        let Ok(content) = self.content.try_borrow() else {
            return;
        };
        match &*content {
            Some(Content::Display(page)) => page.slide(slider),
            Some(Content::Night(page)) => page.slide(),
            Some(Content::Tint(page)) => page.slide(),
            Some(Content::Sound(page)) => page.slide(slider),
            Some(Content::Programs(page)) => page.slide(slider),
            Some(Content::Keyboard(page)) => page.slide(),
            Some(Content::Aids(page)) => page.slide(slider),
            Some(Content::Mouse(page)) => page.slide(slider),
            Some(Content::Custom(page)) => page.slide(),
            _ => {}
        }
    }

    /// What was being changed in the network has ended.
    fn network_done(&self) {
        let result = netsh::take_result();
        if let Ok(content) = self.content.try_borrow() {
            match &*content {
                Some(Content::Network(page)) => page.done(),
                Some(Content::Address(page)) => page.done(result.is_ok()),
                Some(Content::System(page)) => page.done(),
                _ => {}
            }
        }
        self.adapt();
        if let Err(problem) = result {
            let start = match self.page.get() {
                Page::System => "No se puede cambiar el archivo de paginación.",
                _ => "No se puede cambiar la red.",
            };
            self.window.error(&format!("{start}\r\n\r\n{problem}"));
        }
    }

    /// Something about Bluetooth has started, has ended or is being asked.
    fn bluetooth_changed(&self) {
        let result = bluetooth::take_result();
        let is_new = self.page.get() == Page::NewDevice;
        match &result {
            // It is with the others now.
            Some(Ok(bluetooth::Work::Pair)) if is_new => self.show(Page::Bluetooth),
            _ => self.tick(),
        }
        if let Some(Err(problem)) = result {
            self.window.error(&problem);
        }
    }

    /// Something about wifi has started or has ended.
    fn wifi_changed(&self) {
        let problem = wifi::take_problem();
        if self.page.get() == Page::Wifi {
            self.tick();
        }
        if let Some(problem) = problem {
            self.window.error(&problem);
        }
    }

    /// Something of the system has changed, here or in another program.
    fn refresh(&self) {
        if self.waiting.get() != Waiting::Nothing {
            self.waiting.set(Waiting::ChoiceAndRefresh);
            return;
        }
        // If the page is being built or changed, it is already reading it.
        let Ok(mut content) = self.content.try_borrow_mut() else {
            return;
        };
        match &mut *content {
            Some(Content::Clock(clock)) => clock.refresh(),
            Some(Content::Region(region)) => region.refresh(),
            Some(Content::Formats(formats)) => formats.refresh(),
            Some(Content::Proxy(page)) => page.refresh(),
            Some(Content::Taskbar(page)) => page.refresh(),
            // Not while it is being dragged: the slider would be moved under the pointer.
            Some(Content::Custom(page)) if !self.is_sliding.get() => page.refresh(),
            Some(Content::Custom(_)) => {}
            // The network, the screen, the sound, the keyboard and the mouse are looked at every second.
            Some(
                Content::Network(_)
                | Content::Wifi(_)
                | Content::Address(_)
                | Content::Bluetooth(_)
                | Content::NewDevice(_)
                | Content::Display(_)
                | Content::Night(_)
                | Content::Tint(_)
                | Content::Sound(_)
                | Content::Programs(_)
                | Content::Keyboard(_)
                | Content::Layouts(_)
                | Content::Aids(_)
                | Content::Mouse(_)
                | Content::Languages(_)
                | Content::System(_)
                | Content::About(_),
            )
            | None => {}
        }
    }

    /// Sets what has been chosen in the page.
    fn apply(&self) -> Result<(), String> {
        let Ok(mut content) = self.content.try_borrow_mut() else {
            return Ok(());
        };
        match &mut *content {
            Some(Content::Clock(clock)) => clock.apply(self.window),
            Some(Content::Region(region)) => region.apply(),
            Some(Content::Formats(formats)) => formats.apply(),
            Some(Content::Display(page)) => page.apply(),
            Some(Content::Mouse(page)) => {
                page.apply();
                Ok(())
            }
            Some(Content::Night(page)) => {
                page.apply();
                Ok(())
            }
            Some(Content::Tint(page)) => {
                page.apply();
                Ok(())
            }
            Some(Content::Layouts(page)) => page.apply(),
            Some(Content::Taskbar(page)) => page.apply(),
            Some(Content::Custom(page)) => page.apply(),
            Some(Content::Languages(page)) => page.apply(),
            // The others do it when their button is pressed.
            _ => Ok(()),
        }
    }
}

/// Black on white, and not a contrast theme.
fn is_plain() -> bool {
    system_color(color::WINDOW) == 0xFF_FFFF
}

/// The dark colors of windrost.
fn is_dark() -> bool {
    const DARK_WINDOW: u32 = 0x20_2020;
    system_color(color::WINDOW) == DARK_WINDOW
}

/// For when the focus moves with the keys.
pub fn show_focused() {
    if let Some(app) = app() {
        app.show_focused();
    }
}

/// Brings the window that was already open to the front.
pub fn show_in(open: Window, page: Option<Page>) {
    open.post(wm::SHOW_PAGE, page.map_or(usize::MAX, Page::row), 0);
    open.bring_to_front();
}

pub fn open(page: Page) -> bool {
    const SECOND: u32 = 1000;
    let Some(window) = Window::main(CLASS, TITLE, procedure) else {
        return false;
    };
    let dpi = window.dpi();
    let tree = Tree::new(window, id::TREE);
    for page in Page::shown() {
        tree.add(page.parent().map(Page::row), page.title(), page.icon());
    }
    let app: &'static App = Box::leak(Box::new(App {
        window,
        tree,
        title: window.control("STATIC", "", TEXT_STYLE, id::TEXT),
        page: Cell::new(page),
        content: RefCell::new(None),
        waiting: Cell::new(Waiting::Nothing),
        is_sliding: Cell::new(false),
        placed: RefCell::default(),
        height: Cell::new(0),
        more_lines: RefCell::default(),
        scroll: Cell::new(0),
        dpi: Cell::new(dpi),
        fonts: RefCell::new(Fonts::load(dpi)),
    }));
    APP.with(|own| _ = own.set(app));
    app.set_scale(dpi);
    let area = window.area();
    let (width, height) = (app.scaled(SIZE.0), app.scaled(SIZE.1));
    window.place(area.left, area.top, width, height);
    app.show(Page::shown()[page.row()]);
    window.show();
    app.tree.window.focus();
    window.start_timer(SECOND);
    true
}

unsafe extern "system" fn procedure(window: usize, message: u32, w: usize, l: isize) -> isize {
    // SAFETY: it is what has been received.
    let default = || unsafe { DefWindowProcW(window, message, w, l) };
    // While it is being created there is still nothing.
    let Some(app) = app() else {
        return default();
    };
    match message {
        wm::DESTROY => {
            screen::undo();
            quit();
        }
        wm::SIZE => app.place(),
        wm::ERASE => {
            let result = default();
            let client = app.window.client();
            let left = app.scaled(TREE_WIDTH);
            let line = Rect {
                left,
                right: left + 1,
                ..client
            };
            fill(w, line, system_color(color::LINE));
            return result;
        }
        wm::SIZE_LIMITS => {
            // SAFETY: it is a `MINMAXINFO`: five points, and the fourth is the smallest size.
            let smallest = unsafe { &mut *(l as *mut [i32; 10]) };
            smallest[6] = app.scaled(SMALLEST.0);
            smallest[7] = app.scaled(SMALLEST.1);
        }
        wm::NOTIFY => {
            // SAFETY: it starts with an `NMHDR`, and if it is that code it is the whole of it.
            unsafe {
                let notice = l as *const Notice;
                let header = l as *const Header;
                if (*header).window != app.tree.window.0 {
                    return default();
                }
                if (*header).code == Notice::DOUBLE_CLICK {
                    // The first click may have moved the rows: the second one is not for the one
                    // that is there now.
                    return 1;
                }
                // Whoever opens another branch goes to its page, which closes the rest. Later,
                // because the tree is not done with it yet.
                if (*header).code == Notice::EXPANDED && (*notice).is_open() {
                    let row = (*notice).row();
                    let is_shown = app.content.borrow().is_some();
                    if is_shown && row != app.page.get().branch().row() {
                        app.window.post(wm::SHOW_PAGE, row, 0);
                    }
                }
                if (*header).code == Notice::SELECTED {
                    // While it is being filled in, or when it is this program that selects it, it
                    // is the same one or there is still none.
                    let page = Page::shown().get((*notice).row()).copied();
                    let is_shown = app.content.borrow().is_some();
                    if let Some(page) = page.filter(|&page| is_shown && page != app.page.get()) {
                        app.show(page);
                    }
                }
            }
        }
        wm::SLIDE => app.slide(w as u16, Window(l as usize)),
        wm::VERTICAL_SCROLL => app.scroll_by_bar(w as u16),
        wm::WHEEL => {
            // 120 for each step, and three rows for each of them.
            let steps = i32::from((w >> 16) as u16 as i16);
            app.scroll_to(app.scroll.get() - steps * app.scaled(ROW) / 40);
        }
        wm::COLOR_STATIC => {
            const GRAY: u32 = 0x57_5757;
            const LIGHT_GRAY: u32 = 0xB4_B4B4;
            let is_label = Window(l as usize).id() == id::LABEL;
            let color = match is_label {
                true if is_plain() => GRAY,
                true if is_dark() => LIGHT_GRAY,
                _ => system_color(color::WINDOW_TEXT),
            };
            set_text_color(w, color);
            return system_brush(color::WINDOW) as isize;
        }
        wm::COMMAND => app.command(w as u16, (w >> 16) as u16),
        wm::TIMER => app.tick(),
        wm::TIME_CHANGE => app.refresh(),
        wm::SETTING_CHANGE => {
            app.refresh();
            return default();
        }
        wm::CHOSEN => {
            // With nothing borrowed: more messages arrive while it is open.
            let waiting = app.waiting.replace(Waiting::Nothing);
            let result = app.apply();
            if waiting == Waiting::ChoiceAndRefresh {
                app.refresh();
            }
            if let Err(problem) = result {
                app.window.error(&problem);
            }
            // A mode, a layout or a language that has just been set changes the whole page.
            let page = app.page.get();
            if matches!(page, Page::Display | Page::Layouts | Page::Languages) {
                app.tick();
            }
        }
        wm::NETWORK_DONE => app.network_done(),
        wm::BLUETOOTH => app.bluetooth_changed(),
        wm::WIFI => app.wifi_changed(),
        wm::SHOW_PAGE => {
            if let Some(&page) = Page::shown().get(w) {
                app.show(page);
            }
        }
        // The icons of the tree have the color of its text.
        wm::COLORS_CHANGED => {
            app.tree.set_scale(
                app.scaled(TREE_ROW),
                app.scaled(16),
                is_plain() || is_dark(),
            );
            app.window.repaint();
        }
        wm::DPI_CHANGED => {
            app.set_scale(w as u32 & 0xFFFF);
            // SAFETY: it is the place Windows proposes on the new screen.
            let area = unsafe { *(l as *const Rect) };
            let (width, height) = (area.right - area.left, area.bottom - area.top);
            app.window.place(area.left, area.top, width, height);
            app.place();
            app.window.repaint();
        }
        _ => return default(),
    }
    0
}
