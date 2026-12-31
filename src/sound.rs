//! The sound devices, through the COM interfaces that Windows and windrost share. Everything is looked
//! for when a page needs it: loading it with the program would make the window open later.

use crate::native::{find_in, read_wide, until_null};
use std::ffi::c_void;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::sync::OnceLock;

/// `GUID`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Guid(u32, u16, u16, [u8; 8]);

const fn guid(number: u128) -> Guid {
    Guid(
        (number >> 96) as u32,
        (number >> 80) as u16,
        (number >> 64) as u16,
        (number as u64).to_be_bytes(),
    )
}

const ENUMERATOR_CLASS: Guid = guid(0xBCDE0395_E52F_467C_8E3D_C4579291692E);
const ENUMERATOR: Guid = guid(0xA95664D2_9614_4F35_A746_DE8DB63617E6);
const ENDPOINT_VOLUME: Guid = guid(0x5CDF2C82_841E_4546_9722_0CF74078229A);
const SESSION_MANAGER: Guid = guid(0x77AA99A0_1BD6_484F_8BC7_2C654C9A9B6F);
const SESSION_CONTROL: Guid = guid(0xBFB7FF88_7239_4FC9_8FA2_07C950BE9C6D);
const SIMPLE_VOLUME: Guid = guid(0x87CE5498_68D6_44E5_9215_6DA47EF883D8);

/// `PROPERTYKEY`.
#[repr(C)]
struct Key(Guid, u32);

const NAME: Key = Key(guid(0xA45C254E_DF1C_4EFD_8020_67D146A850E0), 14);
const FORMAT: Key = Key(guid(0xF19F064D_082C_4E27_BC73_6882A1BB8E4C), 0);

const IN_PROCESS: u32 = 1;

/// A COM object, which is released when it is no longer used.
struct Object(*mut c_void);

impl Drop for Object {
    fn drop(&mut self) {
        // SAFETY: it is a reference of ours.
        unsafe {
            let release: unsafe extern "system" fn(*mut c_void) -> u32 = self.method(2);
            release(self.0);
        }
    }
}

impl Object {
    /// # Safety
    ///
    /// `T` is the type of the function that its interface has in that place.
    unsafe fn method<T: Copy>(&self, index: usize) -> T {
        const { assert!(size_of::<T>() == size_of::<usize>()) };
        // SAFETY: an object starts with the address of its table.
        unsafe { (*self.0.cast::<*const T>()).add(index).read() }
    }

    /// What a function leaves in its last argument, if it does not fail.
    fn given(work: impl FnOnce(*mut *mut c_void) -> i32) -> Option<Self> {
        let mut object = null_mut();
        (work(&mut object) >= 0 && !object.is_null()).then(|| Self(object))
    }

    fn query(&self, id: &Guid) -> Option<Self> {
        type Query = unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32;
        // SAFETY: all the interfaces start like this.
        Self::given(|target| unsafe { self.method::<Query>(0)(self.0, id, target) })
    }

    /// One of the functions that only give a value.
    ///
    /// # Safety
    ///
    /// The function in that place takes only a pointer to a `T`.
    unsafe fn get<T: Default>(&self, index: usize) -> Option<T> {
        type Get<T> = unsafe extern "system" fn(*mut c_void, *mut T) -> i32;
        let mut value = T::default();
        // SAFETY: the caller guarantees it.
        let status = unsafe { self.method::<Get<T>>(index)(self.0, &mut value) };
        (status >= 0).then_some(value)
    }

    /// One of the functions that give a text, which has to be freed.
    ///
    /// # Safety
    ///
    /// The function in that place takes only a pointer to the text.
    unsafe fn get_text(&self, index: usize) -> Option<String> {
        // SAFETY: the caller guarantees it, and the text ends in a null.
        unsafe {
            let address: usize = self.get(index)?;
            let text = read_wide(address as *const u16);
            free(address);
            Some(text)
        }
    }
}

