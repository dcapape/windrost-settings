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

/// `SCROLLINFO`.
#[repr(C)]
#[derive(Default)]
struct Scroll {
    size: u32,
    mask: u32,
    first: i32,
    last: i32,
    page: u32,
    position: i32,
    dragged: i32,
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

/// `PAINTSTRUCT`.
#[repr(C)]
#[derive(Default)]
struct Paint {
    context: usize,
    erase: i32,
    area: Rect,
    rest: [i32; 10],
}

#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn BeginPaint(window: usize, paint: *mut Paint) -> usize;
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
    fn DestroyCursor(cursor: usize) -> i32;
    fn DestroyWindow(window: usize) -> i32;
    fn DispatchMessageW(message: *const Message) -> isize;
    fn DrawFocusRect(context: usize, area: *const Rect) -> i32;
    fn DrawIconEx(
        context: usize,
        x: i32,
        y: i32,
        icon: usize,
        width: i32,
        height: i32,
        step: u32,
        brush: usize,
        flags: u32,
    ) -> i32;
    fn DrawTextW(context: usize, text: *const u16, size: i32, area: *mut Rect, flags: u32) -> i32;
    fn EmptyClipboard() -> i32;
    fn EndPaint(window: usize, paint: *const Paint) -> i32;
    fn EnableWindow(window: usize, enabled: i32) -> i32;
    fn FillRect(context: usize, area: *const Rect, brush: usize) -> i32;
    fn FindWindowW(class: *const u16, title: *const u16) -> usize;
    fn GetAncestor(window: usize, which: u32) -> usize;
    fn GetClientRect(window: usize, area: *mut Rect) -> i32;
    fn GetDlgCtrlID(window: usize) -> i32;
    fn GetDpiForWindow(window: usize) -> u32;
    fn GetFocus() -> usize;
    fn GetKeyState(key: i32) -> i16;
    fn GetNextDlgTabItem(window: usize, control: usize, previous: i32) -> usize;
    fn GetParent(window: usize) -> usize;
    fn IsWindowEnabled(window: usize) -> i32;
    fn GetMessageW(message: *mut Message, window: usize, first: u32, last: u32) -> i32;
    fn GetScrollInfo(window: usize, bar: i32, target: *mut Scroll) -> i32;
    fn GetSysColor(index: i32) -> u32;
    fn GetSysColorBrush(index: i32) -> usize;
    fn GetWindowLongW(window: usize, which: i32) -> i32;
    fn GetWindowRect(window: usize, area: *mut Rect) -> i32;
    fn GetWindowTextLengthW(window: usize) -> i32;
    fn GetWindowTextW(window: usize, text: *mut u16, size: i32) -> i32;
    fn InvalidateRect(window: usize, area: *const Rect, erase: i32) -> i32;
    fn IsDialogMessageW(window: usize, message: *const Message) -> i32;
    fn IsIconic(window: usize) -> i32;
    fn LoadCursorW(module: usize, name: usize) -> usize;
    fn LoadCursorFromFileW(path: *const u16) -> usize;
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
    fn SetScrollInfo(window: usize, bar: i32, scroll: *const Scroll, redraw: i32) -> i32;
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
    fn ImageList_Create(width: i32, height: i32, flags: u32, count: i32, grow: i32) -> usize;
    fn ImageList_Destroy(list: usize) -> i32;
}

#[link(name = "gdi32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CreateBitmap(width: i32, height: i32, planes: u32, depth: u32, bits: *const u8) -> usize;
    fn BitBlt(
        target: usize,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        source: usize,
        source_x: i32,
        source_y: i32,
        operation: u32,
    ) -> i32;
    fn CreateCompatibleBitmap(context: usize, width: i32, height: i32) -> usize;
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
    fn SetDIBitsToDevice(
        context: usize,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        from_x: i32,
        from_y: i32,
        first: u32,
        lines: u32,
        bits: *const u32,
        information: *const BitmapHeader,
        usage: u32,
    ) -> i32;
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
    fn CloseHandle(handle: usize) -> i32;
    fn GetLastError() -> u32;
    fn GlobalAlloc(flags: u32, size: usize) -> usize;
    fn GlobalFree(block: usize) -> usize;
    fn GlobalLock(block: usize) -> *mut u16;
    fn GlobalUnlock(block: usize) -> i32;
    fn MultiByteToWideChar(
        page: u32,
        flags: u32,
        source: *const u8,
        source_size: i32,
        target: *mut u16,
        target_size: i32,
    ) -> i32;
    fn WaitForSingleObject(handle: usize, milliseconds: u32) -> u32;
}

