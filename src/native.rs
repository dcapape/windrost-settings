//! What is used from Windows for the window, with Rust types.

use std::ffi::{CStr, c_void};
use std::ptr::{null, null_mut};

pub type Procedure = unsafe extern "system" fn(usize, u32, usize, isize) -> isize;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// `MSG`.
#[repr(C)]
#[derive(Default)]
struct Message {
    window: usize,
    message: u32,
    w: usize,
    l: isize,
    time: u32,
    point: [i32; 2],
}

/// `WNDCLASSW`.
#[repr(C)]
struct Class {
    style: u32,
    procedure: Procedure,
    extra: [i32; 2],
    module: usize,
    icon: usize,
    cursor: usize,
    background: usize,
    menu: *const u16,
    name: *const u16,
}

/// `DRAWITEMSTRUCT`.
#[repr(C)]
pub struct Draw {
    pub kind: u32,
    pub id: u32,
    pub item: u32,
    pub action: u32,
    pub state: u32,
    pub window: usize,
    pub context: usize,
    pub area: Rect,
    pub data: usize,
}

/// `LOGFONTW`.
#[repr(C)]
#[derive(Clone, Copy)]
struct FontDescription {
    height: i32,
    rest: [i32; 3],
    weight: i32,
    flags: [u8; 8],
    face: [u16; 32],
}

/// `NONCLIENTMETRICSW`.
#[repr(C)]
struct Metrics {
    size: u32,
    /// Up to the last font there is nothing that matters here.
    before: [u32; 101],
    message_font: FontDescription,
    padding: i32,
}

const _: () = assert!(size_of::<FontDescription>() == 92 && size_of::<Metrics>() == 504);

/// `BITMAPINFOHEADER`.
#[repr(C)]
struct BitmapHeader {
    size: u32,
    width: i32,
    height: i32,
    planes: u16,
    depth: u16,
    rest: [u32; 6],
}

/// `ICONINFO`.
#[repr(C)]
struct IconInformation {
    is_icon: i32,
    point: [u32; 2],
    mask: usize,
    color: usize,
}

/// `SYSTEMTIME`.
#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct SystemTime {
    pub year: u16,
    pub month: u16,
    /// From Sunday.
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CloseClipboard() -> i32;
    fn CreateIconIndirect(information: *const IconInformation) -> usize;
    fn CreateWindowExW(
        extended: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        parent: usize,
        id: usize,
        module: usize,
        data: usize,
    ) -> usize;
    pub fn DefWindowProcW(window: usize, message: u32, w: usize, l: isize) -> isize;
    fn DestroyWindow(window: usize) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;
    fn DrawFocusRect(context: usize, area: *const Rect) -> i32;
    fn DrawTextW(context: usize, text: *const u16, size: i32, area: *mut Rect, flags: u32) -> i32;
    fn EmptyClipboard() -> i32;
    fn EnableWindow(window: usize, enabled: i32) -> i32;
    fn FillRect(context: usize, area: *const Rect, brush: usize) -> i32;
    fn FindWindowW(class: *const u16, title: *const u16) -> usize;
    fn GetAncestor(window: usize, which: u32) -> usize;
    fn GetClientRect(window: usize, area: *mut Rect) -> i32;
    fn GetDlgCtrlID(window: usize) -> i32;
    fn GetDpiForWindow(window: usize) -> u32;
    fn GetMessageW(message: *mut Message, window: usize, first: u32, last: u32) -> i32;
    fn GetSysColor(index: i32) -> u32;
    fn GetSysColorBrush(index: i32) -> usize;
    fn GetWindowRect(window: usize, area: *mut Rect) -> i32;
    fn GetWindowTextLengthW(window: usize) -> i32;
    fn GetWindowTextW(window: usize, text: *mut u16, size: i32) -> i32;
    fn InvalidateRect(window: usize, area: *const Rect, erase: i32) -> i32;
    fn IsDialogMessageW(window: usize, message: *const Message) -> i32;
    fn IsIconic(window: usize) -> i32;
    fn LoadCursorW(module: usize, name: usize) -> usize;
    fn MessageBoxW(window: usize, text: *const u16, title: *const u16, flags: u32) -> i32;
    fn MoveWindow(window: usize, x: i32, y: i32, width: i32, height: i32, paint: i32) -> i32;
    fn OpenClipboard(window: usize) -> i32;
    fn PostMessageW(window: usize, message: u32, w: usize, l: isize) -> i32;
    fn PostQuitMessage(code: i32);
    fn RegisterClassW(class: *const Class) -> u16;
    fn SendMessageW(window: usize, message: u32, w: usize, l: isize) -> isize;
    fn SendMessageTimeoutW(
        window: usize,
        message: u32,
        w: usize,
        l: isize,
        flags: u32,
        milliseconds: u32,
        result: *mut usize,
    ) -> isize;
    fn SendNotifyMessageW(window: usize, message: u32, w: usize, l: isize) -> i32;
    fn SetClipboardData(format: u32, data: usize) -> usize;
    fn SetFocus(window: usize) -> usize;
    fn SetForegroundWindow(window: usize) -> i32;
    fn SetTimer(window: usize, id: usize, milliseconds: u32, procedure: usize) -> usize;
    fn SetWindowTextW(window: usize, text: *const u16) -> i32;
    fn ShowWindow(window: usize, how: i32) -> i32;
    fn SystemParametersInfoForDpi(
        what: u32,
        size: u32,
        target: *mut Metrics,
        flags: u32,
        dpi: u32,
    ) -> i32;
    fn TranslateMessage(message: *const Message) -> i32;
}

