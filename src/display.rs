//! What the system says about its screens, and how it is changed: with the functions that Windows and
//! windrost share, except for the colors, which each one has in its own way.

use crate::native::{find_in, local_time, until_null, wide};
use std::ffi::c_void;
use std::ptr::{null, null_mut};

/// `DEVMODEW`, with the part of the screens.
#[repr(C)]
#[derive(Clone, Copy)]
struct Description {
    device: [u16; 32],
    version: [u16; 2],
    size: u16,
    extra: u16,
    fields: u32,
    place: [i32; 2],
    turn: u32,
    stretch: u32,
    printing: [i16; 5],
    form: [u16; 32],
    dots: u16,
    bits: u32,
    width: u32,
    height: u32,
    flags: u32,
    hertz: u32,
    rest: [u32; 8],
}

const _: () = assert!(size_of::<Description>() == 220);

/// `DISPLAY_DEVICEW`.
#[repr(C)]
struct Device {
    size: u32,
    name: [u16; 32],
    description: [u16; 128],
    flags: u32,
    id: [u16; 128],
    key: [u16; 128],
}

#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn ChangeDisplaySettingsExW(
        device: *const u16,
        mode: *const Description,
        window: usize,
        flags: u32,
        parameter: usize,
    ) -> i32;
    fn EnumDisplayDevicesW(adapter: *const u16, index: u32, device: *mut Device, flags: u32)
    -> i32;
    fn EnumDisplaySettingsExW(
        device: *const u16,
        mode: u32,
        target: *mut Description,
        flags: u32,
    ) -> i32;
}

#[derive(Clone, PartialEq)]
pub struct Screen {
    /// Such as `\\.\DISPLAY1`.
    device: String,
    pub name: String,
    pub card: String,
    is_main: bool,
}

/// A size, as it is seen, with its quarter turns and how many times a second it is drawn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mode {
    pub width: u32,
    pub height: u32,
    pub turn: u32,
    pub hertz: u32,
}

fn device(adapter: Option<&str>, index: u32) -> Option<Device> {
    // SAFETY: it is made only of numbers.
    let mut device: Device = unsafe { std::mem::zeroed() };
    device.size = size_of::<Device>() as u32;
    let adapter = adapter.map(wide);
    let adapter = adapter.as_ref().map_or(null(), |name| name.as_ptr());
    // SAFETY: the name ends in a null, and the structure says its size.
    let found = unsafe { EnumDisplayDevicesW(adapter, index, &mut device, 0) };
    (found != 0).then_some(device)
}

/// Those that are in use, the main one first.
pub fn screens() -> Vec<Screen> {
    const IN_USE: u32 = 1;
    const MAIN: u32 = 4;
    let cards = (0..).map_while(|index| device(None, index));
    let used = cards.filter(|card| card.flags & IN_USE != 0);
    let mut screens: Vec<Screen> = used
        .map(|card| {
            let name = until_null(&card.name);
            let monitor = device(Some(&name), 0);
            Screen {
                name: monitor.map_or(String::new(), |one| until_null(&one.description)),
                card: until_null(&card.description),
                is_main: card.flags & MAIN != 0,
                device: name,
            }
        })
        .collect();
    screens.sort_by_key(|screen| !screen.is_main);
    screens
}

/// Why a mode cannot be set.
fn problem(code: i32) -> &'static str {
    match code {
        1 => "Hay que reiniciar el equipo para usar ese modo.",
        -2 => "La pantalla no admite ese modo.",
        -3 => "No se puede guardar.",
        _ => "La tarjeta gráfica no puede cambiar a ese modo.",
    }
}

impl Screen {
    fn describe(&self, index: u32) -> Option<Description> {
        // SAFETY: it is made only of numbers.
        let mut mode: Description = unsafe { std::mem::zeroed() };
        mode.size = size_of::<Description>() as u16;
        // SAFETY: the name ends in a null, and the structure says its size.
        let found =
            unsafe { EnumDisplaySettingsExW(wide(&self.device).as_ptr(), index, &mut mode, 0) };
        (found != 0).then_some(mode)
    }

    pub fn mode(&self) -> Option<Mode> {
        const CURRENT: u32 = u32::MAX;
        self.describe(CURRENT).as_ref().map(Mode::of)
    }

    /// Those with all the colors, turned like the current one: the largest first.
    pub fn modes(&self) -> Vec<Mode> {
        let all = (0..).map_while(|index| self.describe(index));
        let mut modes: Vec<Mode> = all
            .filter(|mode| mode.bits == 32)
            .map(|mode| Mode::of(&mode))
            .collect();
        modes.sort_by_key(|mode| std::cmp::Reverse((mode.width, mode.height, mode.hertz)));
        modes.dedup_by_key(|mode| (mode.width, mode.height, mode.hertz));
        modes
    }

