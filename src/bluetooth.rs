//! Bluetooth, through `bluetoothapis.dll`. What Windows only lets its own window do, which is turning
//! the radio on and connecting, windrost gives with functions of its own.

use crate::native::{Window, find_function, find_in, until_null, wm};
use std::ffi::{CStr, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

const DLL: &str = "bluetoothapis.dll";

/// `BLUETOOTH_DEVICE_INFO`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Record {
    size: u32,
    address: u64,
    class: u32,
    is_connected: i32,
    is_remembered: i32,
    is_authenticated: i32,
    times: [[u16; 8]; 2],
    name: [u16; 248],
}

impl Record {
    fn new(address: u64) -> Self {
        Self {
            size: size_of::<Self>() as u32,
            address,
            class: 0,
            is_connected: 0,
            is_remembered: 0,
            is_authenticated: 0,
            times: [[0; 8]; 2],
            name: [0; 248],
        }
    }
}

/// `BLUETOOTH_RADIO_INFO`.
#[repr(C)]
struct RadioRecord {
    size: u32,
    address: u64,
    name: [u16; 248],
    class: u32,
    others: [u16; 2],
}

/// `BLUETOOTH_DEVICE_SEARCH_PARAMS`.
#[repr(C)]
struct Search {
    size: u32,
    with_authenticated: i32,
    with_remembered: i32,
    with_unknown: i32,
    with_connected: i32,
    is_new: i32,
    timeout: u8,
    radio: usize,
}

/// `BLUETOOTH_AUTHENTICATION_CALLBACK_PARAMS`.
#[repr(C)]
struct Asked {
    device: Record,
    method: u32,
    abilities: u32,
    requirements: u32,
    number: u32,
}

/// `BLUETOOTH_AUTHENTICATE_RESPONSE`.
#[repr(C)]
struct Response {
    address: u64,
    method: u32,
    value: [u8; 32],
    is_refused: u8,
}

const _: () = assert!(size_of::<Record>() == 560 && size_of::<RadioRecord>() == 520);
const _: () = assert!(size_of::<Asked>() == 576 && size_of::<Response>() == 48);

fn function<T: Copy>(name: &CStr) -> Option<T> {
    let address = find_in(DLL, name)?;
    // SAFETY: whoever asks for it knows what it takes, as it is written in the documentation.
    Some(unsafe { std::mem::transmute_copy(&address) })
}