/// `ShellExecuteW`. It is looked for when it is needed: loading `shell32.dll` with the program would
/// make it open later.
type ShellExecute = unsafe extern "system" fn(
    window: usize,
    action: *const u16,
    what: *const u16,
    parameters: *const u16,
    folder: *const u16,
    show: i32,
) -> usize;

#[link(name = "comctl32", kind = "raw-dylib")]
unsafe extern "system" {
    fn InitCommonControlsEx(what: *const [u32; 2]) -> i32;
}

#[link(name = "gdi32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CreateBitmap(width: i32, height: i32, planes: u32, depth: u32, bits: *const u8) -> usize;
    fn CreateCompatibleDC(context: usize) -> usize;
    fn CreateDIBSection(
        context: usize,
        information: *const BitmapHeader,
        usage: u32,
        bits: *mut *mut u32,
        section: usize,
        offset: u32,
    ) -> usize;
    fn CreateFontIndirectW(font: *const FontDescription) -> usize;
    fn CreateSolidBrush(color: u32) -> usize;
    fn DeleteDC(context: usize) -> i32;
    fn DeleteObject(object: usize) -> i32;
    fn GdiFlush() -> i32;
    fn SelectObject(context: usize, object: usize) -> usize;
    fn SetBkMode(context: usize, mode: i32) -> i32;
    fn SetTextColor(context: usize, color: u32) -> u32;
}

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn FileTimeToSystemTime(units: *const i64, time: *mut SystemTime) -> i32;
    fn GetLocalTime(time: *mut SystemTime);
    fn GetModuleHandleW(name: *const u16) -> usize;
    fn SystemTimeToTzSpecificLocalTime(
        zone: *const c_void,
        universal: *const SystemTime,
        local: *mut SystemTime,
    ) -> i32;
    fn LoadLibraryExW(name: *const u16, file: usize, flags: u32) -> usize;
    fn GetProcAddress(module: usize, name: *const i8) -> *const c_void;
    fn GlobalAlloc(flags: u32, size: usize) -> usize;
    fn GlobalFree(block: usize) -> usize;
    fn GlobalLock(block: usize) -> *mut u16;
    fn GlobalUnlock(block: usize) -> i32;
}