type Start = unsafe extern "system" fn(usize, u32) -> i32;
type Create =
    unsafe extern "system" fn(*const Guid, *mut c_void, u32, *const Guid, *mut *mut c_void) -> i32;

/// # Safety
///
/// The block was given by a COM function, or is zero.
unsafe fn free(block: usize) {
    type Free = unsafe extern "system" fn(usize);
    if let Some(address) = find_in("ole32.dll", c"CoTaskMemFree") {
        // SAFETY: it is the type of that function, and the caller guarantees the rest.
        unsafe { std::mem::transmute::<*const c_void, Free>(address)(block) };
    }
}

/// `IMMDeviceEnumerator`. The thread that creates it is the one that uses it.
pub struct Devices(Object);

#[derive(Clone, Copy, PartialEq)]
pub enum Flow {
    Output = 0,
    Input = 1,
}

impl Devices {
    pub fn open() -> Option<Self> {
        /// `COINIT_APARTMENTTHREADED` without the old DDE.
        const APARTMENT: u32 = 0x2 | 0x4;
        let start = find_in("ole32.dll", c"CoInitializeEx")?;
        let create = find_in("ole32.dll", c"CoCreateInstance")?;
        // SAFETY: they are the types of those functions. Doing it more than once does no harm, and
        // it ends with the program.
        unsafe {
            std::mem::transmute::<*const c_void, Start>(start)(0, APARTMENT);
            let create = std::mem::transmute::<*const c_void, Create>(create);
            let (class, id) = (&ENUMERATOR_CLASS, &ENUMERATOR);
            Object::given(|target| create(class, null_mut(), IN_PROCESS, id, target)).map(Self)
        }
    }

    /// The one that programs use if nobody tells them otherwise.
    pub fn usual(&self, flow: Flow) -> Option<Device> {
        type Default = unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> i32;
        const CONSOLE: u32 = 0;
        let flow = flow as u32;
        // SAFETY: it is `GetDefaultAudioEndpoint`.
        let device = Object::given(|target| unsafe {
            self.0.method::<Default>(4)(self.0.0, flow, CONSOLE, target)
        });
        device.map(Device)
    }

    /// The names of those that can be used.
    pub fn names(&self, flow: Flow) -> Vec<String> {
        type List = unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut c_void) -> i32;
        type Item = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
        const ACTIVE: u32 = 1;
        // SAFETY: they are `EnumAudioEndpoints`, `GetCount` and `Item`.
        unsafe {
            let list = self.0.method::<List>(3);
            let list = Object::given(|target| list(self.0.0, flow as u32, ACTIVE, target));
            let Some(list) = list else {
                return Vec::new();
            };
            let count: u32 = list.get(3).unwrap_or_default();
            let item = list.method::<Item>(4);
            let devices = (0..count).filter_map(|at| {
                let device = Object::given(|target| item(list.0, at, target))?;
                Device(device).name()
            });
            devices.collect()
        }
    }
}

/// Whether both sides sound the same. Only windrost says so.
pub fn is_mono() -> Option<bool> {
    type Get = unsafe extern "system" fn() -> i32;
    let address = find_in("mmdevapi.dll", c"MiosIsMono")?;
    // SAFETY: it is the type of that function.
    Some(unsafe { std::mem::transmute::<*const c_void, Get>(address)() != 0 })
}

pub fn set_mono(is_mono: bool) {
    type Set = unsafe extern "system" fn(i32) -> i32;
    if let Some(address) = find_in("mmdevapi.dll", c"MiosSetMono") {
        // SAFETY: it is the type of that function.
        unsafe { std::mem::transmute::<*const c_void, Set>(address)(is_mono.into()) };
    }
}

/// `IMMDevice`.
pub struct Device(Object);

/// `PROPVARIANT`: the kind, and a pointer or a size and a pointer.
#[repr(C)]
#[derive(Default)]
struct Value {
    kind: u16,
    rest: [u16; 3],
    data: [usize; 2],
}

