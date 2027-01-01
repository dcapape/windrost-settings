//! The window: the tree of pages on the left and the chosen one on the right.

use crate::drawing::{self, Draw, Usage};
use crate::grid::{self, Grid, Size, Told};
use crate::native::*;
use crate::shape::{Colors, Switch, rounded};
use crate::tree::{Header, Notice, Tree};
use crate::{
    CLASS, Page, TITLE, about, address, apps, bar, bluetooth, cards, clock, devices, formats,
    languages, memory, mouse, netsh, personal, proxy, region, screen, search, themes, typing,
    volume, wifi, wireless,
};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

/// The measures are for a screen at 100 %, and are multiplied by the scale of the one it is on.
const SIZE: (i32, i32) = (800, 620);
const SMALLEST: (i32, i32) = (540, 340);
const TREE_WIDTH: i32 = 190;
/// Below the box to search.
const TREE_TOP: i32 = 44;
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
/// Of the narrowest one.
const BUTTON_WIDTH: i32 = 90;
const BUTTON_GAP: i32 = 12;

mod id {
    pub const SEARCH: u16 = 99;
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

    /// Whether other controls are needed for what there is now.
    fn is_outdated(&self) -> bool {
        false
    }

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
    Apps(apps::Page),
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
    kind: Placing,
}

/// What is special about a control. Those that grow or are hidden move what is below.
enum Placing {
    Normal,
    /// It is as tall as the lines it has.
    Lines,
    /// As its rows, which depend on the width.
    Grid(Rc<Grid>),
    /// A check box that is drawn as a switch.
    Switch,
    /// The name of the control that comes next. Without it, its row is not there.
    Label,
    /// An explanation, which can also not be there.
    Note,
    /// In the font of the titles.
    Large,
    Drawing,
}

/// A group of controls with a background, from where it starts to where it ends.
#[derive(Clone, Copy)]
struct Card {
    top: i32,
    bottom: i32,
}