    /// Sets a mode, only for now or also for the next times.
    pub fn set(&self, mode: Mode, is_kept: bool) -> Result<(), String> {
        const TURN_SIZE_AND_HERTZ: u32 = 0x80 | 0x8_0000 | 0x10_0000 | 0x40_0000;
        const SAVE: u32 = 1;
        let gone = || String::from("Esa pantalla ya no está.");
        let mut wanted = self.describe(u32::MAX).ok_or_else(gone)?;
        wanted.fields = TURN_SIZE_AND_HERTZ;
        (wanted.width, wanted.height) = (mode.width, mode.height);
        (wanted.turn, wanted.hertz) = (mode.turn, mode.hertz);
        let flags = if is_kept { SAVE } else { 0 };
        // SAFETY: the name ends in a null, and the structure says its size.
        let code =
            unsafe { ChangeDisplaySettingsExW(wide(&self.device).as_ptr(), &wanted, 0, flags, 0) };
        match code {
            0 => Ok(()),
            code => Err(problem(code).into()),
        }
    }
}

impl Mode {
    fn of(mode: &Description) -> Self {
        Self {
            width: mode.width,
            height: mode.height,
            turn: mode.turn,
            hertz: mode.hertz,
        }
    }

    /// The same one with other quarter turns.
    pub fn turned(self, turn: u32) -> Self {
        let (width, height) = match (self.turn + turn) % 2 {
            0 => (self.width, self.height),
            _ => (self.height, self.width),
        };
        Self {
            width,
            height,
            turn,
            ..self
        }
    }
}

/// The colors the screen of windrost is shown with, as in its `comun::window::DisplayColors`.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Colors {
    /// This one, the warmth and the strength of the tint are percentages.
    pub brightness: u32,
    pub is_warm: u32,
    pub warmth: u32,
    pub is_scheduled: u32,
    /// Minutes of the day.
    pub start: u32,
    pub end: u32,
    pub is_tinted: u32,
    /// `0xRRGGBB`.
    pub tint: u32,
    pub tint_strength: u32,
}

impl Colors {
    /// Nothing outside windrost.
    pub fn read() -> Option<Self> {
        type Get = unsafe extern "system" fn(*mut Colors) -> i32;
        let address = find_in("user32.dll", c"MiosGetDisplayColors")?;
        let mut colors = Self::default();
        // SAFETY: it is the type of that function.
        let done = unsafe { std::mem::transmute::<*const c_void, Get>(address)(&mut colors) };
        (done != 0).then_some(colors)
    }

    /// Changes only some of them: the others may have been changed somewhere else.
    pub fn change(change: impl FnOnce(&mut Self)) {
        type Set = unsafe extern "system" fn(*const Colors) -> i32;
        let set = find_in("user32.dll", c"MiosSetDisplayColors");
        if let (Some(address), Some(mut colors)) = (set, Self::read()) {
            change(&mut colors);
            // SAFETY: it is the type of that function.
            unsafe { std::mem::transmute::<*const c_void, Set>(address)(&colors) };
        }
    }

    /// Turns the night light on or off, as it should be at this time if it has hours.
    pub fn follow_hours(&mut self) {
        let now = local_time();
        if self.is_scheduled != 0 {
            self.is_warm = self
                .is_night(u32::from(now.hour) * 60 + u32::from(now.minute))
                .into();
        }
    }

    fn is_night(&self, minute: u32) -> bool {
        match self.start <= self.end {
            true => (self.start..self.end).contains(&minute),
            false => minute >= self.start || minute < self.end,
        }
    }
}

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CloseHandle(handle: usize) -> i32;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        security: *const c_void,
        disposition: u32,
        flags: u32,
        template: usize,
    ) -> usize;
    fn DeviceIoControl(
        device: usize,
        code: u32,
        input: *const c_void,
        input_size: u32,
        output: *mut c_void,
        output_size: u32,
        returned: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    fn GetSystemPowerStatus(status: *mut [u8; 12]) -> i32;
}

/// The brightness of the screen: the one of windrost, or in Windows the one of a laptop, which is
/// asked of its panel.
pub enum Brightness {
    Own,
    Panel { device: usize, levels: Vec<u8> },
}

/// The percentage that windrost does not go below.
const DARKEST: i32 = 10;