impl Device {
    /// It is different for each device, and always the same one.
    pub fn identifier(&self) -> Option<String> {
        // SAFETY: it is `GetId`.
        unsafe { self.0.get_text(5) }
    }

    fn activate(&self, id: &Guid) -> Option<Object> {
        type Activate = unsafe extern "system" fn(
            *mut c_void,
            *const Guid,
            u32,
            *const c_void,
            *mut *mut c_void,
        ) -> i32;
        // SAFETY: it is `Activate`.
        Object::given(|target| unsafe {
            self.0.method::<Activate>(3)(self.0.0, id, IN_PROCESS, null(), target)
        })
    }

    pub fn volume(&self) -> Option<Volume> {
        self.activate(&ENDPOINT_VOLUME).map(Volume)
    }

    /// What `read` makes of a property.
    fn property<T>(&self, key: &Key, read: impl FnOnce(&Value) -> Option<T>) -> Option<T> {
        type Open = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
        type Get = unsafe extern "system" fn(*mut c_void, *const Key, *mut Value) -> i32;
        type Clear = unsafe extern "system" fn(*mut Value) -> i32;
        const READ: u32 = 0;
        let clear = find_in("ole32.dll", c"PropVariantClear")?;
        // SAFETY: they are `OpenPropertyStore`, `GetValue` and the type of that function.
        unsafe {
            let open = self.0.method::<Open>(4);
            let store = Object::given(|target| open(self.0.0, READ, target))?;
            let mut value = Value::default();
            if store.method::<Get>(5)(store.0, key, &mut value) < 0 {
                return None;
            }
            let result = read(&value);
            std::mem::transmute::<*const c_void, Clear>(clear)(&mut value);
            result
        }
    }

    pub fn name(&self) -> Option<String> {
        const TEXT: u16 = 31;
        self.property(&NAME, |value| {
            // SAFETY: of that kind, it is a text that ends in a null.
            (value.kind == TEXT).then(|| unsafe { read_wide(value.data[0] as *const u16) })
        })
    }

    /// Channels, bits of each sample and samples per second of what the card is given.
    pub fn format(&self) -> Option<(u16, u16, u32)> {
        const BYTES: u16 = 65;
        /// `WAVEFORMATEX` without what comes after the bits.
        const SIZE: usize = 16;
        self.property(&FORMAT, |value| {
            let [size, address] = value.data;
            if value.kind != BYTES || (size as u32 as usize) < SIZE || address == 0 {
                return None;
            }
            // SAFETY: it has at least that size.
            let bytes = unsafe { (address as *const [u8; SIZE]).read() };
            let half = |at: usize| u16::from_le_bytes([bytes[at], bytes[at + 1]]);
            let rate = u32::from(half(4)) | u32::from(half(6)) << 16;
            Some((half(2), half(14), rate))
        })
    }

    /// The programs that have something open to sound through it.
    pub fn sessions(&self) -> Vec<Session> {
        type Item = unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32;
        type List = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
        let Some(manager) = self.activate(&SESSION_MANAGER) else {
            return Vec::new();
        };
        // SAFETY: they are `GetSessionEnumerator`, `GetCount` and `GetSession`.
        unsafe {
            let list = manager.method::<List>(5);
            let Some(list) = Object::given(|target| list(manager.0, target)) else {
                return Vec::new();
            };
            let count = list.get::<i32>(3).unwrap_or_default();
            let item = list.method::<Item>(4);
            let each = (0..count).filter_map(|at| {
                let session = Object::given(|target| item(list.0, at, target))?;
                Session::read(&session)
            });
            each.collect()
        }
    }
}

/// `IAudioEndpointVolume`.
pub struct Volume(Object);

type Set<T> = unsafe extern "system" fn(*mut c_void, T, *const Guid) -> i32;

// SAFETY of this block: they are its functions, in the order of its table.
impl Volume {
    /// From zero to one.
    pub fn level(&self) -> f32 {
        unsafe { self.0.get(9) }.unwrap_or_default()
    }