pub mod wm {
    pub const DESTROY: u32 = 0x02;
    pub const SIZE: u32 = 0x05;
    pub const ERASE: u32 = 0x14;
    pub const SETTING_CHANGE: u32 = 0x1A;
    pub const TIME_CHANGE: u32 = 0x1E;
    pub const SIZE_LIMITS: u32 = 0x24;
    pub const DRAW_ITEM: u32 = 0x2B;
    pub const SET_FONT: u32 = 0x30;
    pub const SET_ICON: u32 = 0x80;
    pub const COMMAND: u32 = 0x111;
    pub const TIMER: u32 = 0x113;
    pub const COLOR_STATIC: u32 = 0x138;
    pub const DPI_CHANGED: u32 = 0x2E0;
    /// Own: show the page given by its number, or the same one.
    pub const SHOW_PAGE: u32 = 0x8001;
    /// Own: see what has been chosen in the page, and set it.
    pub const CHOSEN: u32 = 0x8002;
}

pub mod ws {
    pub const CHILD: u32 = 0x4000_0000;
    pub const VISIBLE: u32 = 0x1000_0000;
    pub const CLIP_CHILDREN: u32 = 0x0200_0000;
    pub const OVERLAPPED: u32 = 0x00CF_0000;
    pub const VSCROLL: u32 = 0x0020_0000;
    pub const TAB_STOP: u32 = 0x0001_0000;
}

/// Colors of the system.
pub mod color {
    pub const WINDOW: i32 = 5;
    pub const WINDOW_TEXT: i32 = 8;
    pub const HIGHLIGHT: i32 = 13;
    pub const HIGHLIGHT_TEXT: i32 = 14;
    pub const LINE: i32 = 22;
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn until_null(text: &[u16]) -> String {
    let end = text.iter().position(|&unit| unit == 0);
    String::from_utf16_lossy(&text[..end.unwrap_or(text.len())])
}

/// One of the functions that only mi-os has, in its `kernel32.dll`.
pub fn find_function(name: &CStr) -> Option<*const c_void> {
    // SAFETY: the names end in a null.
    let address = unsafe {
        let module = GetModuleHandleW(wide("kernel32.dll").as_ptr());
        GetProcAddress(module, name.as_ptr())
    };
    (!address.is_null()).then_some(address)
}

/// A window or a control.
#[derive(Clone, Copy, PartialEq)]
pub struct Window(pub usize);

// SAFETY of this block: the pointers are valid during each call, and a window number that is no
// longer valid only makes the function fail.
impl Window {
    /// The main one, still hidden.
    pub fn main(class: &str, title: &str, procedure: Procedure) -> Option<Self> {
        const ARROW: usize = 32512;
        const DEFAULT: i32 = i32::MIN;
        let (class, title) = (wide(class), wide(title));
        let window = unsafe {
            RegisterClassW(&Class {
                style: 0,
                procedure,
                extra: [0; 2],
                module: 0,
                icon: 0,
                cursor: LoadCursorW(0, ARROW),
                background: color::WINDOW as usize + 1,
                menu: null(),
                name: class.as_ptr(),
            });
            let style = ws::OVERLAPPED | ws::CLIP_CHILDREN;
            let (class, title) = (class.as_ptr(), title.as_ptr());
            let (at, size) = (DEFAULT, DEFAULT);
            CreateWindowExW(0, class, title, style, at, at, size, size, 0, 0, 0, 0)
        };
        (window != 0).then_some(Self(window))
    }

    pub fn control(self, class: &str, text: &str, style: u32, id: u16) -> Self {
        let (class, text) = (wide(class), wide(text));
        let (class, text) = (class.as_ptr(), text.as_ptr());
        let style = style | ws::CHILD | ws::VISIBLE;
        Self(unsafe { CreateWindowExW(0, class, text, style, 0, 0, 0, 0, self.0, id.into(), 0, 0) })
    }

    pub fn find(class: &str) -> Option<Self> {
        let found = unsafe { FindWindowW(wide(class).as_ptr(), null()) };
        (found != 0).then_some(Self(found))
    }

    pub fn send(self, message: u32, w: usize, l: isize) -> isize {
        unsafe { SendMessageW(self.0, message, w, l) }
    }

    pub fn send_text(self, message: u32, text: &str) -> isize {
        self.send(message, 0, wide(text).as_ptr() as isize)
    }