impl Brightness {
    pub fn open() -> Option<Self> {
        const SUPPORTED: u32 = 0x23_0494;
        const READ_AND_WRITE: u32 = 0xC000_0000;
        const SHARED: u32 = 3;
        const EXISTING: u32 = 3;
        if crate::system::is_mi_os() {
            return Colors::read().map(|_| Self::Own);
        }
        let name = wide(r"\\.\LCD");
        let mut levels = vec![0_u8; 256];
        let mut count = 0;
        // SAFETY: the name ends in a null, and the room of the answer is given.
        unsafe {
            let device = CreateFileW(
                name.as_ptr(),
                READ_AND_WRITE,
                SHARED,
                null(),
                EXISTING,
                0,
                0,
            );
            if device == usize::MAX {
                return None;
            }
            let (target, room) = (levels.as_mut_ptr().cast(), levels.len() as u32);
            DeviceIoControl(
                device,
                SUPPORTED,
                null(),
                0,
                target,
                room,
                &mut count,
                null_mut(),
            );
            levels.truncate(count as usize);
            let panel = Self::Panel { device, levels };
            // Without any, the panel does not let its light be changed.
            (count > 0).then_some(panel)
        }
    }

    pub fn darkest(&self) -> i32 {
        match self {
            Self::Own => DARKEST,
            Self::Panel { .. } => 0,
        }
    }

    pub fn level(&self) -> i32 {
        const QUERY: u32 = 0x23_0498;
        let Self::Panel { device, .. } = self else {
            return Colors::read().map_or(100, |colors| colors.brightness as i32);
        };
        // `DISPLAY_BRIGHTNESS`: which ones, and the ones plugged in and with the battery.
        let mut now = [0_u8; 3];
        let mut count = 0;
        // SAFETY: the room of the answer is given.
        unsafe {
            let target = now.as_mut_ptr().cast();
            DeviceIoControl(*device, QUERY, null(), 0, target, 3, &mut count, null_mut());
        }
        now[if is_on_battery() { 2 } else { 1 }].into()
    }

    pub fn set(&self, level: i32) {
        const SET: u32 = 0x23_049C;
        const PLUGGED: u8 = 1;
        const BATTERY: u8 = 2;
        let Self::Panel { device, levels } = self else {
            let level = level.clamp(DARKEST, 100) as u32;
            return Colors::change(|colors| colors.brightness = level);
        };
        let Some(level) = nearest(levels, level) else {
            return;
        };
        let which = if is_on_battery() { BATTERY } else { PLUGGED };
        let wanted = [which, level, level];
        let mut count = 0;
        // SAFETY: the size of what is given is said.
        unsafe {
            let source = wanted.as_ptr().cast();
            DeviceIoControl(
                *device,
                SET,
                source,
                3,
                null_mut(),
                0,
                &mut count,
                null_mut(),
            );
        }
    }
}

impl Drop for Brightness {
    fn drop(&mut self) {
        if let Self::Panel { device, .. } = self {
            // SAFETY: nobody else has it.
            unsafe { CloseHandle(*device) };
        }
    }
}

fn is_on_battery() -> bool {
    let mut status = [0; 12];
    // SAFETY: it is the size of `SYSTEM_POWER_STATUS`, and the first one says it.
    unsafe { GetSystemPowerStatus(&mut status) != 0 && status[0] == 0 }
}

/// The panels only have some levels.
fn nearest(levels: &[u8], wanted: i32) -> Option<u8> {
    let far = |&&level: &&u8| (i32::from(level) - wanted).abs();
    levels.iter().min_by_key(far).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning() {
        let mode = Mode {
            width: 1920,
            height: 1080,
            turn: 0,
            hertz: 60,
        };
        let turned = mode.turned(1);
        assert_eq!((turned.width, turned.height), (1080, 1920));
        assert_eq!(turned.turned(3).width, 1080);
        assert_eq!(turned.turned(2), mode.turned(2));
        assert_eq!(turned.turned(0), mode);
    }

    #[test]
    fn nights() {
        let mut colors = Colors {
            start: 21 * 60,
            end: 7 * 60,
            ..Colors::default()
        };
        assert!(colors.is_night(23 * 60) && colors.is_night(0) && !colors.is_night(7 * 60));
        (colors.start, colors.end) = (60, 120);
        assert!(colors.is_night(60) && !colors.is_night(120) && !colors.is_night(0));
    }

    #[test]
    fn levels() {
        assert_eq!(nearest(&[0, 25, 50, 100], 40), Some(50));
        assert_eq!(nearest(&[], 40), None);
    }
}