    fn set_level(&self, level: f32) {
        unsafe { self.0.method::<Set<f32>>(7)(self.0.0, level, null()) };
    }

    pub fn is_muted(&self) -> bool {
        unsafe { self.0.get::<i32>(15) }.unwrap_or_default() != 0
    }

    pub fn mute(&self, muted: bool) {
        unsafe { self.0.method::<Set<i32>>(14)(self.0.0, muted.into(), null()) };
    }

    /// Those of the left and the right, if there are only those two.
    pub fn sides(&self) -> Option<[f32; 2]> {
        type Get = unsafe extern "system" fn(*mut c_void, u32, *mut f32) -> i32;
        if unsafe { self.0.get::<u32>(5) } != Some(2) {
            return None;
        }
        let mut sides = [0.0; 2];
        for (side, level) in (0..).zip(&mut sides) {
            if unsafe { self.0.method::<Get>(13)(self.0.0, side, level) } < 0 {
                return None;
            }
        }
        Some(sides)
    }

    /// With one side quieter than the other if `balance`, from minus one to one, is not zero.
    pub fn set(&self, level: f32, balance: Option<f32>) {
        type SetSide = unsafe extern "system" fn(*mut c_void, u32, f32, *const Guid) -> i32;
        let Some(balance) = balance else {
            return self.set_level(level);
        };
        for (side, level) in (0..).zip(sides(level, balance)) {
            unsafe { self.0.method::<SetSide>(11)(self.0.0, side, level, null()) };
        }
    }
}

fn sides(level: f32, balance: f32) -> [f32; 2] {
    [
        level * (1.0 - balance.max(0.0)),
        level * (1.0 + balance.min(0.0)),
    ]
}

/// The opposite of `sides`. In silence it is not known.
pub fn balance([left, right]: [f32; 2]) -> Option<f32> {
    match left.max(right) {
        0.0 => None,
        loudest => Some((right - left) / loudest),
    }
}

/// How one program sounds: `ISimpleAudioVolume`.
pub struct Session {
    /// Zero for the sounds of the system.
    pub process: u32,
    pub name: String,
    volume: Object,
}

// SAFETY of this block: they are its functions, in the order of its table.
impl Session {
    fn read(session: &Object) -> Option<Self> {
        type Ask = unsafe extern "system" fn(*mut c_void) -> i32;
        const EXPIRED: u32 = 2;
        let control = session.query(&SESSION_CONTROL)?;
        let volume = session.query(&SIMPLE_VOLUME)?;
        unsafe {
            if control.get::<u32>(3)? == EXPIRED {
                return None;
            }
            let is_system = control.method::<Ask>(15)(control.0) == 0;
            // With several processes it gives one of them, and a success that is not the usual one.
            let process = if is_system { 0 } else { control.get(14)? };
            let name = match is_system {
                true => "Sonidos del sistema".into(),
                false => {
                    // Those that start like that are in a file.
                    let given = control
                        .get_text(4)
                        .filter(|name| !name.trim().is_empty() && !name.starts_with('@'));
                    given.or_else(|| program(process))?
                }
            };
            Some(Self {
                process,
                name,
                volume,
            })
        }
    }

    pub fn level(&self) -> f32 {
        unsafe { self.volume.get(4) }.unwrap_or_default()
    }

    pub fn set_level(&self, level: f32) {
        unsafe { self.volume.method::<Set<f32>>(3)(self.volume.0, level, null()) };
    }

    pub fn is_muted(&self) -> bool {
        unsafe { self.volume.get::<i32>(6) }.unwrap_or_default() != 0
    }

    pub fn mute(&self, muted: bool) {
        unsafe { self.volume.method::<Set<i32>>(5)(self.volume.0, muted.into(), null()) };
    }
}

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CloseHandle(handle: usize) -> i32;
    fn OpenProcess(access: u32, inherit: i32, process: u32) -> usize;
    fn QueryFullProcessImageNameW(
        process: usize,
        flags: u32,
        name: *mut u16,
        size: *mut u32,
    ) -> i32;
}

