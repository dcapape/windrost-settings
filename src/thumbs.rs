//! Small copies of the pictures. They are made on another thread, because a big one takes long, and
//! are kept while the window is open.

use crate::native::{Window, find_in, wide, wm};
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The file and the size in pixels of its copy.
type Key = (String, i32, i32);

/// The rows from top to bottom, of `0xRRGGBB`.
pub type Pixels = Arc<Vec<u32>>;

#[derive(Default)]
struct Shared {
    /// Nothing if it is not a picture that can be read.
    done: HashMap<Key, Option<Pixels>>,
    /// The first one is being made.
    waiting: Vec<Key>,
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);

fn shared<T>(with: impl FnOnce(&mut Shared) -> T) -> T {
    let mut shared: MutexGuard<_> = SHARED.lock().unwrap_or_else(PoisonError::into_inner);
    with(shared.get_or_insert_default())
}

/// The copy of a picture that fills that size, if it is ready. If not, `window` is told when it is.
pub fn get(window: Window, path: &str, (width, height): (i32, i32)) -> Option<Pixels> {
    let key = (path.to_owned(), width, height);
    let (found, is_first) = shared(|shared| {
        if let Some(done) = shared.done.get(&key) {
            return (done.clone(), false);
        }
        if shared.waiting.contains(&key) {
            return (None, false);
        }
        shared.waiting.push(key);
        (None, shared.waiting.len() == 1)
    });
    if is_first {
        let window = window.0;
        std::thread::spawn(move || work(Window(window)));
    }
    found
}

/// Makes those that are waiting, until there are none.
fn work(window: Window) {
    let library = Library::start();
    while let Some(key) = shared(|shared| shared.waiting.first().cloned()) {
        let (path, width, height) = &key;
        let made = library.as_ref();
        let made = made.and_then(|library| library.reduce(path, *width, *height));
        let is_last = shared(|shared| {
            shared.done.insert(key, made.map(Arc::new));
            shared.waiting.remove(0);
            shared.waiting.is_empty()
        });
        window.post(wm::THUMBNAIL, 0, 0);
        // Whoever asks from now on starts another one.
        if is_last {
            break;
        }
    }
}

/// Where a picture goes and its size, so that it fills the place without being stretched.
fn cover((width, height): (i32, i32), (own_width, own_height): (u32, u32)) -> [i32; 4] {
    let (own_width, own_height) = (f64::from(own_width.max(1)), f64::from(own_height.max(1)));
    let scale = (f64::from(width) / own_width).max(f64::from(height) / own_height);
    let new_width = (own_width * scale).round() as i32;
    let new_height = (own_height * scale).round() as i32;
    let (x, y) = ((width - new_width) / 2, (height - new_height) / 2);
    [x, y, new_width, new_height]
}

type Handle = *mut c_void;

type Open = unsafe extern "system" fn(*const u16, *mut Handle) -> i32;
type New = unsafe extern "system" fn(i32, i32, i32, i32, *const u8, *mut Handle) -> i32;
type Measure = unsafe extern "system" fn(Handle, *mut u32) -> i32;
type Canvas = unsafe extern "system" fn(Handle, *mut Handle) -> i32;
type SetNumber = unsafe extern "system" fn(Handle, i32) -> i32;
type Draw = unsafe extern "system" fn(Handle, Handle, i32, i32, i32, i32) -> i32;
type Close = unsafe extern "system" fn(Handle) -> i32;

/// The functions of `gdiplus.dll`. It is only loaded when there is a picture to show.
struct Library {
    open: Open,
    new: New,
    width: Measure,
    height: Measure,
    canvas: Canvas,
    quality: SetNumber,
    draw: Draw,
    end_canvas: Close,
    close: Close,
}

/// `PixelFormat32bppRGB`.
const RGB: i32 = 0x2_2009;

impl Library {
    fn start() -> Option<Self> {
        /// `GdiplusStartupInput`.
        #[repr(C)]
        struct Input {
            version: u32,
            debug: usize,
            no_thread: i32,
            no_codecs: i32,
        }
        type Start = unsafe extern "system" fn(*mut usize, *const Input, *mut c_void) -> i32;
        /// A function with its type.
        macro_rules! function {
            ($name:literal, $type:ty) => {{
                let address = find_in("gdiplus.dll", $name)?;
                // SAFETY: it is the type of that function.
                unsafe { std::mem::transmute::<*const c_void, $type>(address) }
            }};
        }
        let start = function!(c"GdiplusStartup", Start);
        let input = Input {
            version: 1,
            debug: 0,
            no_thread: 0,
            no_codecs: 0,
        };
        let mut token = 0;
        // SAFETY: the pointers are valid. It stays started until the program ends.
        let status = unsafe { start(&mut token, &input, null_mut()) };
        if status != 0 {
            return None;
        }
        Some(Self {
            open: function!(c"GdipCreateBitmapFromFile", Open),
            new: function!(c"GdipCreateBitmapFromScan0", New),
            width: function!(c"GdipGetImageWidth", Measure),
            height: function!(c"GdipGetImageHeight", Measure),
            canvas: function!(c"GdipGetImageGraphicsContext", Canvas),
            quality: function!(c"GdipSetInterpolationMode", SetNumber),
            draw: function!(c"GdipDrawImageRectI", Draw),
            end_canvas: function!(c"GdipDeleteGraphics", Close),
            close: function!(c"GdipDisposeImage", Close),
        })
    }

    fn reduce(&self, path: &str, width: i32, height: i32) -> Option<Vec<u32>> {
        /// `InterpolationModeHighQualityBicubic`.
        const BEST: i32 = 7;
        let path = wide(path);
        let mut pixels = vec![0_u32; (width * height) as usize];
        let (mut picture, mut copy, mut canvas) = (null_mut(), null_mut(), null_mut());
        let mut size = (0, 0);
        // SAFETY: the path ends in a null, `pixels` has the size that is given and lasts longer than
        // the picture that writes in it, and everything that is opened is closed.
        let status = unsafe {
            let mut status = (self.open)(path.as_ptr(), &mut picture);
            if status != 0 {
                return None;
            }
            (self.width)(picture, &mut size.0);
            (self.height)(picture, &mut size.1);
            let bytes = pixels.as_mut_ptr().cast::<u8>();
            status = (self.new)(width, height, 4 * width, RGB, bytes, &mut copy);
            if status == 0 {
                status = (self.canvas)(copy, &mut canvas);
            }
            if status == 0 {
                (self.quality)(canvas, BEST);
                let [x, y, new_width, new_height] = cover((width, height), size);
                status = (self.draw)(canvas, picture, x, y, new_width, new_height);
                (self.end_canvas)(canvas);
            }
            if !copy.is_null() {
                (self.close)(copy);
            }
            (self.close)(picture);
            status
        };
        (status == 0).then_some(pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::cover;

    #[test]
    fn pictures_fill_their_place() {
        assert_eq!(cover((96, 54), (1920, 1080)), [0, 0, 96, 54]);
        // Taller, and wider: what does not fit is left out on both sides.
        assert_eq!(cover((100, 50), (100, 100)), [0, -25, 100, 100]);
        assert_eq!(cover((100, 50), (400, 100)), [-50, 0, 200, 50]);
        assert_eq!(cover((10, 10), (0, 0)), [0, 0, 10, 10]);
    }
}
