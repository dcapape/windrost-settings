//! The window: the list of pages on the left and the chosen one on the right.

use crate::native::*;
use crate::{CLASS, Page, TITLE, about, clock, formats, region};
use std::cell::{Cell, OnceCell, RefCell};

/// The measures are for a screen at 100 %, and are multiplied by the scale of the one it is on.
const SIZE: (i32, i32) = (720, 440);
const SMALLEST: (i32, i32) = (520, 340);
const LIST_WIDTH: i32 = 180;
const LIST_ROW: i32 = 32;
const MARGIN: i32 = 20;
const LABEL_WIDTH: i32 = 150;
const ROW: i32 = 34;

mod id {
    pub const LIST: u16 = 100;
    /// The names of what is shown, which are written in gray.
    pub const LABEL: u16 = 101;
    pub const TEXT: u16 = 102;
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

/// What a page has inside.
pub enum Content {
    Clock(clock::Clock),
    Region(region::Region),
    Formats(formats::Formats),
    About(about::About),
}

/// A control and its place inside the page. Without a width, it reaches the margin.
struct Placed {
    control: Window,
    x: i32,
    y: i32,
    width: Option<i32>,
    height: i32,
}

/// Puts the controls of a page one below another.
pub struct Builder<'a> {
    window: Window,
    fonts: &'a Fonts,
    placed: Vec<Placed>,
    y: i32,
}