pub mod wm {
    pub const DESTROY: u32 = 0x02;
    pub const SIZE: u32 = 0x05;
    pub const ACTIVATE: u32 = 0x06;
    pub const ERASE: u32 = 0x14;
    pub const COLORS_CHANGED: u32 = 0x15;
    pub const SETTING_CHANGE: u32 = 0x1A;
    pub const TIME_CHANGE: u32 = 0x1E;
    pub const SIZE_LIMITS: u32 = 0x24;
    pub const SET_FONT: u32 = 0x30;
    pub const GET_FONT: u32 = 0x31;
    pub const SET_ICON: u32 = 0x80;
    pub const NOTIFY: u32 = 0x4E;
    pub const COMMAND: u32 = 0x111;
    pub const SLIDE: u32 = 0x114;
    pub const VERTICAL_SCROLL: u32 = 0x115;
    pub const TIMER: u32 = 0x113;
    pub const COLOR_BUTTON: u32 = 0x135;
    pub const COLOR_STATIC: u32 = 0x138;
    pub const WHEEL: u32 = 0x20A;
    pub const DPI_CHANGED: u32 = 0x2E0;
    /// Own: show the page given by its number, or the same one.
    pub const SHOW_PAGE: u32 = 0x8001;
    /// Own: see what has been chosen in the page, and set it.
    pub const CHOSEN: u32 = 0x8002;
    /// Own: what was being changed in the network has ended.
    pub const NETWORK_DONE: u32 = 0x8003;
    /// Own: something about Bluetooth has started, has ended or is being asked.
    pub const BLUETOOTH: u32 = 0x8004;
    /// Own: the same about wifi.
    pub const WIFI: u32 = 0x8005;
    /// Own: another one, which is not among the tiles of that grid, is wanted.
    pub const OTHER: u32 = 0x8006;
    /// Own: the small copy of a picture is ready.
    pub const THUMBNAIL: u32 = 0x8007;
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
    pub const GRAY_TEXT: i32 = 17;
    pub const LINE: i32 = 22;
}

pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub fn until_null(text: &[u16]) -> String {
    let end = text.iter().position(|&unit| unit == 0);
    String::from_utf16_lossy(&text[..end.unwrap_or(text.len())])
}

/// One of the functions that only windrost has, in its `kernel32.dll`.
pub fn find_function(name: &CStr) -> Option<*const c_void> {
    // SAFETY: the names end in a null.
    let address = unsafe {
        let module = GetModuleHandleW(wide("kernel32.dll").as_ptr());
        GetProcAddress(module, name.as_ptr())
    };
    (!address.is_null()).then_some(address)
}

/// # Safety
///
/// It is a handle of the kernel that nobody else uses.
pub unsafe fn close(handle: usize) {
    // SAFETY: the caller guarantees it.
    unsafe { CloseHandle(handle) };
}

/// A function of a DLL of the system, which is loaded if it was not there. This way, what only one
/// page uses does not make the window open later.
pub fn find_in(library: &str, name: &CStr) -> Option<*const c_void> {
    const ONLY_OF_THE_SYSTEM: u32 = 0x800;
    // SAFETY: the names end in a null.
    let address = unsafe {
        let module = LoadLibraryExW(wide(library).as_ptr(), 0, ONLY_OF_THE_SYSTEM);
        GetProcAddress(module, name.as_ptr())
    };
    (!address.is_null()).then_some(address)
}