fn own<T: Copy>(name: &CStr) -> Option<T> {
    let address = find_function(name)?;
    // SAFETY: same as above, with those of windrost.
    Some(unsafe { std::mem::transmute_copy(&address) })
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Power {
    /// There is no radio. In Windows it may also be off.
    Missing,
    Off,
    Starting,
    On,
    Broken,
}

pub fn power() -> Power {
    type Get = unsafe extern "system" fn() -> u32;
    if let Some(get) = own::<Get>(c"MiosGetBluetooth") {
        // SAFETY: it has no requirements.
        return match unsafe { get() } {
            0 => Power::Missing,
            1 => Power::Off,
            2 => Power::Starting,
            3 => Power::On,
            _ => Power::Broken,
        };
    }
    match name() {
        Some(_) => Power::On,
        None => Power::Missing,
    }
}

/// Only in windrost.
pub fn turn(is_on: bool) {
    type Set = unsafe extern "system" fn(i32) -> i32;
    if let Some(set) = own::<Set>(c"MiosSetBluetooth") {
        // SAFETY: it has no requirements.
        unsafe { set(is_on.into()) };
    }
}

/// The name with which the others see this computer. Nothing without a radio.
pub fn name() -> Option<String> {
    type First = unsafe extern "system" fn(*const u32, *mut usize) -> usize;
    type Close = unsafe extern "system" fn(usize) -> i32;
    type Get = unsafe extern "system" fn(usize, *mut RadioRecord) -> u32;
    let first: First = function(c"BluetoothFindFirstRadio")?;
    let close: Close = function(c"BluetoothFindRadioClose")?;
    let get: Get = function(c"BluetoothGetRadioInfo")?;
    let size = size_of::<u32>() as u32;
    let mut radio = 0;
    let mut record = RadioRecord {
        size: size_of::<RadioRecord>() as u32,
        address: 0,
        name: [0; 248],
        class: 0,
        others: [0; 2],
    };
    // SAFETY: the structures are the ones that are expected, and everything is closed.
    let error = unsafe {
        let search = first(&size, &mut radio);
        if search == 0 {
            return None;
        }
        close(search);
        let error = get(radio, &mut record);
        crate::native::close(radio);
        error
    };
    (error == 0).then(|| until_null(&record.name))
}

/// Whether the others can find this computer.
pub fn set_discoverable(is_so: bool) {
    type Set = unsafe extern "system" fn(usize, i32) -> i32;
    if let Some(set) = function::<Set>(c"BluetoothEnableDiscovery") {
        // SAFETY: zero is any radio.
        unsafe { set(0, is_so.into()) };
    }
}

#[derive(Clone, Copy, PartialEq, PartialOrd, Eq, Ord, Debug)]
pub enum Group {
    Input,
    Audio,
    Others,
}

impl Group {
    fn new(class: u32) -> Self {
        match class >> 8 & 0x1F {
            5 => Self::Input,
            4 => Self::Audio,
            _ => Self::Others,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Input => "Entrada",
            Self::Audio => "Audio",
            Self::Others => "Otros dispositivos",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Device {
    pub address: u64,
    /// Or its address, if it has not said it.
    pub name: String,
    pub has_name: bool,
    pub group: Group,
    pub is_connected: bool,
    pub is_paired: bool,
    /// It has something that is used here, so it can be connected.
    pub is_useful: bool,
}

impl Device {
    fn new(record: &Record) -> Self {
        let name = until_null(&record.name);
        Self {
            address: record.address,
            name: match name.trim() {
                "" => write_address(record.address),
                name => name.into(),
            },
            has_name: !name.trim().is_empty(),
            group: Group::new(record.class),
            is_connected: record.is_connected != 0,
            is_paired: record.is_remembered != 0,
            is_useful: record.is_remembered != 0 && has_services(record),
        }
    }
}

fn write_address(address: u64) -> String {
    let bytes = address.to_be_bytes();
    let pairs: Vec<String> = bytes[2..]
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect();
    pairs.join(":")
}

fn has_services(record: &Record) -> bool {
    type List = unsafe extern "system" fn(usize, *const Record, *mut u32, *mut c_void) -> u32;
    let Some(list) = function::<List>(c"BluetoothEnumerateInstalledServices") else {
        return false;
    };
    let mut count = 0;
    // SAFETY: only how many there are is asked for.
    unsafe { list(0, record, &mut count, std::ptr::null_mut()) };
    count > 0
}

/// Those that are known, or also those that have been seen around. With a timeout, in units of 1.28
/// seconds, it looks for them first, and does not return until then.
fn list(with_unknown: bool, timeout: u8) -> Vec<Device> {
    type First = unsafe extern "system" fn(*const Search, *mut Record) -> usize;
    type Next = unsafe extern "system" fn(usize, *mut Record) -> i32;
    type Close = unsafe extern "system" fn(usize) -> i32;
    let functions = (|| {
        Some((
            function::<First>(c"BluetoothFindFirstDevice")?,
            function::<Next>(c"BluetoothFindNextDevice")?,
            function::<Close>(c"BluetoothFindDeviceClose")?,
        ))
    })();
    let Some((first, next, close)) = functions else {
        return Vec::new();
    };
    let search = Search {
        size: size_of::<Search>() as u32,
        with_authenticated: 1,
        with_remembered: 1,
        with_unknown: with_unknown.into(),
        with_connected: 1,
        is_new: (timeout > 0).into(),
        timeout,
        radio: 0,
    };
    let (mut all, mut record) = (Vec::new(), Record::new(0));
    // SAFETY: the structures are the ones that are expected, and it is closed.
    unsafe {
        let found = first(&search, &mut record);
        if found == 0 {
            return all;
        }
        loop {
            all.push(Device::new(&record));
            record = Record::new(0);
            if next(found, &mut record) == 0 {
                break;
            }
        }
        close(found);
    }
    all.sort_by_cached_key(|device| (device.group, device.name.to_lowercase(), device.address));
    all
}

pub fn paired() -> Vec<Device> {
    let mut all = list(false, 0);
    all.retain(|device| device.is_paired);
    all
}

/// Those that have been seen and could be paired. The ones that have not said their name are left out, as
/// in Windows: there are many, and nobody would know which is which. They show up as soon as they say it.
pub fn around() -> Vec<Device> {
    let mut all = list(true, 0);
    all.retain(|device| !device.is_paired && device.has_name);
    all
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Work {
    Pair,
    Connect,
    Disconnect,
    Remove,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// Whether both show the same number.
    Compare,
    /// Whether it can pair.
    Consent,
    /// A number that has to be typed in the device.
    Show,
    /// The one that the device shows, or the one in its manual.
    Type,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Question {
    pub address: u64,
    pub name: String,
    pub kind: Kind,
    pub number: u32,
    method: u32,
}

mod method {
    pub const LEGACY: u32 = 1;
    pub const COMPARISON: u32 = 3;
    pub const NOTIFICATION: u32 = 4;
    pub const PASSKEY: u32 = 5;
}

/// What is going on. The threads that wait for the radio change it, and let the window know.
#[derive(Clone, PartialEq, Default)]
pub struct State {
    /// Only one thing is done at a time.
    pub working: Option<(Work, u64, String)>,
    pub question: Option<Question>,
    pub is_searching: bool,
}

static STATE: Mutex<(State, Option<Result<Work, String>>)> = Mutex::new((
    State {
        working: None,
        question: None,
        is_searching: false,
    },
    None,
));

type Shared = (State, Option<Result<Work, String>>);

fn shared() -> MutexGuard<'static, Shared> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn state() -> State {
    shared().0.clone()
}

/// How the last thing that was done went, once.
pub fn take_result() -> Option<Result<Work, String>> {
    shared().1.take()
}

/// Something has been asked since the last pairing started.
static HAS_ASKED: AtomicBool = AtomicBool::new(false);

fn tell(window: Window) {
    window.post(wm::BLUETOOTH, 0, 0);
}

/// Looks for the devices around. They show up as they are found.
pub fn search(window: Window) {
    /// About thirteen seconds.
    const TIMEOUT: u8 = 10;
    if std::mem::replace(&mut shared().0.is_searching, true) {
        return;
    }
    std::thread::spawn(move || {
        list(true, TIMEOUT);
        shared().0.is_searching = false;
        tell(window);
    });
}

pub fn start(window: Window, work: Work, device: &Device) {
    let (address, name) = (device.address, device.name.clone());
    {
        let mut shared = shared();
        if shared.0.working.is_some() {
            return;
        }
        shared.0.working = Some((work, address, name.clone()));
    }
    tell(window);
    std::thread::spawn(move || {
        HAS_ASKED.store(false, Ordering::Relaxed);
        let mut error = run(work, address);
        // The usual PIN has been tried on its own, and was not the one. Now it is asked.
        if (work, error) == (Work::Pair, NOT_AUTHENTICATED) && !HAS_ASKED.load(Ordering::Relaxed) {
            error = run(work, address);
        }
        {
            let mut shared = shared();
            shared.0.working = None;
            shared.0.question = None;
            shared.1 = Some(match explain(work, error) {
                None => Ok(work),
                Some(problem) => Err(format!("«{name}»: {problem}")),
            });
        }
        tell(window);
    });
}

fn run(work: Work, address: u64) -> u32 {
    type Pair = unsafe extern "system" fn(usize, usize, *mut Record, usize, u32) -> u32;
    type Remove = unsafe extern "system" fn(*const u64) -> u32;
    type Connect = unsafe extern "system" fn(u64, i32) -> u32;
    /// Someone in the middle is not wanted, and they are kept.
    const PROTECTED: u32 = 5;
    const MISSING: u32 = 127;
    // SAFETY: the structures are the ones that are expected.
    let error = match work {
        Work::Pair => function::<Pair>(c"BluetoothAuthenticateDeviceEx")
            .map(|pair| unsafe { pair(0, 0, &mut Record::new(address), 0, PROTECTED) }),
        Work::Remove => {
            function::<Remove>(c"BluetoothRemoveDevice").map(|remove| unsafe { remove(&address) })
        }
        Work::Connect | Work::Disconnect => own::<Connect>(c"MiosConnectBluetooth")
            .map(|connect| unsafe { connect(address, (work == Work::Connect).into()) }),
    };
    error.unwrap_or(MISSING)
}

const NOT_AUTHENTICATED: u32 = 1244;

fn explain(work: Work, error: u32) -> Option<String> {
    const NOT_SUPPORTED: u32 = 50;
    const TIMEOUT: u32 = 258;
    const ALREADY: u32 = 259;
    const NOT_CONNECTED: u32 = 1167;
    const CANCELLED: u32 = 1223;
    Some(match (work, error) {
        (_, 0 | ALREADY | CANCELLED) => return None,
        (_, NOT_CONNECTED | TIMEOUT) => "no responde. Comprueba que está encendido y cerca.".into(),
        (Work::Pair, NOT_AUTHENTICATED) => "no se ha podido emparejar.".into(),
        (_, NOT_AUTHENTICATED) => {
            "ya no recuerda este equipo. Quítalo y vuelve a emparejarlo.".into()
        }
        (_, NOT_SUPPORTED) => "no ofrece nada que se pueda usar aquí.".into(),
        (_, error) => std::io::Error::from_raw_os_error(error as i32).to_string(),
    })
}

/// From now on, what is asked when pairing is asked in that window.
pub fn listen(window: Window) {
    type Listen = unsafe extern "system" fn(
        *const Record,
        *mut usize,
        unsafe extern "system" fn(usize, *const Asked) -> i32,
        usize,
    ) -> u32;
    static IS_DONE: Mutex<bool> = Mutex::new(false);
    let mut is_done = IS_DONE.lock().unwrap_or_else(PoisonError::into_inner);
    if *is_done {
        return;
    }
    if let Some(listen) = function::<Listen>(c"BluetoothRegisterForAuthenticationEx") {
        let mut registration = 0;
        // SAFETY: the function is always there. It ends with the program.
        let error = unsafe { listen(std::ptr::null(), &mut registration, asked, window.0) };
        *is_done = error == 0;
    }
}

unsafe extern "system" fn asked(window: usize, asked: *const Asked) -> i32 {
    // SAFETY: it is there while this lasts.
    let asked = unsafe { &*asked };
    /// `BluetoothIoCapabilityNoInputNoOutput`: there is no number to compare.
    const WITHOUT_NUMBER: u32 = 3;
    HAS_ASKED.store(true, Ordering::Relaxed);
    let kind = match (asked.method, asked.abilities) {
        (method::COMPARISON, WITHOUT_NUMBER) => Kind::Consent,
        (method::COMPARISON, _) => Kind::Compare,
        (method::NOTIFICATION, _) => Kind::Show,
        (method::LEGACY | method::PASSKEY, _) => Kind::Type,
        _ => return 0,
    };
    let device = Device::new(&asked.device);
    let question = Question {
        address: device.address,
        name: device.name,
        kind,
        number: asked.number,
        method: asked.method,
    };
    {
        let mut shared = shared();
        let is_wanted = matches!(&shared.0.working, Some((Work::Pair, address, _)) if *address == question.address);
        if kind != Kind::Consent || !is_wanted {
            shared.0.question = Some(question);
            drop(shared);
            tell(Window(window));
            return 1;
        }
    }
    // It has just been asked for in this window.
    answer(&question, Some(""));
    1
}

/// Yes, with what has been typed, or no.
pub fn answer(question: &Question, text: Option<&str>) {
    type Send = unsafe extern "system" fn(usize, *const Response) -> u32;
    const LONGEST: usize = 16;
    let mut response = Response {
        address: question.address,
        method: question.method,
        value: [0; 32],
        is_refused: text.is_none().into(),
    };
    let text = text.unwrap_or_default().trim();
    match question.method {
        method::LEGACY => {
            let size = text.len().min(LONGEST);
            response.value[..size].copy_from_slice(&text.as_bytes()[..size]);
            response.value[LONGEST] = size as u8;
        }
        method::PASSKEY => {
            let number = text.parse::<u32>().unwrap_or(u32::MAX);
            response.value[..4].copy_from_slice(&number.to_le_bytes());
        }
        _ => {
            response.value[..4].copy_from_slice(&question.number.to_le_bytes());
        }
    }
    shared().0.question = None;
    if let Some(send) = function::<Send>(c"BluetoothSendAuthenticationResponseEx") {
        // SAFETY: the structure is the one that is expected. If it is late, nothing happens.
        unsafe { send(0, &response) };
    }
}

/// Whether what has been typed can be a PIN or a number of six digits.
pub fn is_answer(question: &Question, text: &str) -> bool {
    let text = text.trim();
    match question.method {
        method::PASSKEY => text.len() == 6 && text.bytes().all(|byte| byte.is_ascii_digit()),
        _ => (1..=16).contains(&text.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_without_a_name() {
        let mut record = Record::new(0x0002_5B00_1001);
        record.class = 0x240404;
        let device = Device {
            is_useful: false,
            ..Device::new(&record)
        };
        assert_eq!(device.name, "00:02:5B:00:10:01");
        assert!(!device.has_name);
        assert_eq!(device.group, Group::Audio);
    }

    #[test]
    fn answers() {
        let mut question = Question {
            address: 1,
            name: "x".into(),
            kind: Kind::Type,
            number: 0,
            method: method::PASSKEY,
        };
        assert!(is_answer(&question, " 012345 "));
        assert!(!is_answer(&question, "12345"));
        question.method = method::LEGACY;
        assert!(is_answer(&question, "0000"));
        assert!(!is_answer(&question, " "));
    }

    #[test]
    fn problems() {
        assert_eq!(explain(Work::Pair, 0), None);
        assert_eq!(explain(Work::Pair, 1223), None);
        assert!(explain(Work::Connect, 1244).unwrap().contains("Quítalo"));
    }
}