impl Card {
    /// What there is between its edge and what it has.
    const TOP: i32 = 6;
    const BOTTOM: i32 = 8;
    const SIDE: i32 = 12;
    /// Between one and the next.
    const GAP: i32 = 8;
    const RADIUS: i32 = 6;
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
    /// Where the last explanation ends.
    note_end: Option<i32>,
    cards: Vec<Card>,
    /// Where the current one starts.
    card: Option<i32>,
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
        self.card.get_or_insert(self.y);
        self.placed.push(Placed {
            control,
            x,
            y,
            width,
            height,
            kind: Placing::Normal,
        });
        control
    }

    fn end_card(&mut self) {
        if let Some(top) = self.card.take() {
            let bottom = self.y;
            self.cards.push(Card { top, bottom });
        }
    }

    /// What comes next goes in another card.
    pub fn separate(&mut self) {
        if self.card.is_some() {
            self.end_card();
            self.y += Card::BOTTOM + Card::GAP + Card::TOP;
        }
    }

    fn label(&mut self, name: &str) {
        self.is_after_heading = false;
        let what = ("STATIC", name, TEXT_STYLE, id::LABEL);
        self.add(what, (0, self.y), (Some(LABEL_WIDTH), ROW));
        self.is(Placing::Label);
    }

    /// Says what is special about the control that has just been added.
    fn is(&mut self, kind: Placing) {
        if let Some(placed) = self.placed.last_mut() {
            placed.kind = kind;
        }
    }

    /// Something that is only to be looked at.
    pub fn drawing(&mut self, x: i32, width: Option<i32>, height: i32, draw: Draw) -> Window {
        self.card.get_or_insert(self.y);
        let control = drawing::new(self.window, draw);
        self.placed.push(Placed {
            control,
            x,
            y: self.y,
            width,
            height,
            kind: Placing::Drawing,
        });
        self.y += height;
        control
    }

    /// A name, a text and a bar below it with how much of that is used.
    pub fn usage(&mut self, name: &str) -> Usage {
        const HEIGHT: i32 = 6;
        let text = self.row(name, "");
        if let Some(placed) = self.placed.last_mut() {
            // Shorter on both sides, so as not to cover the bar.
            placed.y += 6;
            placed.height -= 12;
        }
        let share = Rc::new(Cell::new(0));
        self.y -= 5;
        let bar = self.drawing(VALUE, None, HEIGHT, drawing::bar(share.clone()));
        self.y += 9;
        Usage { text, bar, share }
    }

    /// How what is chosen below is written, in a card of its own.
    pub fn example(&mut self) -> Window {
        const NAME: i32 = 24;
        let what = ("STATIC", "Ejemplo", TEXT_STYLE, id::LABEL);
        self.add(what, (0, self.y), (None, NAME));
        self.y += NAME;
        let what = ("STATIC", "", TEXT_STYLE, id::TEXT);
        let control = self.add(what, (0, self.y), (None, ROW));
        control.send(wm::SET_FONT, self.fonts.title, 0);
        self.is(Placing::Large);
        self.y += ROW;
        self.separate();
        control
    }

    /// Why there is nothing in the page, or in what is left of it.
    pub fn empty(&mut self, icon: char, title: &str, text: &str) {
        const ICON: i32 = 40;
        const CENTERED: u32 = 0x1;
        const LINE: i32 = 22;
        self.separate();
        // The card starts before the room above the icon.
        self.card.get_or_insert(self.y);
        self.y += 14;
        self.drawing(0, None, ICON, drawing::icon(icon));
        self.y += 10;
        for (text, id) in [(title, id::TEXT), (text, id::LABEL)] {
            let what = ("STATIC", text, TEXT_STYLE | CENTERED, id);
            self.add(what, (0, self.y), (None, LINE));
            self.y += LINE;
        }
        self.y += 12;
    }

    /// A name and what it is worth, which the page can change.
    pub fn row(&mut self, name: &str, value: &str) -> Window {
        self.label(name);
        let what = ("STATIC", value, TEXT_STYLE, id::TEXT);
        let control = self.add(what, (VALUE, self.y), (None, ROW));
        self.y += ROW;
        control
    }

    /// The same with a button next to it. It gives the control of the value, not that of the button.
    pub fn row_with_button(&mut self, name: &str, value: &str, text: &str, id: u16) -> Window {
        self.label(name);
        let what = ("STATIC", value, TEXT_STYLE, id::TEXT);
        let value = self.add(what, (VALUE, self.y), (Some(FIELD_WIDTH), ROW));
        self.y += ROW;
        self.button_beside(text, id);
        value
    }

    /// The same with several, against the margin, from right to left.
    pub fn row_with_buttons(
        &mut self,
        name: &str,
        value: &str,
        buttons: &[(&str, u16)],
    ) -> (Window, Vec<Window>) {
        /// What there is for the value: the longest one is «Desconectando…».
        const WIDTH: i32 = 110;
        self.row_and_buttons((name, value), buttons, (WIDTH, BUTTON_WIDTH))
    }

    /// The same for the rows of a list that can be put in order: with more room for the value, and
    /// less for the buttons.
    pub fn row_of_list(&mut self, name: &str, value: &str, buttons: &[(&str, u16)]) -> Vec<Window> {
        self.row_and_buttons((name, value), buttons, (170, 64)).1
    }

    fn row_and_buttons(
        &mut self,
        (name, value): (&str, &str),
        buttons: &[(&str, u16)],
        (room, smallest): (i32, i32),
    ) -> (Window, Vec<Window>) {
        self.label(name);
        let what = ("STATIC", value, TEXT_STYLE, id::TEXT);
        let value = self.add(what, (VALUE, self.y), (Some(room), ROW));
        let mut x = VALUE + room + 8;
        let mut added = Vec::new();
        for &(text, id) in buttons {
            let (button, width) = self.button_at(text, id, (x, self.y + 4), smallest);
            added.push(button);
            x += width + 8;
        }
        self.y += ROW;
        (value, added)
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

    /// The same with a button next to it.
    pub fn choice_with_button(&mut self, name: &str, id: u16, button: (&str, u16)) -> Window {
        let control = self.choice(name, id);
        if let Some(placed) = self.placed.last_mut() {
            placed.width = Some(FIELD_WIDTH);
        }
        self.button_beside(button.0, button.1);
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

    /// The same for what is applied as soon as it changes: it is seen as a switch, with `text` next to
    /// it.
    pub fn switch(&mut self, name: &str, id: u16, text: &str) -> Window {
        let control = self.check(name, id);
        control.set_text(text);
        if let Some(placed) = self.placed.last_mut() {
            // As tall as what is drawn, so as not to cover an explanation that goes below.
            const HEIGHT: i32 = 24;
            placed.y += (ROW - HEIGHT) / 2;
            placed.height = HEIGHT;
            placed.kind = Placing::Switch;
        }
        control
    }

    /// A grid of tiles to choose one, as wide as the page.
    pub fn grid(&mut self, id: u16, size: Size) -> Rc<Grid> {
        const BELOW: i32 = 4;
        let grid = Rc::new(Grid::new(self.window, id, size, self.dpi));
        grid.window.send(wm::SET_FONT, self.fonts.text, 0);
        self.card.get_or_insert(self.y);
        self.placed.push(Placed {
            control: grid.window,
            x: 0,
            y: self.y,
            width: None,
            height: 0,
            kind: Placing::Grid(grid.clone()),
        });
        self.y += BELOW;
        grid
    }

    /// What the option that has just been added does, below it.
    pub fn hint(&mut self, text: &str) {
        const HEIGHT: i32 = 18;
        let what = ("STATIC", text, TEXT_STYLE, id::LABEL);
        self.add(what, (VALUE, self.y - 5), (None, HEIGHT));
        self.y += HEIGHT - 4;
    }

    /// A name and several lines, as many as its text has.
    pub fn lines(&mut self, name: &str) -> Window {
        /// `SS_NOPREFIX`: the others are only for one line.
        const STYLE: u32 = 0x80;
        self.label(name);
        // The first one is at the height of the name.
        let at = (VALUE, self.y + (ROW - LINE) / 2);
        let control = self.add(("STATIC", "", STYLE, id::TEXT), at, (None, LINE));
        self.is(Placing::Lines);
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
        self.explanation(text);
    }

    /// The same, for when the page may hide it.
    pub fn explanation(&mut self, text: &str) -> Window {
        const HEIGHT: i32 = 20;
        // Several in a row are read as one paragraph.
        if self.note_end == Some(self.y) {
            self.y -= ROW - HEIGHT;
        }
        let at = (0, self.y + (ROW - HEIGHT) / 2);
        let what = ("STATIC", text, TEXT_STYLE, id::LABEL);
        let control = self.add(what, at, (None, HEIGHT));
        self.is(Placing::Note);
        self.y += ROW;
        self.note_end = Some(self.y);
        control
    }

    /// The name of what comes next.
    pub fn heading(&mut self, text: &str) {
        const BEFORE: i32 = 16;
        self.end_card();
        let what = ("STATIC", text, TEXT_STYLE, id::TEXT);
        // It ends before the edge of the card, so as not to cover it.
        let height = ROW - Card::TOP - 2;
        self.add(what, (0, self.y + BEFORE), (None, height));
        // It is outside of the card of what it names.
        self.card = None;
        self.y += BEFORE + ROW;
        self.is_after_heading = true;
    }

    fn button_at(&mut self, text: &str, id: u16, at: (i32, i32), smallest: i32) -> (Window, i32) {
        /// The letters are not all as wide, but there is room to spare.
        const LETTER: i32 = 7;
        let width = smallest.max(24 + LETTER * text.chars().count() as i32);
        let what = ("BUTTON", text, ws::TAB_STOP, id);
        (self.add(what, at, (Some(width), BUTTON_HEIGHT)), width)
    }

    /// Next to the field that has just been added.
    pub fn button_beside(&mut self, text: &str, id: u16) -> Window {
        let at = (VALUE + FIELD_WIDTH + 8, self.y - ROW + 4);
        self.button_at(text, id, at, BUTTON_WIDTH).0
    }

    /// One next to another.
    pub fn buttons(&mut self, all: &[(&str, u16)]) -> Vec<Window> {
        // Under a heading there is already room.
        let is_close = core::mem::take(&mut self.is_after_heading);
        let y = self.y + if is_close { 0 } else { BUTTON_GAP };
        let mut x = 0;
        let mut added = Vec::new();
        for &(text, id) in all {
            let (control, width) = self.button_at(text, id, (x, y), BUTTON_WIDTH);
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
    /// The box to search, above the tree.
    search: Window,
    tree: Tree,
    title: Window,
    page: Cell<Page>,
    has_radio: Cell<bool>,
    content: RefCell<Option<Content>>,
    waiting: Cell<Waiting>,
    /// A slider is being dragged: the page cannot be changed under it.
    is_sliding: Cell<bool>,
    placed: RefCell<Vec<Placed>>,
    /// The control that had the focus when another window took it.
    focused: Cell<Window>,
    /// How much the page takes up, and how much of it has been left above.
    height: Cell<i32>,
    /// How much more, or less, each control takes up now.
    more: RefCell<Vec<i32>>,
    cards: RefCell<Vec<Card>>,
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
        self.focused.set(self.tree.window);
        self.page.set(page);
        if !self.tree.has(page.row()) && self.is_searching() {
            // What is written does not find it.
            self.search.set_text("");
        }
        self.tree.select(page.row());
        self.title.set_text(page.title());
        // What is being asked for stays. The others end before the new one starts.
        let before = match self.content.take() {
            Some(Content::Wifi(before)) if page == Page::Wifi => Some(before),
            _ => None,
        };
        if self.is_searching() {
            // There, the rows are not inside others.
        } else {
            self.tree.open_only(page.branch().row());
        }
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
            note_end: None,
            cards: Vec::new(),
            card: None,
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
            Page::Apps => Content::Apps(apps::Page::build(&mut builder)),
            Page::System => Content::System(memory::Page::build(&mut builder)),
            Page::About => Content::About(about::About::build(&mut builder)),
        };
        builder.end_card();
        self.height.set(TOP + builder.y + MARGIN);
        *self.cards.borrow_mut() = builder.cards;
        self.scroll.set(0);
        *self.placed.borrow_mut() = builder.placed;
        *self.content.borrow_mut() = Some(content);
        self.more.take();
        self.set_back();
        self.place();
        self.adapt();
        self.window.repaint();
    }

    /// The same page again, with what it needs now. The keyboard stays where it was.
    fn rebuild(&self) {
        let before = focused();
        let is_placed = |control: Window| {
            let placed = self.placed.borrow();
            placed.iter().any(|placed| placed.control == control)
        };
        let id = is_placed(before).then(|| before.id());
        self.show(self.page.get());
        let Some(id) = id else {
            before.focus();
            return;
        };
        let placed = self.placed.borrow();
        let same = placed.iter().map(|placed| placed.control);
        let same = same
            .into_iter()
            .find(|control| control.id() == id && control.is_enabled());
        drop(placed);
        if let Some(same) = same {
            same.focus();
        }
    }

    /// If the page has changed so much that it needs other controls, it is built again. If not, it is
    /// left as tall as what it has.
    fn renew(&self) {
        let is_outdated = match self.content.try_borrow() {
            Ok(content) => match &*content {
                Some(Content::Custom(page)) => page.is_outdated(),
                _ => false,
            },
            Err(_) => return,
        };
        if is_outdated {
            self.rebuild();
        } else {
            self.adapt();
        }
    }

    fn is_searching(&self) -> bool {
        !self.search.text().trim().is_empty()
    }

    /// Leaves in the tree the pages that have what is written.
    fn filter(&self) {
        let pages = &self.pages();
        let text = self.search.text();
        if self.is_searching() {
            let found = search::find(pages, &text);
            let rows = found.iter().map(|page| (page.row(), None, page.title()));
            self.tree.fill(rows);
        } else {
            self.fill_tree();
            self.tree.open_only(self.page.get().branch().row());
        }
        self.tree.select(self.page.get().row());
    }

    /// Those of the tree. Without a radio there is nothing to add, so that one is not offered.
    fn pages(&self) -> Vec<Page> {
        let is_there = |page: &Page| *page != Page::NewDevice || self.has_radio.get();
        Page::shown().iter().copied().filter(is_there).collect()
    }

    /// The radio may be plugged in or taken out at any time.
    fn look_for_radio(&self) {
        let has_radio = bluetooth::power() != bluetooth::Power::Missing;
        if self.has_radio.replace(has_radio) != has_radio {
            self.filter();
        }
    }

    fn fill_tree(&self) {
        let pages = self.pages();
        let rows = pages
            .iter()
            .map(|page| (page.row(), page.parent().map(Page::row), page.title()));
        self.tree.fill(rows);
    }

    /// A key, or a turn of the wheel, before the control it is for.
    fn is_handled(&self, control: Window, message: u32, w: usize) -> bool {
        const KEY_DOWN: u32 = 0x100;
        const RETURN: usize = 0x0D;
        const ESCAPE: usize = 0x1B;
        const DOWN: usize = 0x28;
        const F: usize = 0x46;
        const SELECT_ALL: u32 = 0xB1;
        let grid = self.grid(control);
        match (message, w) {
            // The grids are whole: what moves is the page.
            (wm::WHEEL, _) if grid.is_some() => _ = self.window.send(message, w, 0),
            (KEY_DOWN, RETURN) if grid.as_ref().is_some_and(|grid| grid.is_on_other()) => {
                self.window.post(wm::OTHER, control.id().into(), 0);
            }
            (KEY_DOWN, F) if has_control_key() => {
                self.search.focus();
                self.search.send(SELECT_ALL, 0, -1);
            }
            (KEY_DOWN, RETURN) if control == self.search && self.is_searching() => {
                let found = search::find(&self.pages(), &self.search.text());
                if let Some(&page) = found.first() {
                    self.show(page);
                }
            }
            (KEY_DOWN, DOWN) if control == self.search => self.tree.window.focus(),
            (KEY_DOWN, ESCAPE) if control == self.search => self.search.set_text(""),
            _ => return false,
        }
        true
    }

    /// The grid of the page that is that control.
    fn grid(&self, control: Window) -> Option<Rc<Grid>> {
        let placed = self.placed.try_borrow().ok()?;
        placed.iter().find_map(|placed| match &placed.kind {
            Placing::Grid(grid) if grid.window == control => Some(grid.clone()),
            _ => None,
        })
    }

    /// Gives the grids the color of the card they are in.
    fn set_back(&self) {
        for placed in self.placed.borrow().iter() {
            if let Placing::Grid(grid) = &placed.kind {
                grid.set_back(card_color());
            }
        }
    }

    /// The place of a card in the window.
    fn area_of(&self, card: Card, right: i32) -> Rect {
        // What has grown above it, and inside.
        let more = self.more.borrow();
        let placed = self.placed.borrow();
        let before = |y: i32| -> i32 {
            let above = placed.iter().zip(&*more).filter(|(placed, _)| placed.y < y);
            above.map(|(_, more)| *more).sum()
        };
        let top = self.scaled(TOP) - self.scroll.get();
        Rect {
            left: self.scaled(TREE_WIDTH + 1 + MARGIN - Card::SIDE),
            top: top + self.scaled(card.top - Card::TOP) + before(card.top),
            right: right - self.scaled(MARGIN - Card::SIDE),
            bottom: top + self.scaled(card.bottom + Card::BOTTOM) + before(card.bottom),
        }
    }

    fn draw_cards(&self, context: usize) {
        let color = card_color();
        let back = system_color(color::WINDOW);
        let line = match (is_plain(), is_dark()) {
            (true, _) => 0xE5_E5E5,
            (_, true) => 0x38_3838,
            // Without a color of its own, the line is what is seen.
            _ => system_color(color::WINDOW_TEXT),
        };
        let colors = Colors {
            inside: color,
            line,
            behind: back,
        };
        let right = self.window.client().right;
        for &card in self.cards.borrow().iter() {
            let area = self.area_of(card, right);
            let thickness = self.scaled(1).max(1);
            rounded(context, area, self.scaled(Card::RADIUS), thickness, colors);
        }
    }

    /// Whether a control is in a card, and so has its color.
    fn is_in_card(&self, control: Window) -> bool {
        let Ok(placed) = self.placed.try_borrow() else {
            return false;
        };
        let y = placed.iter().find(|placed| placed.control == control);
        let y = y.map(|placed| placed.y);
        let cards = self.cards.borrow();
        y.is_some_and(|y| {
            let mut cards = cards.iter();
            cards.any(|card| (card.top..card.bottom).contains(&y))
        })
    }

    /// Draws a check box as a switch, if it is one of those.
    fn draw_switch(&self, notice: *const Header) -> Option<isize> {
        /// `NMCUSTOMDRAW`.
        #[repr(C)]
        struct Drawing {
            header: Header,
            stage: u32,
            context: usize,
            area: Rect,
            item: usize,
            state: u32,
        }
        const CUSTOM_DRAW: i32 = -12;
        const BEFORE: u32 = 1;
        const DISABLED: u32 = 0x4;
        const FOCUS: u32 = 0x10;
        const SKIP: isize = 4;
        // SAFETY: with that code, it is the whole of it.
        let drawing = unsafe {
            if (*notice).code != CUSTOM_DRAW {
                return None;
            }
            &*notice.cast::<Drawing>()
        };
        let control = Window(drawing.header.window);
        let placed = self.placed.try_borrow().ok()?;
        let is_this = |placed: &Placed| placed.control == control;
        let found = placed.iter().find(|placed| is_this(placed))?;
        if !matches!(found.kind, Placing::Switch) {
            return None;
        }
        if drawing.stage != BEFORE {
            return Some(0);
        }
        let area = control.client();
        let switch = |context| Switch {
            context,
            control,
            area,
            font: self.fonts.borrow().text,
            dpi: self.dpi.get(),
            behind: card_color(),
            is_enabled: drawing.state & DISABLED == 0,
            has_focus: drawing.state & FOCUS != 0,
        };
        draw_at_once(drawing.context, area, |context| switch(context).draw());
        Some(SKIP)
    }

    /// The top and the height of each control in pixels, with what they take up now.
    fn tops(&self) -> Vec<(i32, i32)> {
        let more = self.more.borrow();
        let mut below = 0;
        let placed = self.placed.borrow();
        let tops = placed.iter().zip(&*more).map(|(placed, own)| {
            let y = self.scaled(placed.y) + below;
            below += own;
            // What is hidden has no height, and it does not matter.
            (y, self.scaled(placed.height) + own.max(&0))
        });
        tops.collect()
    }

    /// Where the controls of the page start and end, from left to right.
    fn sides(&self) -> (i32, i32) {
        let left = self.scaled(TREE_WIDTH + 1 + MARGIN);
        (left, self.window.client().right - self.scaled(MARGIN))
    }

    /// How much more, or less, each control takes up now.
    fn measure(&self) -> Vec<i32> {
        let (left, end) = self.sides();
        let placed = self.placed.borrow();
        let more = placed.iter().enumerate().map(|(at, one)| match &one.kind {
            Placing::Lines => {
                let lines = one.control.text().matches('\n').count();
                self.scaled(LINE * lines as i32)
            }
            Placing::Grid(grid) => grid.height(end - left),
            Placing::Label | Placing::Note if !is_there(&placed, at) => -self.scaled(ROW),
            _ => 0,
        });
        more.collect()
    }

    /// Makes room for what there is now.
    fn adapt(&self) {
        if *self.more.borrow() != self.measure() {
            self.place();
            self.window.repaint();
        }
    }

    fn place(&self) {
        // The bar may appear or go away, and then there is another width.
        for _ in 0..2 {
            let width = self.window.client().right;
            let more = self.measure();
            let height = self.scaled(self.height.get()) + more.iter().sum::<i32>();
            *self.more.borrow_mut() = more;
            let page = self.window.client().bottom;
            let scroll = self.scroll.get().clamp(0, (height - page).max(0));
            self.scroll.set(scroll);
            self.window.set_scroll(height, page, scroll);
            if self.window.client().right == width {
                break;
            }
        }
        let scroll = self.scroll.get();
        let client = self.window.client();
        let (left, end) = self.sides();
        let tree_top = self.scaled(TREE_TOP);
        let tree_width = self.scaled(TREE_WIDTH);
        self.search.place(
            self.scaled(8),
            self.scaled(10),
            tree_width - self.scaled(16),
            self.scaled(24),
        );
        let tree = self.tree.window;
        tree.place(0, tree_top, tree_width, client.bottom - tree_top);
        let title_top = self.scaled(TITLE_TOP) - scroll;
        self.title
            .place(left, title_top, end - left, self.scaled(32));
        let top = self.scaled(TOP) - scroll;
        let all = self.placed.borrow();
        for ((at, placed), (y, height)) in all.iter().enumerate().zip(self.tops()) {
            if matches!(placed.kind, Placing::Label) {
                placed.control.set_visible(is_there(&all, at));
            }
            let x = left + self.scaled(placed.x);
            let width = placed.width.map_or(end - x, |width| self.scaled(width));
            placed.control.place(x, top + y, width, height);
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
            at.map(|at| {
                let (y, height) = self.tops()[at];
                match &placed[at].kind {
                    Placing::Grid(grid) => {
                        let (top, bottom) = grid.focused_row();
                        (y + top, bottom - top)
                    }
                    _ => (y, height.min(self.scaled(ROW))),
                }
            })
        };
        let Some((y, height)) = found else {
            return;
        };
        let top = self.scaled(TOP) + y;
        let bottom = top + height;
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
        self.search.send(wm::SET_FONT, fonts.text, 0);
        for placed in self.placed.borrow().iter() {
            let font = match placed.kind {
                Placing::Large => fonts.title,
                _ => fonts.text,
            };
            placed.control.send(wm::SET_FONT, font, 0);
            if let Placing::Grid(grid) = &placed.kind {
                grid.set_scale(dpi);
            }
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
            Some(Content::Apps(page)) => {
                page.command(self.window, id, notice);
                false
            }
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
        let is_custom = matches!(&*content, Some(Content::Custom(_)));
        drop(content);
        if is_custom {
            self.renew();
        } else {
            self.adapt();
        }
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
            // An uninstaller ends when it ends, and then the list is another one.
            Some(Content::Apps(page)) => is_outdated = page.refresh(),
            Some(Content::Aids(page)) if !self.is_sliding.get() => page.refresh(),
            Some(Content::Mouse(page)) if !self.is_sliding.get() => is_outdated = page.refresh(),
            _ => {}
        }
        drop(content);
        match self.page.get() {
            page if page.branch() == Page::Bluetooth => self.look_for_radio(),
            _ => {}
        }
        match (is_outdated, self.page.get()) {
            // The buttons that put them in order can be pressed several times.
            (true, Page::Languages | Page::Layouts | Page::Apps) => self.rebuild(),
            (true, page) => self.show(page),
            _ => {}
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
                | Content::Apps(_)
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

/// Whether a control is shown. The names are with what they name.
fn is_there(all: &[Placed], at: usize) -> bool {
    let what = match all[at].kind {
        Placing::Label => all.get(at + 1),
        _ => all.get(at),
    };
    what.is_none_or(|placed| placed.control.is_visible())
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

/// The background of the cards. The contrast themes have only one, and there it is a line that is
/// seen.
pub fn card_color() -> u32 {
    const LIGHT: u32 = 0xF6_F6F6;
    const DARK: u32 = 0x2B_2B2B;
    match (is_plain(), is_dark()) {
        (true, _) => LIGHT,
        (_, true) => DARK,
        _ => system_color(color::WINDOW),
    }
}

/// The messages that do not reach the control they are for.
pub fn is_handled(control: Window, message: u32, w: usize) -> bool {
    app().is_some_and(|app| app.is_handled(control, message, w))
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
    // It is created first so that the tab key goes through it before the tree.
    const SCROLLS: u32 = 0x80;
    const SET_CUE: u32 = 0x1501;
    let search = window.control("EDIT", "", SCROLLS | ws::TAB_STOP, id::SEARCH);
    search.send(SET_CUE, 1, wide("Buscar").as_ptr() as isize);
    let icons = Page::shown().iter().map(|page| page.icon()).collect();
    let tree = Tree::new(window, id::TREE, icons);
    let first = tree.window;
    let app: &'static App = Box::leak(Box::new(App {
        window,
        search,
        tree,
        title: window.control("STATIC", "", TEXT_STYLE, id::TEXT),
        page: Cell::new(page),
        has_radio: Cell::new(bluetooth::power() != bluetooth::Power::Missing),
        content: RefCell::new(None),
        waiting: Cell::new(Waiting::Nothing),
        is_sliding: Cell::new(false),
        placed: RefCell::default(),
        focused: Cell::new(first),
        height: Cell::new(0),
        more: RefCell::default(),
        cards: RefCell::default(),
        scroll: Cell::new(0),
        dpi: Cell::new(dpi),
        fonts: RefCell::new(Fonts::load(dpi)),
    }));
    APP.with(|own| _ = own.set(app));
    app.set_scale(dpi);
    app.fill_tree();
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
        wm::SIZE => {
            app.place();
            // The cards are as wide as the page.
            app.window.repaint();
        }
        // Windows gives the focus to the window itself when it comes back, and the keys would do nothing.
        wm::ACTIVATE => {
            let is_active = w & 0xFFFF != 0;
            let before = focused();
            if !is_active && before != app.window && before != Window(0) {
                app.focused.set(before);
            }
            let result = default();
            if is_active && focused() == app.window {
                let before = app.focused.get();
                match before.is_enabled() {
                    true => before.focus(),
                    false => app.tree.window.focus(),
                }
            }
            return result;
        }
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
            app.draw_cards(w);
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
                    if let Some(grid) = app.grid(Window((*header).window)) {
                        match grid.told(header) {
                            Told::Nothing => {}
                            Told::Answer(answer) => return answer,
                            Told::Chosen => app.command(grid.id, grid::CHOSEN),
                            // Later, because the list is not done with it yet.
                            Told::Other => app.window.post(wm::OTHER, grid.id.into(), 0),
                        }
                        return 0;
                    }
                    return app.draw_switch(header).unwrap_or_else(default);
                }
                if app.tree.is_filling() {
                    return 0;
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
            let control = Window(l as usize);
            let is_label = control.id() == id::LABEL;
            let color = match is_label {
                true if is_plain() => GRAY,
                true if is_dark() => LIGHT_GRAY,
                _ => system_color(color::WINDOW_TEXT),
            };
            set_text_color(w, color);
            return match app.is_in_card(control) {
                true => brush_of(card_color()) as isize,
                false => system_brush(color::WINDOW) as isize,
            };
        }
        // What is seen around the round corners of the buttons.
        wm::COLOR_BUTTON if app.is_in_card(Window(l as usize)) => {
            set_text_color(w, system_color(color::WINDOW_TEXT));
            return brush_of(card_color()) as isize;
        }
        wm::COMMAND if w as u16 == id::SEARCH => {
            if (w >> 16) as u16 == field::CHANGED {
                app.filter();
            }
        }
        wm::OTHER => app.command(w as u16, grid::OTHER),
        wm::THUMBNAIL => {
            for placed in app.placed.borrow().iter() {
                if matches!(placed.kind, Placing::Grid(_) | Placing::Drawing) {
                    placed.control.repaint();
                }
            }
        }
        wm::COMMAND => app.command(w as u16, (w >> 16) as u16),
        wm::TIMER => app.tick(),
        wm::TIME_CHANGE => app.refresh(),
        wm::SETTING_CHANGE => {
            app.refresh();
            app.renew();
            return default();
        }
        wm::CHOSEN => {
            // With nothing borrowed: more messages arrive while it is open.
            let waiting = app.waiting.replace(Waiting::Nothing);
            let result = app.apply();
            if waiting == Waiting::ChoiceAndRefresh {
                app.refresh();
            }
            app.renew();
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
            app.set_back();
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