impl Builder<'_> {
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
        });
        control
    }

    fn label(&mut self, name: &str) {
        let what = ("STATIC", name, TEXT_STYLE, id::LABEL);
        self.add(what, (0, self.y), (Some(LABEL_WIDTH), ROW));
    }

    /// A name and what it is worth, which the page can change.
    pub fn row(&mut self, name: &str, value: &str) -> Window {
        self.label(name);
        let what = ("STATIC", value, TEXT_STYLE, id::TEXT);
        let control = self.add(what, (LABEL_WIDTH + 12, self.y), (None, ROW));
        self.y += ROW;
        control
    }

    /// A name and a drop-down list.
    pub fn choice(&mut self, name: &str, id: u16) -> Window {
        const DROP_DOWN_LIST: u32 = 3;
        /// Together with the list that opens.
        const HEIGHT: i32 = 300;
        self.label(name);
        let style = DROP_DOWN_LIST | ws::VSCROLL | ws::TAB_STOP;
        let at = (LABEL_WIDTH + 12, self.y + 5);
        let control = self.add(("COMBOBOX", "", style, id), at, (None, HEIGHT));
        self.y += ROW;
        control
    }

    /// A name and a box that is checked or not.
    pub fn check(&mut self, name: &str, id: u16) -> Window {
        const CHECK_BOX: u32 = 3;
        self.label(name);
        let what = ("BUTTON", "", CHECK_BOX | ws::TAB_STOP, id);
        let control = self.add(what, (LABEL_WIDTH + 12, self.y), (None, ROW));
        self.y += ROW;
        control
    }

    pub fn button(&mut self, text: &str, id: u16) -> Window {
        /// The letters are not all as wide, but there is room to spare.
        const LETTER: i32 = 7;
        let width = 90.max(24 + LETTER * text.chars().count() as i32);
        let what = ("BUTTON", text, ws::TAB_STOP, id);
        let control = self.add(what, (0, self.y + 12), (Some(width), 26));
        self.y += 12 + 26;
        control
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
    list: Window,
    title: Window,
    page: Cell<Page>,
    content: RefCell<Option<Content>>,
    waiting: Cell<Waiting>,
    placed: RefCell<Vec<Placed>>,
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
        const SET_SELECTED: u32 = 0x186;
        // The focus cannot stay on something that is going to disappear.
        self.list.focus();
        self.page.set(page);
        let index = Page::ALL.iter().position(|&other| other == page);
        self.list.send(SET_SELECTED, index.unwrap_or_default(), 0);
        self.title.set_text(page.title());
        self.content.take();
        for placed in self.placed.take() {
            placed.control.destroy();
        }
        let fonts = self.fonts.borrow();
        let mut builder = Builder {
            window: self.window,
            fonts: &fonts,
            placed: Vec::new(),
            y: 0,
        };
        let content = match page {
            Page::Clock => Content::Clock(clock::Clock::build(&mut builder)),
            Page::Region => Content::Region(region::Region::build(&mut builder)),
            Page::Numbers => Content::Formats(formats::Formats::numbers(&mut builder)),
            Page::Money => Content::Formats(formats::Formats::money(&mut builder)),
            Page::About => Content::About(about::About::build(&mut builder)),
        };
        *self.placed.borrow_mut() = builder.placed;
        *self.content.borrow_mut() = Some(content);
        self.place();
    }

    fn place(&self) {
        let client = self.window.client();
        let left = self.scaled(LIST_WIDTH + 1 + MARGIN);
        let end = client.right - self.scaled(MARGIN);
        let list_top = self.scaled(6);
        let list_width = self.scaled(LIST_WIDTH);
        self.list
            .place(0, list_top, list_width, client.bottom - list_top);
        self.title
            .place(left, self.scaled(14), end - left, self.scaled(32));
        let top = self.scaled(60);
        for placed in self.placed.borrow().iter() {
            let x = left + self.scaled(placed.x);
            let width = placed.width.map_or(end - x, |width| self.scaled(width));
            let height = self.scaled(placed.height);
            let y = top + self.scaled(placed.y);
            placed.control.place(x, y, width, height);
        }
    }

    /// Everything that depends on the scale of the screen, except the places.
    fn set_scale(&self, dpi: u32) {
        const SET_ROW_HEIGHT: u32 = 0x1A0;
        const GEAR: char = '\u{E713}';
        const ACCENT: u32 = 0x00_78D7;
        self.dpi.set(dpi);
        let fonts = Fonts::load(dpi);
        self.title.send(wm::SET_FONT, fonts.title, 0);
        self.list.send(wm::SET_FONT, fonts.text, 0);
        for placed in self.placed.borrow().iter() {
            placed.control.send(wm::SET_FONT, fonts.text, 0);
        }
        // The old ones are deleted here, when nobody uses them.
        *self.fonts.borrow_mut() = fonts;
        let row = self.scaled(LIST_ROW);
        self.list.send(SET_ROW_HEIGHT, 0, row as isize);
        for (which, side) in [(0, 16), (1, 32)] {
            let icon = icon(GEAR, self.scaled(side), ACCENT);
            // The old one, if there was one, is lost when the program closes.
            self.window.send(wm::SET_ICON, which, icon as isize);
        }
    }

    /// A row of the list of pages.
    fn draw_row(&self, draw: &Draw) {
        const SELECTED: u32 = 0x1;
        const FOCUS: u32 = 0x10;
        const HIDE_FOCUS: u32 = 0x200;
        const SELECTED_COLOR: u32 = 0xD9_D9D9;
        let Some(page) = Page::ALL.get(draw.item as usize) else {
            return;
        };
        let window_color = system_color(color::WINDOW);
        let text_color = system_color(color::WINDOW_TEXT);
        let (background, text) = match draw.state & SELECTED != 0 {
            false => (window_color, text_color),
            true if is_plain() => (SELECTED_COLOR, text_color),
            // Whoever uses a contrast theme needs its colors.
            true => (
                system_color(color::HIGHLIGHT),
                system_color(color::HIGHLIGHT_TEXT),
            ),
        };
        fill(draw.context, draw.area, background);
        set_text_color(draw.context, text);
        let fonts = self.fonts.borrow();
        let icon = Rect {
            left: draw.area.left + self.scaled(12),
            right: draw.area.left + self.scaled(12 + 18),
            ..draw.area
        };
        let drawing = page.icon().to_string();
        draw_text(draw.context, fonts.icons, &drawing, icon, true);
        let title = Rect {
            left: icon.right + self.scaled(10),
            ..draw.area
        };
        draw_text(draw.context, fonts.text, page.title(), title, false);
        if draw.state & FOCUS != 0 && draw.state & HIDE_FOCUS == 0 {
            draw_focus(draw.context, draw.area);
        }
    }

    fn command(&self, id: u16, notice: u16) {
        const SELECTION_CHANGED: u16 = 1;
        const GET_SELECTED: u32 = 0x188;
        if id == id::LIST {
            let index = self.list.send(GET_SELECTED, 0, 0) as usize;
            let page = Page::ALL.get(index).copied();
            if let Some(page) = page.filter(|&page| page != self.page.get())
                && notice == SELECTION_CHANGED
            {
                self.show(page);
            }
            return;
        }
        // Changing a control from here also gives notice, and then there is nothing to do.
        let Ok(content) = self.content.try_borrow() else {
            return;
        };
        let has_chosen = match &*content {
            Some(Content::Clock(clock)) => clock.command(self.window, id, notice),
            Some(Content::Region(region)) => region.command(self.window, id, notice),
            Some(Content::Formats(formats)) => formats.command(id, notice),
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
        if let Ok(content) = self.content.try_borrow()
            && let Some(Content::Clock(clock)) = &*content
        {
            clock.show_time();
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
            Some(Content::About(_)) | None => {}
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
            Some(Content::About(_)) | None => Ok(()),
        }
    }
}