/// The name of the program of a process, without the extension.
fn program(process: u32) -> Option<String> {
    const LIMITED_INFORMATION: u32 = 0x1000;
    let mut path = [0; 1024];
    let mut size = path.len() as u32;
    // SAFETY: the room of the text is given, and the handle is ours.
    let done = unsafe {
        let handle = OpenProcess(LIMITED_INFORMATION, 0, process);
        if handle == 0 {
            return None;
        }
        let done = QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut size);
        CloseHandle(handle);
        done
    };
    if done == 0 {
        return None;
    }
    let path = until_null(&path);
    let name = Path::new(&path).file_stem()?;
    Some(name.to_string_lossy().into_owned())
}

/// Plays a note on the left and then another one on the right, without waiting for them.
pub fn test() {
    type Play = unsafe extern "system" fn(*const u8, usize, u32) -> i32;
    const IN_MEMORY: u32 = 0x4;
    const ASYNCHRONOUS: u32 = 0x1;
    const NO_DEFAULT: u32 = 0x2;
    static NOTES: OnceLock<Vec<u8>> = OnceLock::new();
    let notes = NOTES.get_or_init(notes);
    if let Some(address) = find_in("winmm.dll", c"PlaySoundW") {
        // SAFETY: it is the type of that function, and the notes are never freed.
        unsafe {
            let play = std::mem::transmute::<*const c_void, Play>(address);
            play(notes.as_ptr(), 0, IN_MEMORY | ASYNCHRONOUS | NO_DEFAULT);
        }
    }
}

/// A `.wav` file with 16 bits.
fn notes() -> Vec<u8> {
    const RATE: u32 = 48_000;
    const FRAMES: u32 = RATE * 6 / 10;
    const LOUD: f32 = 9000.0;
    /// How long it takes to come and to go, so that it does not click.
    const EDGE: f32 = 0.02 * RATE as f32;
    let size = 2 * FRAMES * 4;
    let mut file = Vec::with_capacity(44 + size as usize);
    file.extend(b"RIFF");
    file.extend((36 + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend([1_u16, 2].into_iter().flat_map(u16::to_le_bytes));
    file.extend([RATE, RATE * 4].into_iter().flat_map(u32::to_le_bytes));
    file.extend([4_u16, 16].into_iter().flat_map(u16::to_le_bytes));
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    for (side, pitch) in [523.25_f32, 659.25].into_iter().enumerate() {
        for at in 0..FRAMES {
            let edge = (at.min(FRAMES - at) as f32 / EDGE).min(1.0);
            let turn = at as f32 / RATE as f32 * pitch * std::f32::consts::TAU;
            let mut frame = [0; 2];
            frame[side] = (turn.sin() * edge * LOUD) as i16;
            file.extend(frame.into_iter().flat_map(i16::to_le_bytes));
        }
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balance_goes_and_comes_back() {
        assert_eq!(sides(0.5, 0.0), [0.5, 0.5]);
        assert_eq!(sides(0.5, 1.0), [0.0, 0.5]);
        assert_eq!(sides(0.5, -0.5), [0.5, 0.25]);
        assert_eq!(balance([0.5, 0.25]), Some(-0.5));
        assert_eq!(balance([0.0, 0.5]), Some(1.0));
        assert_eq!(balance([0.0, 0.0]), None);
    }

    #[test]
    fn the_file_of_the_notes() {
        let file = notes();
        let size = u32::from_le_bytes(file[4..8].try_into().unwrap());
        assert_eq!(size as usize + 8, file.len());
        // At first only the left one, and then only the right one.
        let frames = file[44..].as_chunks::<4>().0;
        let (first, second) = frames.split_at(frames.len() / 2);
        assert!(first.iter().all(|frame| frame[2..] == [0; 2]));
        assert!(second.iter().all(|frame| frame[..2] == [0; 2]));
        assert!(first.iter().any(|frame| frame[..2] != [0; 2]));
    }
}