    pub fn post(self, message: u32, w: usize, l: isize) {
        unsafe { PostMessageW(self.0, message, w, l) };
    }

    pub fn text(self) -> String {
        unsafe {
            let mut text = vec![0; GetWindowTextLengthW(self.0) as usize + 1];
            GetWindowTextW(self.0, text.as_mut_ptr(), text.len() as i32);
            until_null(&text)
        }
    }

    /// Without repainting it if it already says that.
    pub fn set_text(self, text: &str) {
        if self.text() != text {
            unsafe { SetWindowTextW(self.0, wide(text).as_ptr()) };
        }
    }

    pub fn place(self, x: i32, y: i32, width: i32, height: i32) {
        unsafe { MoveWindow(self.0, x, y, width.max(0), height.max(0), 1) };
    }

    pub fn client(self) -> Rect {
        let mut area = Rect::default();
        unsafe { GetClientRect(self.0, &mut area) };
        area
    }

    pub fn area(self) -> Rect {
        let mut area = Rect::default();
        unsafe { GetWindowRect(self.0, &mut area) };
        area
    }

    pub fn repaint(self) {
        unsafe { InvalidateRect(self.0, null(), 1) };
    }

    pub fn id(self) -> u16 {
        unsafe { GetDlgCtrlID(self.0) as u16 }
    }

    pub fn dpi(self) -> u32 {
        unsafe { GetDpiForWindow(self.0) }.max(96)
    }

    pub fn show(self) {
        const NORMAL: i32 = 1;
        unsafe { ShowWindow(self.0, NORMAL) };
    }

    pub fn bring_to_front(self) {
        const RESTORE: i32 = 9;
        unsafe {
            if IsIconic(self.0) != 0 {
                ShowWindow(self.0, RESTORE);
            }
            SetForegroundWindow(self.0);
        }
    }

    pub fn destroy(self) {
        unsafe { DestroyWindow(self.0) };
    }

    pub fn focus(self) {
        unsafe { SetFocus(self.0) };
    }

    pub fn enable(self, enabled: bool) {
        unsafe { EnableWindow(self.0, enabled.into()) };
    }

    /// Opens an address or a file with whatever opens it.
    pub fn open(self, what: &str) {
        const NORMAL: i32 = 1;
        const ONLY_OF_THE_SYSTEM: u32 = 0x800;
        let (action, what) = (wide("open"), wide(what));
        // SAFETY: the texts end in a null, and it is the type of that function.
        unsafe {
            let shell = LoadLibraryExW(wide("shell32.dll").as_ptr(), 0, ONLY_OF_THE_SYSTEM);
            let address = GetProcAddress(shell, c"ShellExecuteW".as_ptr());
            if address.is_null() {
                return;
            }
            let execute = std::mem::transmute::<*const c_void, ShellExecute>(address);
            let (action, what) = (action.as_ptr(), what.as_ptr());
            execute(self.0, action, what, null(), null(), NORMAL);
        }
    }

    pub fn start_timer(self, milliseconds: u32) {
        unsafe { SetTimer(self.0, 1, milliseconds, 0) };
    }

    pub fn error(self, text: &str) {
        const STOP: u32 = 0x10;
        let title = wide(crate::TITLE);
        unsafe { MessageBoxW(self.0, wide(text).as_ptr(), title.as_ptr(), STOP) };
    }