/// # Safety
///
/// It ends in a null, or is a null pointer.
pub unsafe fn read_wide(text: *const u16) -> String {
    if text.is_null() {
        return String::new();
    }
    // SAFETY: the caller guarantees it.
    unsafe {
        let size = (0..).take_while(|&at| *text.add(at) != 0).count();
        String::from_utf16_lossy(std::slice::from_raw_parts(text, size))
    }
}

/// # Safety
///
/// It comes from `GlobalAlloc`, or is zero.
pub unsafe fn free_global(block: usize) {
    if block != 0 {
        // SAFETY: the caller guarantees it.
        unsafe { GlobalFree(block) };
    }
}

/// What a console program writes: in windrost in UTF-8, and in Windows with its old characters.
pub fn decode_console(bytes: &[u8]) -> String {
    const OF_CONSOLES: u32 = 1;
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.into();
    }
    // Each byte is one character at most.
    let mut text = vec![0; bytes.len()];
    let size = bytes.len() as i32;
    // SAFETY: the sizes are given.
    let count = unsafe {
        MultiByteToWideChar(
            OF_CONSOLES,
            0,
            bytes.as_ptr(),
            size,
            text.as_mut_ptr(),
            size,
        )
    };
    String::from_utf16_lossy(&text[..count.max(0) as usize])
}

/// `SHELLEXECUTEINFOW`.
#[repr(C)]
struct Execute {
    size: u32,
    mask: u32,
    window: usize,
    action: *const u16,
    what: *const u16,
    parameters: *const u16,
    folder: *const u16,
    show: i32,
    others: [usize; 6],
    process: usize,
}

const _: () = assert!(size_of::<Execute>() == 112);

/// Opens a program, after Windows asks whether it is allowed, and waits for it to end. It is not a
/// failure not to allow it.
pub fn run_as_administrator(program: &std::path::Path, arguments: &str) -> Result<(), String> {
    execute(program, arguments, true, true)
}

/// Opens a program and does not wait for it: an uninstaller, which has its own window and ends
/// when it ends. With the rights of an administrator if it is asked for, and Windows asks whether
/// it is allowed. It is not a failure not to allow it.
pub fn open_program(program: &str, arguments: &str, as_administrator: bool) -> Result<(), String> {
    execute(
        std::path::Path::new(program),
        arguments,
        as_administrator,
        false,
    )
}

fn execute(
    program: &std::path::Path,
    arguments: &str,
    as_administrator: bool,
    is_waited: bool,
) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    type Run = unsafe extern "system" fn(*mut Execute) -> i32;
    type Start = unsafe extern "system" fn(usize, u32) -> i32;
    const WAITABLE: u32 = 0x40;
    const NOW: u32 = 0x100;
    const NORMAL: i32 = 1;
    const NOT_ALLOWED: u32 = 1223;
    const FOREVER: u32 = u32::MAX;
    /// `COINIT_APARTMENTTHREADED` without the old DDE.
    const APARTMENT: u32 = 0x2 | 0x4;
    let failure = || std::io::Error::last_os_error().to_string();
    let run = find_in("shell32.dll", c"ShellExecuteExW").ok_or_else(failure)?;
    let program: Vec<u16> = program.as_os_str().encode_wide().chain([0]).collect();
    let action = if as_administrator { "runas" } else { "open" };
    let (action, parameters) = (wide(action), wide(arguments));
    let mut execute = Execute {
        size: size_of::<Execute>() as u32,
        mask: WAITABLE | NOW,
        window: 0,
        action: action.as_ptr(),
        what: program.as_ptr(),
        parameters: parameters.as_ptr(),
        folder: null(),
        show: NORMAL,
        others: [0; 6],
        process: 0,
    };
    // SAFETY: they are the types of those functions, and the texts last for the whole call. What is
    // started on this thread ends with it.
    unsafe {
        if let Some(start) = find_in("ole32.dll", c"CoInitializeEx") {
            std::mem::transmute::<*const c_void, Start>(start)(0, APARTMENT);
        }
        if std::mem::transmute::<*const c_void, Run>(run)(&mut execute) == 0 {
            return match GetLastError() {
                NOT_ALLOWED => Ok(()),
                _ => Err(failure()),
            };
        }
        if execute.process != 0 {
            if is_waited {
                WaitForSingleObject(execute.process, FOREVER);
            }
            CloseHandle(execute.process);
        }
    }
    Ok(())
}