/// Black on white, and not a contrast theme.
fn is_plain() -> bool {
    system_color(color::WINDOW) == 0xFF_FFFF
}

/// Brings the window that was already open to the front.
pub fn show_in(open: Window, page: Option<Page>) {
    let index = Page::ALL.iter().position(|&other| Some(other) == page);
    open.post(wm::SHOW_PAGE, index.unwrap_or(usize::MAX), 0);
    open.bring_to_front();
}

pub fn open(page: Page) -> bool {
    /// `LBS_NOTIFY`, `LBS_OWNERDRAWFIXED`, `LBS_HASSTRINGS` and `LBS_NOINTEGRALHEIGHT`.
    const LIST_STYLE: u32 = 0x1 | 0x10 | 0x40 | 0x100;
    const ADD_ROW: u32 = 0x180;
    const SECOND: u32 = 1000;
    let Some(window) = Window::main(CLASS, TITLE, procedure) else {
        return false;
    };
    let dpi = window.dpi();
    let list = window.control("LISTBOX", "", LIST_STYLE | ws::TAB_STOP, id::LIST);
    for page in Page::ALL {
        list.send_text(ADD_ROW, page.title());
    }
    let app: &'static App = Box::leak(Box::new(App {
        window,
        list,
        title: window.control("STATIC", "", TEXT_STYLE, id::TEXT),
        page: Cell::new(page),
        content: RefCell::new(None),
        waiting: Cell::new(Waiting::Nothing),
        placed: RefCell::default(),
        dpi: Cell::new(dpi),
        fonts: RefCell::new(Fonts::load(dpi)),
    }));
    APP.with(|own| _ = own.set(app));
    app.set_scale(dpi);
    let area = window.area();
    let (width, height) = (app.scaled(SIZE.0), app.scaled(SIZE.1));
    window.place(area.left, area.top, width, height);
    app.show(page);
    window.show();
    list.focus();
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
        wm::DESTROY => quit(),
        wm::SIZE => app.place(),
        wm::ERASE => {
            let result = default();
            let client = app.window.client();
            let left = app.scaled(LIST_WIDTH);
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
        wm::DRAW_ITEM => {
            // SAFETY: it is a `DRAWITEMSTRUCT`, which lasts for the whole message.
            app.draw_row(unsafe { &*(l as *const Draw) });
            return 1;
        }
        wm::COLOR_STATIC => {
            const GRAY: u32 = 0x57_5757;
            let is_label = Window(l as usize).id() == id::LABEL;
            let color = match is_label && is_plain() {
                true => GRAY,
                false => system_color(color::WINDOW_TEXT),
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
        }
        wm::SHOW_PAGE => {
            if let Some(&page) = Page::ALL.get(w) {
                app.show(page);
            }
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