    pub fn copy(self, text: &str) {
        const MOVEABLE: u32 = 2;
        const UNICODE: u32 = 13;
        let text = wide(text);
        // The block has the size of the text, and becomes the clipboard's if it takes it.
        unsafe {
            if OpenClipboard(self.0) == 0 {
                return;
            }
            EmptyClipboard();
            let block = GlobalAlloc(MOVEABLE, 2 * text.len());
            let data = GlobalLock(block);
            if !data.is_null() {
                data.copy_from_nonoverlapping(text.as_ptr(), text.len());
                GlobalUnlock(block);
                if SetClipboardData(UNICODE, block) == 0 {
                    GlobalFree(block);
                }
            }
            CloseClipboard();
        }
    }
}

/// In Windows, the manifest is not enough to have the current controls: they also have to be loaded.
pub fn start_controls() {
    const STANDARD: u32 = 0x4000;
    // SAFETY: it is the structure it asks for, with its size first.
    unsafe { InitCommonControlsEx(&[8, STANDARD]) };
}

/// Handles the messages until the program is closed.
pub fn run_messages() {
    const ROOT: u32 = 2;
    let mut message = Message::default();
    // SAFETY: the pointer is valid during the calls.
    unsafe {
        while GetMessageW(&mut message, 0, 0, 0) > 0 {
            // The tab key and the like.
            let top = GetAncestor(message.window, ROOT);
            if top == 0 || IsDialogMessageW(top, &message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

pub fn quit() {
    // SAFETY: it carries no pointers.
    unsafe { PostQuitMessage(0) };
}

/// Tells all the programs that a setting has changed, without waiting for them.
pub fn announce_change() {
    const EVERYONE: usize = 0xFFFF;
    // SAFETY: it carries no pointers.
    unsafe { SendNotifyMessageW(EVERYONE, wm::SETTING_CHANGE, 0, 0) };
}

/// The same for the formats. In Windows it has to be said with a name, and the message then waits
/// for each program: that is done on another thread, so that the window does not wait.
pub fn announce_formats() {
    if crate::system::is_mi_os() {
        announce_change();
        return;
    }
    std::thread::spawn(|| {
        const EVERYONE: usize = 0xFFFF;
        const SKIP_HUNG: u32 = 2;
        const LONGEST: u32 = 200;
        let what = wide("intl");
        let (text, mut result) = (what.as_ptr() as isize, 0);
        // SAFETY: the text lasts for the whole call.
        unsafe {
            let message = wm::SETTING_CHANGE;
            SendMessageTimeoutW(EVERYONE, message, 0, text, SKIP_HUNG, LONGEST, &mut result);
        }
    });
}

// --- Dates ---

/// The local time of a `FILETIME`.
pub fn local_from_units(units: i64) -> SystemTime {
    let (mut universal, mut local) = (SystemTime::default(), SystemTime::default());
    // SAFETY: the pointers are valid during the calls. Without a zone, it is the one that is set.
    unsafe {
        FileTimeToSystemTime(&units, &mut universal);
        SystemTimeToTzSpecificLocalTime(null(), &universal, &mut local);
    }
    local
}

pub fn local_time() -> SystemTime {
    let mut time = SystemTime::default();
    // SAFETY: the pointer is valid during the call.
    unsafe { GetLocalTime(&mut time) };
    time
}

// --- Drawing ---

pub fn system_color(index: i32) -> u32 {
    // SAFETY: it carries no pointers.
    unsafe { GetSysColor(index) }
}

pub fn system_brush(index: i32) -> usize {
    // SAFETY: it carries no pointers.
    unsafe { GetSysColorBrush(index) }
}

pub fn fill(context: usize, area: Rect, color: u32) {
    // SAFETY: the brush is from here.
    unsafe {
        let brush = CreateSolidBrush(color);
        FillRect(context, &area, brush);
        DeleteObject(brush);
    }
}

pub fn draw_focus(context: usize, area: Rect) {
    // SAFETY: the pointer is valid during the call.
    unsafe { DrawFocusRect(context, &area) };
}

/// The color of what is written from now on, without background.
pub fn set_text_color(context: usize, color: u32) {
    const TRANSPARENT: i32 = 1;
    // SAFETY: it carries no pointers.
    unsafe {
        SetTextColor(context, color);
        SetBkMode(context, TRANSPARENT);
    }
}

/// A line, centered in height, and also in width if asked.
pub fn draw_text(context: usize, font: usize, text: &str, mut area: Rect, centered: bool) {
    const MIDDLE_LINE: u32 = 0x4 | 0x20 | 0x800;
    let text = wide(text);
    let flags = MIDDLE_LINE | u32::from(centered);
    // SAFETY: the text ends in a null.
    unsafe {
        let old = SelectObject(context, font);
        DrawTextW(context, text.as_ptr(), -1, &mut area, flags);
        SelectObject(context, old);
    }
}

/// The fonts at a scale.
pub struct Fonts {
    pub text: usize,
    pub title: usize,
    pub icons: usize,
}

fn font_description(dpi: u32) -> FontDescription {
    const GET_METRICS: u32 = 0x29;
    const FONT: FontDescription = FontDescription {
        height: 0,
        rest: [0; 3],
        weight: 400,
        flags: [0; 8],
        face: [0; 32],
    };
    let size = size_of::<Metrics>() as u32;
    let mut metrics = Metrics {
        size,
        before: [0; 101],
        message_font: FONT,
        padding: 0,
    };
    // SAFETY: the structure has the size that is given.
    unsafe { SystemParametersInfoForDpi(GET_METRICS, size, &mut metrics, 0, dpi) };
    metrics.message_font
}

/// The one of the icons, with height in pixels.
fn icon_font(height: i32) -> usize {
    const DEFAULT_CHARACTERS: u8 = 1;
    const SMOOTH: u8 = 4;
    let mut description = FontDescription {
        height: -height,
        rest: [0; 3],
        weight: 400,
        flags: [0, 0, 0, DEFAULT_CHARACTERS, 0, 0, SMOOTH, 0],
        face: [0; 32],
    };
    let name = wide("Segoe MDL2 Assets");
    description.face[..name.len()].copy_from_slice(&name);
    // SAFETY: the pointer is valid during the call.
    unsafe { CreateFontIndirectW(&description) }
}

impl Fonts {
    pub fn load(dpi: u32) -> Self {
        let scaled = |pixels: i32| pixels * dpi as i32 / 96;
        let text = font_description(dpi);
        let title = FontDescription {
            height: -scaled(20),
            weight: 400,
            ..text
        };
        // SAFETY: the pointers are valid during the calls.
        let (text, title) = unsafe { (CreateFontIndirectW(&text), CreateFontIndirectW(&title)) };
        Self {
            text,
            title,
            icons: icon_font(scaled(16)),
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for font in [self.text, self.title, self.icons] {
            // SAFETY: the controls already have the new ones.
            unsafe { DeleteObject(font) };
        }
    }
}

/// An icon with a drawing of the icon font, in one color (`RRGGBB`).
pub fn icon(drawing: char, side: i32, color: u32) -> usize {
    const WHITE: u32 = 0xFF_FFFF;
    let header = BitmapHeader {
        size: size_of::<BitmapHeader>() as u32,
        width: side,
        height: -side,
        planes: 1,
        depth: 32,
        rest: [0; 6],
    };
    let area = Rect {
        left: 0,
        top: 0,
        right: side,
        bottom: side,
    };
    // Rows of the mask are of a whole number of 16-bit words.
    let mask = vec![0; (side as usize).div_ceil(16) * 2 * side as usize];
    // SAFETY: the bitmap has `side` × `side` pixels and everything that is created is deleted.
    unsafe {
        let context = CreateCompatibleDC(0);
        let mut bits = null_mut();
        let image = CreateDIBSection(context, &header, 0, &mut bits, 0, 0);
        if bits.is_null() {
            DeleteDC(context);
            return 0;
        }
        let old = SelectObject(context, image);
        let font = icon_font(side);
        set_text_color(context, WHITE);
        draw_text(context, font, &drawing.to_string(), area, true);
        GdiFlush();
        // How white each pixel is says how opaque it is. The color goes already multiplied by it.
        for at in 0..(side * side) as usize {
            let pixel = bits.add(at);
            let alpha = *pixel >> 8 & 0xFF;
            let part = |shift: u32| ((color >> shift & 0xFF) * alpha / 255) << shift;
            *pixel = alpha << 24 | part(16) | part(8) | part(0);
        }
        SelectObject(context, old);
        let mask = CreateBitmap(side, side, 1, 1, mask.as_ptr());
        let icon = CreateIconIndirect(&IconInformation {
            is_icon: 1,
            point: [0; 2],
            mask,
            color: image,
        });
        for object in [font, image, mask] {
            DeleteObject(object);
        }
        DeleteDC(context);
        icon
    }
}