/// The vertical bar of windows.
const VERTICAL: i32 = 1;

/// A window or a control.
#[derive(Clone, Copy, PartialEq)]
pub struct Window(pub usize);

// SAFETY of this block: the pointers are valid during each call, and a window number that is no
// longer valid only makes the function fail.
impl Window {
    /// A kind of window. If it is already there, it stays as it was.
    pub fn register(class: &str, procedure: Procedure) {
        const ARROW: usize = 32512;
        let class = wide(class);
        unsafe {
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
        }
    }

    /// The main one, still hidden.
    pub fn main(class: &str, title: &str, procedure: Procedure) -> Option<Self> {
        const DEFAULT: i32 = i32::MIN;
        Self::register(class, procedure);
        let (class, title) = (wide(class), wide(title));
        let window = unsafe {
            let style = ws::OVERLAPPED | ws::CLIP_CHILDREN;
            let (class, title) = (class.as_ptr(), title.as_ptr());
            let (at, size) = (DEFAULT, DEFAULT);
            CreateWindowExW(0, class, title, style, at, at, size, size, 0, 0, 0, 0)
        };
        (window != 0).then_some(Self(window))
    }

    pub fn control(self, class: &str, text: &str, style: u32, id: u16) -> Self {
        /// The edge of the fields to write in.
        const SUNKEN: u32 = 0x200;
        let extended = if class == "EDIT" { SUNKEN } else { 0 };
        let (class, text) = (wide(class), wide(text));
        let (class, text) = (class.as_ptr(), text.as_ptr());
        let style = style | ws::CHILD | ws::VISIBLE;
        let id = id.into();
        Self(unsafe { CreateWindowExW(extended, class, text, style, 0, 0, 0, 0, self.0, id, 0, 0) })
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

    fn has_style(self, style: u32) -> bool {
        const STYLE: i32 = -16;
        unsafe { GetWindowLongW(self.0, STYLE) as u32 & style != 0 }
    }

    /// Whether it is meant to be seen, even if the window it is in is not seen yet.
    pub fn is_visible(self) -> bool {
        self.has_style(ws::VISIBLE)
    }

    pub fn set_visible(self, is_visible: bool) {
        const HIDE: i32 = 0;
        const SHOW: i32 = 8;
        if self.is_visible() != is_visible {
            unsafe { ShowWindow(self.0, if is_visible { SHOW } else { HIDE }) };
        }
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

    pub fn has_focus(self) -> bool {
        focused() == self
    }

    pub fn parent(self) -> Self {
        Self(unsafe { GetParent(self.0) })
    }

    pub fn focus(self) {
        unsafe { SetFocus(self.0) };
    }

    /// One that no longer exists is not.
    pub fn is_enabled(self) -> bool {
        unsafe { IsWindowEnabled(self.0) != 0 }
    }

    /// Of a field, whether what is written is seen, or only a dot for each letter.
    pub fn show_password(self, is_visible: bool) {
        const SET_PASSWORD_LETTER: u32 = 0xCC;
        const DOT: usize = 0x25CF;
        self.send(SET_PASSWORD_LETTER, if is_visible { 0 } else { DOT }, 0);
        self.repaint();
    }

    /// If it had the focus, it goes to the control before it: a disabled one would keep the keys.
    pub fn enable(self, enabled: bool) {
        const BEFORE: i32 = 1;
        if !enabled && focused() == self {
            let before = unsafe { GetNextDlgTabItem(GetParent(self.0), self.0, BEFORE) };
            Self(before).focus();
            // A button would still look like the one that Enter presses.
            const KIND: u32 = 0x87;
            const DEFAULT_BUTTON: isize = 0x10;
            const SET_STYLE: u32 = 0xF4;
            if self.send(KIND, 0, 0) & DEFAULT_BUTTON != 0 {
                self.send(SET_STYLE, 0, 1);
            }
        }
        unsafe { EnableWindow(self.0, enabled.into()) };
    }

    /// Opens an address or a file with whatever opens it.
    pub fn open(self, what: &str) {
        const NORMAL: i32 = 1;
        let (action, what) = (wide("open"), wide(what));
        let Some(address) = find_in("shell32.dll", c"ShellExecuteW") else {
            return;
        };
        // SAFETY: the texts end in a null, and it is the type of that function.
        unsafe {
            let execute = std::mem::transmute::<*const c_void, ShellExecute>(address);
            let (action, what) = (action.as_ptr(), what.as_ptr());
            execute(self.0, action, what, null(), null(), NORMAL);
        }
    }

    /// The bar says that `height` pixels are seen through a hole of `page`, from `position`. If they
    /// all fit, there is no bar.
    pub fn set_scroll(self, height: i32, page: i32, position: i32) {
        const ALL_BUT_DRAGGED: u32 = 0x7;
        let scroll = Scroll {
            size: size_of::<Scroll>() as u32,
            mask: ALL_BUT_DRAGGED,
            last: height - 1,
            page: page.max(0) as u32,
            position,
            ..Scroll::default()
        };
        unsafe { SetScrollInfo(self.0, VERTICAL, &scroll, 1) };
    }

    /// Where the bar is being dragged to.
    pub fn dragged_scroll(self) -> i32 {
        const DRAGGED: u32 = 0x10;
        let mut scroll = Scroll {
            size: size_of::<Scroll>() as u32,
            mask: DRAGGED,
            ..Scroll::default()
        };
        unsafe { GetScrollInfo(self.0, VERTICAL, &mut scroll) };
        scroll.dragged
    }

    pub fn start_timer(self, milliseconds: u32) {
        unsafe { SetTimer(self.0, 1, milliseconds, 0) };
    }

    pub fn error(self, text: &str) {
        const STOP: u32 = 0x10;
        let title = wide(crate::TITLE);
        unsafe { MessageBoxW(self.0, wide(text).as_ptr(), title.as_ptr(), STOP) };
    }

    /// Asks, and says whether the answer is yes.
    pub fn confirm(self, text: &str) -> bool {
        const YES_NO: u32 = 0x4;
        const QUESTION: u32 = 0x20;
        const YES: i32 = 6;
        let title = wide(crate::TITLE);
        // SAFETY: the texts end in a null.
        let answer = unsafe {
            MessageBoxW(
                self.0,
                wide(text).as_ptr(),
                title.as_ptr(),
                YES_NO | QUESTION,
            )
        };
        answer == YES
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
    const TREES: u32 = 0x2;
    const SLIDERS: u32 = 0x4;
    const LISTS: u32 = 0x1;
    // SAFETY: it is the structure it asks for, with its size first.
    unsafe { InitCommonControlsEx(&[8, STANDARD | TREES | SLIDERS | LISTS]) };
}

/// The window of the system to choose a color, as `0xRRGGBB`.
pub fn choose_color(owner: Window, color: u32) -> Option<u32> {
    /// `CHOOSECOLORW`.
    #[repr(C)]
    struct Asked {
        size: u32,
        owner: usize,
        module: usize,
        color: u32,
        custom: *mut [u32; 16],
        flags: u32,
        data: usize,
        hook: usize,
        template: usize,
    }
    type Choose = unsafe extern "system" fn(*mut Asked) -> i32;
    const START_WITH_IT_AND_OPEN: u32 = 1 | 2;
    // They go as `0xBBGGRR`.
    let swap = |color: u32| color >> 16 & 0xFF | color & 0xFF00 | (color & 0xFF) << 16;
    let mut custom = [0xFF_FFFF; 16];
    let mut asked = Asked {
        size: size_of::<Asked>() as u32,
        owner: owner.0,
        module: 0,
        color: swap(color),
        custom: &mut custom,
        flags: START_WITH_IT_AND_OPEN,
        data: 0,
        hook: 0,
        template: 0,
    };
    let address = find_in("comdlg32.dll", c"ChooseColorW")?;
    // SAFETY: it is the type of that function, and everything lives until it comes back.
    let chosen = unsafe { std::mem::transmute::<*const c_void, Choose>(address)(&mut asked) };
    (chosen != 0).then(|| swap(asked.color))
}

/// The window of the system to choose a file. `patterns` are those that are shown, as in `*.a;*.b`.
pub fn choose_file(owner: Window, kind: &str, patterns: &str) -> Option<String> {
    /// `OPENFILENAMEW`.
    #[repr(C)]
    struct Asked {
        size: u32,
        owner: usize,
        module: usize,
        filter: *const u16,
        custom: *mut u16,
        custom_size: u32,
        index: u32,
        file: *mut u16,
        file_size: u32,
        title: *mut u16,
        title_size: u32,
        folder: *const u16,
        caption: *const u16,
        flags: u32,
        places: u32,
        extension: *const u16,
        data: usize,
        hook: usize,
        template: *const u16,
        reserved: usize,
        reserved_too: u32,
        more_flags: u32,
    }
    type Open = unsafe extern "system" fn(*mut Asked) -> i32;
    const EXPLORER: u32 = 0x8_0000;
    const MUST_EXIST: u32 = 0x1000 | 0x800;
    const KEEP_FOLDER: u32 = 0x8;
    const HIDE_READ_ONLY: u32 = 0x4;
    // Each text ends in a null, and one more ends the list.
    let filter = wide(&format!("{kind}\0{patterns}\0"));
    let mut file = vec![0_u16; 2048];
    let mut asked = Asked {
        size: size_of::<Asked>() as u32,
        owner: owner.0,
        module: 0,
        filter: filter.as_ptr(),
        custom: null_mut(),
        custom_size: 0,
        index: 1,
        file: file.as_mut_ptr(),
        file_size: file.len() as u32,
        title: null_mut(),
        title_size: 0,
        folder: null(),
        caption: null(),
        flags: EXPLORER | MUST_EXIST | KEEP_FOLDER | HIDE_READ_ONLY,
        places: 0,
        extension: null(),
        data: 0,
        hook: 0,
        template: null(),
        reserved: 0,
        reserved_too: 0,
        more_flags: 0,
    };
    let address = find_in("comdlg32.dll", c"GetOpenFileNameW")?;
    // SAFETY: it is the type of that function, and everything lives until it comes back.
    let chosen = unsafe { std::mem::transmute::<*const c_void, Open>(address)(&mut asked) };
    (chosen != 0).then(|| until_null(&file))
}

/// The window of the system to choose a folder.
pub fn choose_folder(owner: Window, title: &str) -> Option<String> {
    /// `BROWSEINFOW`.
    #[repr(C)]
    struct Asked {
        owner: usize,
        root: usize,
        name: *mut u16,
        title: *const u16,
        flags: u32,
        hook: usize,
        data: usize,
        image: i32,
    }
    type Browse = unsafe extern "system" fn(*mut Asked) -> usize;
    type PathOf = unsafe extern "system" fn(usize, *mut u16) -> i32;
    type Free = unsafe extern "system" fn(usize);
    type Start = unsafe extern "system" fn(usize, u32) -> i32;
    const ONLY_FOLDERS: u32 = 1;
    const NEW_LOOK: u32 = 0x40;
    const ONE_THREAD: u32 = 2;
    let start = find_in("ole32.dll", c"CoInitializeEx")?;
    let browse = find_in("shell32.dll", c"SHBrowseForFolderW")?;
    let path_of = find_in("shell32.dll", c"SHGetPathFromIDListW")?;
    let free = find_in("ole32.dll", c"CoTaskMemFree")?;
    let title = wide(title);
    let mut name = [0_u16; 260];
    let mut path = [0_u16; 260];
    let mut asked = Asked {
        owner: owner.0,
        root: 0,
        name: name.as_mut_ptr(),
        title: title.as_ptr(),
        flags: ONLY_FOLDERS | NEW_LOOK,
        hook: 0,
        data: 0,
        image: 0,
    };
    // SAFETY: they are the types of those functions, and everything lives until they come back.
    unsafe {
        std::mem::transmute::<*const c_void, Start>(start)(0, ONE_THREAD);
        let place = std::mem::transmute::<*const c_void, Browse>(browse)(&mut asked);
        if place == 0 {
            return None;
        }
        let found = std::mem::transmute::<*const c_void, PathOf>(path_of)(place, path.as_mut_ptr());
        std::mem::transmute::<*const c_void, Free>(free)(place);
        (found != 0).then(|| until_null(&path))
    }
}

/// In windrost, a window is dark only if its program says that it knows how to be.
pub fn use_dark_colors() {
    if let Some(address) = find_in("user32.dll", c"MiosUseDarkColors") {
        // SAFETY: it is the type of that function of windrost.
        unsafe {
            let use_them: unsafe extern "system" fn(i32) -> i32 = std::mem::transmute(address);
            use_them(1);
        }
    }
}

/// The control that receives the keys.
pub fn focused() -> Window {
    // SAFETY: it has no requirements.
    Window(unsafe { GetFocus() })
}

/// Whether the control key is being held.
pub fn has_control_key() -> bool {
    const CONTROL: i32 = 0x11;
    // SAFETY: it carries no pointers.
    unsafe { GetKeyState(CONTROL) < 0 }
}

/// Handles the messages until the program is closed. `is_handled` sees them first, with the control
/// they are for, and those that it handles go no further. `after_key` is called when each key has
/// done its work.
pub fn run_messages(is_handled: impl Fn(Window, u32, usize) -> bool, after_key: impl Fn()) {
    const ROOT: u32 = 2;
    const KEY_DOWN: u32 = 0x100;
    let mut message = Message::default();
    // SAFETY: the pointer is valid during the calls.
    unsafe {
        while GetMessageW(&mut message, 0, 0, 0) > 0 {
            if is_handled(Window(message.window), message.message, message.w) {
                continue;
            }
            // The tab key and the like.
            let top = GetAncestor(message.window, ROOT);
            if top == 0 || IsDialogMessageW(top, &message) == 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            if message.message == KEY_DOWN {
                after_key();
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
    announce("intl");
}

/// The same with the name of what has changed, which some programs look at.
pub fn announce(what: &'static str) {
    std::thread::spawn(move || {
        const EVERYONE: usize = 0xFFFF;
        const SKIP_HUNG: u32 = 2;
        const LONGEST: u32 = 200;
        let what = wide(what);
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

/// Answers the message that asks a window to paint itself.
pub fn on_paint(window: Window, draw: impl FnOnce(usize)) {
    let mut paint = Paint::default();
    // SAFETY: the structure is that of these functions, and one goes with the other.
    unsafe {
        let context = BeginPaint(window.0, &mut paint);
        draw(context);
        EndPaint(window.0, &paint);
    }
}

/// Draws a whole control apart and then shows it at once, so that it is never seen half done.
pub fn draw_at_once(context: usize, area: Rect, draw: impl FnOnce(usize)) {
    const COPY: u32 = 0x00CC_0020;
    const TRANSPARENT: i32 = 1;
    let (width, height) = (area.right, area.bottom);
    // SAFETY: what is created here is deleted here, once nothing uses it.
    unsafe {
        let apart = CreateCompatibleDC(context);
        let bitmap = CreateCompatibleBitmap(context, width, height);
        if apart == 0 || bitmap == 0 {
            draw(context);
        } else {
            let old = SelectObject(apart, bitmap);
            SetBkMode(apart, TRANSPARENT);
            draw(apart);
            BitBlt(context, 0, 0, width, height, apart, 0, 0, COPY);
            SelectObject(apart, old);
        }
        DeleteObject(bitmap);
        DeleteDC(apart);
    }
}

/// Up to two lines, centered, which start at the top.
pub fn draw_wrapped(context: usize, font: usize, text: &str, mut area: Rect) {
    /// `DT_CENTER`, `DT_WORDBREAK`, `DT_EDITCONTROL`, `DT_NOPREFIX` and `DT_END_ELLIPSIS`.
    const FLAGS: u32 = 0x1 | 0x10 | 0x2000 | 0x800 | 0x8000;
    let text = wide(text);
    // SAFETY: the text ends in a null.
    unsafe {
        let old = SelectObject(context, font);
        DrawTextW(context, text.as_ptr(), -1, &mut area, FLAGS);
        SelectObject(context, old);
    }
}

/// The font of a control.
pub fn font_of(control: Window) -> usize {
    control.send(wm::GET_FONT, 0, 0) as usize
}

/// A drawing of the icon font, with height in pixels, in the middle of a place.
pub fn icon_font_text(context: usize, drawing: char, height: i32, area: Rect) {
    let font = icon_font(height);
    draw_text(context, font, &drawing.to_string(), area, true);
    // SAFETY: nobody else uses it.
    unsafe { DeleteObject(font) };
}

/// The dotted line that says where the keyboard is.
pub fn focus_mark(context: usize, area: Rect) {
    // SAFETY: the pointer is valid during the call.
    unsafe { DrawFocusRect(context, &area) };
}

/// Pixels of `0xRRGGBB`, with the rows from top to bottom.
pub fn draw_pixels(
    context: usize,
    (x, y): (i32, i32),
    (width, height): (i32, i32),
    pixels: &[u32],
) {
    if pixels.len() != (width * height) as usize {
        return;
    }
    let header = BitmapHeader {
        size: size_of::<BitmapHeader>() as u32,
        width,
        height: -height,
        planes: 1,
        depth: 32,
        rest: [0; 6],
    };
    let (across, down) = (width as u32, height as u32);
    let bits = pixels.as_ptr();
    // SAFETY: there are as many pixels as the header says.
    unsafe { SetDIBitsToDevice(context, x, y, across, down, 0, 0, 0, down, bits, &header, 0) };
}

/// The numbers of the pointers of the system, in the order of `look::POINTERS`.
const POINTERS: [usize; crate::look::POINTERS.len()] = [
    32512, 32651, 32650, 32514, 32515, 32513, 32648, 32645, 32644, 32642, 32643, 32646, 32649,
];

/// The pointer of a file, or the one of the system with that number if it has none.
pub fn draw_pointer(context: usize, file: &str, which: usize, (x, y): (i32, i32), side: i32) {
    const NORMAL: u32 = 3;
    // SAFETY: the path ends in a null, and only the one that has been loaded here is deleted.
    unsafe {
        let own = match file {
            "" => 0,
            file => LoadCursorFromFileW(wide(file).as_ptr()),
        };
        let pointer = match own {
            0 => LoadCursorW(0, POINTERS[which]),
            own => own,
        };
        DrawIconEx(context, x, y, pointer, side, side, 0, 0, NORMAL);
        if own != 0 {
            DestroyCursor(own);
        }
    }
}

/// A list of images of that size, without any.
pub fn new_images(width: i32, height: i32) -> usize {
    const WITH_ALPHA: u32 = 0x20;
    // SAFETY: it carries no pointers.
    unsafe { ImageList_Create(width, height, WITH_ALPHA, 1, 0) }
}

pub fn delete_images(images: usize) {
    if images != 0 {
        // SAFETY: nobody uses it any more.
        unsafe { ImageList_Destroy(images) };
    }
}

/// The brush of a color, which lasts until another one is asked for.
pub fn brush_of(color: u32) -> usize {
    thread_local! {
        static LAST: std::cell::Cell<(u32, usize)> = const { std::cell::Cell::new((0, 0)) };
    }
    let (old_color, old) = LAST.get();
    if old != 0 && old_color == color {
        return old;
    }
    // SAFETY: the old one is only used while a control is painted.
    unsafe {
        let brush = CreateSolidBrush(color);
        LAST.set((color, brush));
        if old != 0 {
            DeleteObject(old);
        }
        brush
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
        // How white each pixel is says how opaque it is. The color goes already multiplied by it,
        // except in windrost, which does it.
        let is_multiplied = !crate::system::is_mi_os();
        for at in 0..(side * side) as usize {
            let pixel = bits.add(at);
            let alpha = *pixel >> 8 & 0xFF;
            let by = if is_multiplied { alpha } else { 0xFF };
            let part = |shift: u32| ((color >> shift & 0xFF) * by / 255) << shift;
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
