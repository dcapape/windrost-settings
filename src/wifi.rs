//! Wifi, through `wlanapi.dll`: the networks around, those that are known, and going into them.

use crate::native::{Window, find_in, until_null, wide, wm};
use std::ffi::{CStr, c_void};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

const DLL: &str = "wlanapi.dll";

type Guid = [u8; 16];

/// `WLAN_AVAILABLE_NETWORK`, with the `DOT11_SSID` as its size and its bytes.
#[repr(C)]
#[derive(Clone, Copy)]
struct Record {
    profile: [u16; 256],
    name_size: u32,
    name: [u8; 32],
    kind: u32,
    points: u32,
    can_connect: u32,
    why_not: u32,
    ways: [u32; 10],
    quality: u32,
    is_secure: u32,
    authentication: u32,
    cipher: u32,
    flags: u32,
    reserved: u32,
}

/// `WLAN_PROFILE_INFO`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Known {
    name: [u16; 256],
    flags: u32,
}

/// `WLAN_CONNECTION_PARAMETERS`.
#[repr(C)]
struct Wanted {
    mode: u32,
    profile: *const u16,
    name: *const c_void,
    points: *const c_void,
    kind: u32,
    flags: u32,
}

/// `WLAN_NOTIFICATION_DATA`.
#[repr(C)]
struct Message {
    source: u32,
    code: u32,
    card: Guid,
    size: u32,
    data: *const u8,
}

/// `WLAN_CONNECTION_NOTIFICATION_DATA`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Told {
    mode: u32,
    profile: [u16; 256],
    name: [u32; 9],
    kind: u32,
    is_secure: u32,
    reason: u32,
}

const _: () = {
    assert!(size_of::<Record>() == 628 && size_of::<Known>() == 516);
    assert!(std::mem::offset_of!(Told, reason) == 560);
};
#[cfg(target_pointer_width = "64")]
const _: () = assert!(size_of::<Wanted>() == 40 && size_of::<Message>() == 40);

fn function<T: Copy>(name: &CStr) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<*const c_void>()) };
    let address = find_in(DLL, name)?;
    // SAFETY: whoever asks for it knows what it takes, as it is written in the documentation.
    Some(unsafe { std::mem::transmute_copy(&address) })
}

/// What Windows answers when a function is not there.
const MISSING: u32 = 127;
const NO_SERVICE: u32 = 1062;
const ALREADY_EXISTS: u32 = 183;

fn check(error: u32) -> Result<(), u32> {
    if error == 0 { Ok(()) } else { Err(error) }
}

/// The copy of a list that `wlanapi.dll` gives: how many there are, and each one from the eighth
/// byte.
///
/// # Safety
///
/// It is one of its lists, of that type, and nobody else uses it.
unsafe fn take_list<T: Copy>(list: *const u8) -> Vec<T> {
    type Free = unsafe extern "system" fn(*const u8);
    // SAFETY: the caller guarantees it.
    unsafe {
        let count = list.cast::<u32>().read_unaligned() as usize;
        let first = list.add(8).cast::<T>();
        let all = (0..count).map(|at| first.add(at).read_unaligned());
        let all = all.collect();
        if let Some(free) = function::<Free>(c"WlanFreeMemory") {
            free(list);
        }
        all
    }
}

/// The first card, open.
struct Card {
    handle: usize,
    id: Guid,
}

impl Card {
    fn open() -> Result<Self, u32> {
        type Open = unsafe extern "system" fn(u32, usize, *mut u32, *mut usize) -> u32;
        type List = unsafe extern "system" fn(usize, usize, *mut *const u8) -> u32;
        /// `WLAN_INTERFACE_INFO`.
        type Interface = [u32; 133];
        let open: Open = function(c"WlanOpenHandle").ok_or(MISSING)?;
        let list: List = function(c"WlanEnumInterfaces").ok_or(MISSING)?;
        let (mut version, mut handle, mut all) = (0, 0, std::ptr::null());
        // SAFETY: the pointers are valid, and the list is of that type.
        let all = unsafe {
            check(open(2, 0, &mut version, &mut handle))?;
            // From here, it closes on its own.
            let card = Self {
                handle,
                id: [0; 16],
            };
            check(list(handle, 0, &mut all))?;
            (card, take_list::<Interface>(all))
        };
        let (mut card, all) = all;
        let first = all.first().ok_or(NO_SERVICE)?;
        for (bytes, number) in card.id.as_chunks_mut::<4>().0.iter_mut().zip(first) {
            *bytes = number.to_ne_bytes();
        }
        Ok(card)
    }

    fn is_on(&self) -> Result<bool, u32> {
        type Query = unsafe extern "system" fn(
            usize,
            *const Guid,
            u32,
            usize,
            *mut u32,
            *mut *const u8,
            usize,
        ) -> u32;
        let query: Query = function(c"WlanQueryInterface").ok_or(MISSING)?;
        let (mut size, mut data) = (0, std::ptr::null());
        // SAFETY: it is `WLAN_RADIO_STATE`: how many there are, and three numbers for each one.
        unsafe {
            check(query(
                self.handle,
                &self.id,
                RADIO,
                0,
                &mut size,
                &mut data,
                0,
            ))?;
            let states = take_radios(data);
            // Off here or with the switch of the computer.
            Ok(states.iter().any(|state| state[1] == ON && state[2] == ON))
        }
    }

    fn turn(&self, is_on: bool) -> Result<(), u32> {
        type Set =
            unsafe extern "system" fn(usize, *const Guid, u32, u32, *const c_void, usize) -> u32;
        const OFF: u32 = 2;
        let set: Set = function(c"WlanSetInterface").ok_or(MISSING)?;
        let state = [0, if is_on { ON } else { OFF }, 0];
        let size = size_of_val(&state) as u32;
        // SAFETY: that is how much there is.
        check(unsafe { set(self.handle, &self.id, RADIO, size, state.as_ptr().cast(), 0) })
    }

    fn scan(&self) -> Result<(), u32> {
        type Scan = unsafe extern "system" fn(usize, *const Guid, usize, usize, usize) -> u32;
        let scan: Scan = function(c"WlanScan").ok_or(MISSING)?;
        // SAFETY: the last ones are optional.
        check(unsafe { scan(self.handle, &self.id, 0, 0, 0) })
    }

    fn networks(&self) -> Result<Vec<Record>, u32> {
        type List =
            unsafe extern "system" fn(usize, *const Guid, u32, usize, *mut *const u8) -> u32;
        let list: List = function(c"WlanGetAvailableNetworkList").ok_or(MISSING)?;
        let mut all = std::ptr::null();
        // SAFETY: the list is of that type.
        unsafe {
            check(list(self.handle, &self.id, 0, 0, &mut all))?;
            Ok(take_list(all))
        }
    }

    fn profiles(&self) -> Result<Vec<String>, u32> {
        type List = unsafe extern "system" fn(usize, *const Guid, usize, *mut *const u8) -> u32;
        let list: List = function(c"WlanGetProfileList").ok_or(MISSING)?;
        let mut all = std::ptr::null();
        // SAFETY: the list is of that type.
        let all = unsafe {
            check(list(self.handle, &self.id, 0, &mut all))?;
            take_list::<Known>(all)
        };
        Ok(all.iter().map(|one| until_null(&one.name)).collect())
    }

    fn save(&self, xml: &str) -> Result<(), u32> {
        type Set = unsafe extern "system" fn(
            usize,
            *const Guid,
            u32,
            *const u16,
            usize,
            i32,
            usize,
            *mut u32,
        ) -> u32;
        let set: Set = function(c"WlanSetProfile").ok_or(MISSING)?;
        let (xml, mut why) = (wide(xml), 0);
        // SAFETY: the text ends in a null.
        check(unsafe { set(self.handle, &self.id, 0, xml.as_ptr(), 0, 0, 0, &mut why) })
    }

    fn forget(&self, profile: &str) -> Result<(), u32> {
        type Delete = unsafe extern "system" fn(usize, *const Guid, *const u16, usize) -> u32;
        let delete: Delete = function(c"WlanDeleteProfile").ok_or(MISSING)?;
        // SAFETY: the text ends in a null.
        check(unsafe { delete(self.handle, &self.id, wide(profile).as_ptr(), 0) })
    }

    fn leave(&self) -> Result<(), u32> {
        type Leave = unsafe extern "system" fn(usize, *const Guid, usize) -> u32;
        let leave: Leave = function(c"WlanDisconnect").ok_or(MISSING)?;
        // SAFETY: it has no requirements.
        check(unsafe { leave(self.handle, &self.id, 0) })
    }

    /// Goes in and waits until it is known how it has gone: zero, or the reason of the failure.
    /// `text` is the name of a profile or, if it is only for this time, its XML.
    fn enter(&self, name: &str, text: &str, is_temporary: bool) -> Result<u32, u32> {
        type Listen = unsafe extern "system" fn(
            usize,
            u32,
            i32,
            Option<unsafe extern "system" fn(*const Message, usize)>,
            usize,
            usize,
            usize,
        ) -> u32;
        type Connect = unsafe extern "system" fn(usize, *const Guid, *const Wanted, usize) -> u32;
        const NETWORKS: u32 = 8;
        const PATIENCE: Duration = Duration::from_secs(60);
        let listen: Listen = function(c"WlanRegisterNotification").ok_or(MISSING)?;
        let connect: Connect = function(c"WlanConnect").ok_or(MISSING)?;
        *lock(&OUTCOME) = Outcome {
            wanted: name.into(),
            result: None,
        };
        let text = wide(text);
        let wanted = Wanted {
            mode: is_temporary.into(),
            profile: text.as_ptr(),
            name: std::ptr::null(),
            points: std::ptr::null(),
            kind: 1,
            flags: 0,
        };
        // SAFETY: the function is always there, and what is asked for is valid while it is asked.
        unsafe {
            check(listen(self.handle, NETWORKS, 0, Some(told), 0, 0, 0))?;
            check(connect(self.handle, &self.id, &wanted, 0))?;
        }
        let outcome = HAS_ENDED
            .wait_timeout_while(lock(&OUTCOME), PATIENCE, |outcome| outcome.result.is_none());
        let (outcome, _) = outcome.unwrap_or_else(PoisonError::into_inner);
        Ok(outcome.result.unwrap_or(NO_ANSWER))
    }
}

impl Drop for Card {
    fn drop(&mut self) {
        type Close = unsafe extern "system" fn(usize, usize) -> u32;
        if let Some(close) = function::<Close>(c"WlanCloseHandle") {
            // SAFETY: it is open. It also stops telling.
            unsafe { close(self.handle, 0) };
        }
    }
}

/// `wlan_intf_opcode_radio_state`.
const RADIO: u32 = 4;
const ON: u32 = 1;

/// # Safety
///
/// It is a `WLAN_RADIO_STATE` of `wlanapi.dll` that nobody else uses.
unsafe fn take_radios(data: *const u8) -> Vec<[u32; 3]> {
    type Free = unsafe extern "system" fn(*const u8);
    const MOST: usize = 64;
    // SAFETY: the caller guarantees it.
    unsafe {
        let count = data.cast::<u32>().read_unaligned() as usize;
        let first = data.add(4).cast::<[u32; 3]>();
        let all = (0..count.min(MOST)).map(|at| first.add(at).read_unaligned());
        let all = all.collect();
        if let Some(free) = function::<Free>(c"WlanFreeMemory") {
            free(data);
        }
        all
    }
}

// --- How going into a network ends ---

/// `WLAN_REASON_CODE_NETWORK_NOT_AVAILABLE` or similar: nobody has said anything.
const NO_ANSWER: u32 = u32::MAX;

struct Outcome {
    wanted: String,
    result: Option<u32>,
}

static OUTCOME: Mutex<Outcome> = Mutex::new(Outcome {
    wanted: String::new(),
    result: None,
});
static HAS_ENDED: Condvar = Condvar::new();

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

unsafe extern "system" fn told(message: *const Message, _context: usize) {
    const COMPLETE: u32 = 10;
    const FAILED: u32 = 11;
    // SAFETY: it is there while this lasts, and says how much it has.
    let told = unsafe {
        let message = &*message;
        let is_ours = [COMPLETE, FAILED].contains(&message.code);
        if !is_ours || (message.size as usize) < size_of::<Told>() || message.data.is_null() {
            return;
        }
        message.data.cast::<Told>().read_unaligned()
    };
    let mut outcome = lock(&OUTCOME);
    // Before this one it may have been trying another.
    if until_null(&told.profile) == outcome.wanted {
        outcome.result = Some(told.reason);
        HAS_ENDED.notify_all();
    }
}

/// What the system says of a reason.
fn explain(reason: u32) -> String {
    type Explain = unsafe extern "system" fn(u32, u32, *mut u16, usize) -> u32;
    let mut text = [0u16; 256];
    let size = text.len() as u32;
    if let Some(explain) = function::<Explain>(c"WlanReasonCodeToString")
        && reason != NO_ANSWER
    {
        // SAFETY: that is how much fits.
        unsafe { explain(reason, size, text.as_mut_ptr(), 0) };
    }
    match until_null(&text).trim() {
        "" => "La red no responde.".into(),
        text => text.into(),
    }
}

// --- For the page ---

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Power {
    Missing,
    Off,
    On,
}

pub fn power() -> Power {
    match Card::open().and_then(|card| card.is_on()) {
        Ok(true) => Power::On,
        Ok(false) => Power::Off,
        Err(_) => Power::Missing,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Security {
    Open,
    /// WPA2 with a password.
    Password,
    /// WPA3 with a password.
    Modern,
    /// Of a kind that cannot be used from here.
    Other,
}

impl Security {
    fn new(record: &Record) -> Self {
        match (record.can_connect != 0, record.authentication) {
            (true, 1) if record.is_secure == 0 => Self::Open,
            (true, 7) => Self::Password,
            (true, 9) => Self::Modern,
            _ => Self::Other,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Open => "Abierta",
            Self::Password => "WPA2",
            Self::Modern => "WPA3",
            Self::Other => "No admitida",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Network {
    /// What it says that it is called, which may be any bytes.
    pub id: Vec<u8>,
    pub security: Security,
    /// From 0 to 100.
    pub quality: u32,
    pub profile: Option<String>,
    pub is_connected: bool,
}

impl Network {
    fn new(record: &Record) -> Self {
        const CONNECTED: u32 = 1;
        let profile = until_null(&record.profile);
        let size = (record.name_size as usize).min(record.name.len());
        Self {
            id: record.name[..size].into(),
            security: Security::new(record),
            quality: record.quality,
            profile: Some(profile).filter(|name| !name.is_empty()),
            is_connected: record.flags & CONNECTED != 0,
        }
    }

    pub fn name(&self) -> String {
        String::from_utf8_lossy(&self.id).into_owned()
    }
}

/// Those that are heard, and the profiles of those that are not.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Around {
    pub networks: Vec<Network>,
    pub far: Vec<String>,
}

impl Around {
    pub fn now() -> Self {
        let Ok(card) = Card::open() else {
            return Self::default();
        };
        let networks = card.networks().unwrap_or_default();
        Self::new(&networks, card.profiles().unwrap_or_default())
    }

    fn new(records: &[Record], mut profiles: Vec<String>) -> Self {
        let mut networks: Vec<Network> = records.iter().map(Network::new).collect();
        // The hidden ones have no name to show.
        networks.retain(|one| one.id.iter().any(|&byte| byte != 0));
        // Windows repeats those that are known.
        let mut seen: Vec<(Vec<u8>, Security)> = Vec::new();
        networks.sort_by_key(|one| (!one.is_connected, one.profile.is_none()));
        networks.retain(|one| {
            let own = (one.id.clone(), one.security);
            let is_new = !seen.contains(&own);
            seen.push(own);
            is_new
        });
        networks.sort_by_key(|one| {
            let first = (!one.is_connected, one.profile.is_none());
            (first, std::cmp::Reverse(one.quality), one.id.clone())
        });
        profiles.retain(|name| {
            let mut all = networks.iter();
            !all.any(|one| one.profile.as_ref() == Some(name))
        });
        Self {
            networks,
            far: profiles,
        }
    }

    /// Whether it is worth showing again: the signal is never still.
    pub fn is_like(&self, other: &Self) -> bool {
        const STEP: u32 = 20;
        let is_there = |one: &Network| {
            other.networks.iter().any(|two| {
                (&one.id, one.security, &one.profile, one.is_connected)
                    == (&two.id, two.security, &two.profile, two.is_connected)
                    && one.quality.abs_diff(two.quality) < STEP
            })
        };
        self.far == other.far
            && self.networks.len() == other.networks.len()
            && self.networks.iter().all(is_there)
    }
}

/// What there is to know to go into a network for the first time.
#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    pub id: Vec<u8>,
    pub security: Security,
    pub password: String,
    pub is_automatic: bool,
    pub is_hidden: bool,
}

impl Entry {
    /// Whether that can be a password: letters of ASCII, or the key itself.
    pub fn is_password(&self) -> bool {
        let text = &self.password;
        let is_plain = text.bytes().all(|byte| (b' '..=b'~').contains(&byte));
        match self.security {
            Security::Open => true,
            Security::Password if text.len() == 64 => {
                text.bytes().all(|byte| byte.is_ascii_hexdigit())
            }
            Security::Password => is_plain && (8..=63).contains(&text.len()),
            Security::Modern => is_plain && (1..=63).contains(&text.len()),
            Security::Other => false,
        }
    }

    /// Its profile, with that name.
    fn write(&self, name: &str) -> String {
        const NAMESPACE: &str = "http://www.microsoft.com/networking/WLAN/profile/v1";
        let id: String = self.id.iter().map(|byte| format!("{byte:02X}")).collect();
        let (way, cipher) = match self.security {
            Security::Modern => ("WPA3SAE", "AES"),
            Security::Password => ("WPA2PSK", "AES"),
            _ => ("open", "none"),
        };
        let key = match self.security {
            Security::Password | Security::Modern => {
                let kind = match (self.security, self.password.len()) {
                    (Security::Password, 64) => "networkKey",
                    _ => "passPhrase",
                };
                format!(
                    "<sharedKey><keyType>{kind}</keyType><protected>false</protected>\
                     <keyMaterial>{}</keyMaterial></sharedKey>",
                    escape(&self.password)
                )
            }
            _ => String::new(),
        };
        let mode = if self.is_automatic { "auto" } else { "manual" };
        format!(
            "<?xml version=\"1.0\"?><WLANProfile xmlns=\"{NAMESPACE}\"><name>{}</name>\
             <SSIDConfig><SSID><hex>{id}</hex><name>{}</name></SSID>\
             <nonBroadcast>{}</nonBroadcast></SSIDConfig>\
             <connectionType>ESS</connectionType><connectionMode>{mode}</connectionMode>\
             <MSM><security><authEncryption><authentication>{way}</authentication>\
             <encryption>{cipher}</encryption><useOneX>false</useOneX></authEncryption>\
             {key}</security></MSM></WLANProfile>",
            escape(name),
            escape(&String::from_utf8_lossy(&self.id)),
            self.is_hidden
        )
    }
}

fn escape(text: &str) -> String {
    let mut written = String::new();
    for letter in text.chars() {
        match letter {
            '&' => written.push_str("&amp;"),
            '<' => written.push_str("&lt;"),
            '>' => written.push_str("&gt;"),
            // They cannot be in an XML.
            letter if letter.is_control() => written.push('\u{FFFD}'),
            letter => written.push(letter),
        }
    }
    written
}

#[derive(Clone, PartialEq, Debug)]
pub enum Work {
    Turn(bool),
    /// With a profile.
    Connect(String),
    Enter(Entry),
    Disconnect,
    /// A profile.
    Forget(String),
}

/// What is being done, which is one thing at a time, and what went wrong with the last one.
#[derive(Clone, PartialEq, Default)]
pub struct State {
    pub working: Option<Work>,
    pub is_searching: bool,
}

static STATE: Mutex<(State, Option<String>)> = Mutex::new((
    State {
        working: None,
        is_searching: false,
    },
    None,
));

pub fn state() -> State {
    lock(&STATE).0.clone()
}

/// Why the last thing could not be done, once.
pub fn take_problem() -> Option<String> {
    lock(&STATE).1.take()
}

/// Looks for the networks around. They show up as they are found.
pub fn search(window: Window) {
    /// Windows gives this time to its drivers, and says nothing when it is less.
    const TIME: Duration = Duration::from_secs(4);
    if std::mem::replace(&mut lock(&STATE).0.is_searching, true) {
        return;
    }
    std::thread::spawn(move || {
        if Card::open().and_then(|card| card.scan()).is_ok() {
            std::thread::sleep(TIME);
        }
        lock(&STATE).0.is_searching = false;
        window.post(wm::WIFI, 0, 0);
    });
}

pub fn start(window: Window, work: Work) {
    {
        let mut state = lock(&STATE);
        if state.0.working.is_some() {
            return;
        }
        state.0.working = Some(work.clone());
    }
    window.post(wm::WIFI, 0, 0);
    std::thread::spawn(move || {
        let problem = run(&work).err();
        {
            let mut state = lock(&STATE);
            state.0.working = None;
            state.1 = problem;
        }
        window.post(wm::WIFI, 0, 0);
    });
}

fn run(work: &Work) -> Result<(), String> {
    let write = |error: u32| match error {
        NO_SERVICE => "No hay ninguna tarjeta wifi.".into(),
        error => std::io::Error::from_raw_os_error(error as i32).to_string(),
    };
    let ended = |name: &str, result: Result<u32, u32>| match result.map_err(write)? {
        0 => Ok(()),
        reason => Err(format!("«{name}»: {}", explain(reason))),
    };
    let card = Card::open().map_err(write)?;
    match work {
        Work::Turn(is_on) => card.turn(*is_on).map_err(write),
        Work::Connect(profile) => ended(profile, card.enter(profile, profile, false)),
        Work::Enter(entry) => {
            let name = String::from_utf8_lossy(&entry.id).into_owned();
            // Only if it goes well is it worth remembering.
            ended(&name, card.enter(&name, &entry.write(&name), true))?;
            // There may be another network with that name.
            let mut names = (2..100).map(|number| format!("{name} {number}"));
            let mut result = card.save(&entry.write(&name));
            while result == Err(ALREADY_EXISTS)
                && let Some(name) = names.next()
            {
                result = card.save(&entry.write(&name));
            }
            result.map_err(write)
        }
        Work::Disconnect => card.leave().map_err(write),
        Work::Forget(profile) => card.forget(profile).map_err(write),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(name: &[u8], authentication: u32, quality: u32, profile: &str) -> Record {
        let mut record = Record {
            profile: [0; 256],
            name_size: name.len() as u32,
            name: [0; 32],
            kind: 1,
            points: 1,
            can_connect: 1,
            why_not: 0,
            ways: [0; 10],
            quality,
            is_secure: (authentication != 1).into(),
            authentication,
            cipher: 4,
            flags: 0,
            reserved: 0,
        };
        record.name[..name.len()].copy_from_slice(name);
        for (unit, letter) in record.profile.iter_mut().zip(profile.encode_utf16()) {
            *unit = letter;
        }
        record
    }

    #[test]
    fn networks_in_order() {
        let mut all = [
            record(b"Lejos", 7, 20, ""),
            record(b"Cerca", 9, 90, ""),
            record(b"Mia", 7, 10, "Mia"),
            record(b"Empresa", 6, 50, ""),
            record(b"", 7, 99, ""),
            // As Windows gives those that are known.
            record(b"Mia", 7, 10, ""),
        ];
        let profiles = || vec!["Mia".to_string(), "Otra".into()];
        let around = Around::new(&all, profiles());
        let names: Vec<_> = around.networks.iter().map(Network::name).collect();
        assert_eq!(names, ["Mia", "Cerca", "Empresa", "Lejos"]);
        assert_eq!(around.networks[2].security, Security::Other);
        assert_eq!(around.far, ["Otra"]);
        all[0].quality = 25;
        assert!(around.is_like(&Around::new(&all, profiles())));
        all[0].quality = 60;
        assert!(!around.is_like(&Around::new(&all, profiles())));
    }

    #[test]
    fn passwords() {
        let mut entry = Entry {
            id: b"A&B".into(),
            security: Security::Password,
            password: "corta".into(),
            is_automatic: true,
            is_hidden: false,
        };
        assert!(!entry.is_password());
        entry.security = Security::Modern;
        assert!(entry.is_password());
        entry.password = "a<b&c>d8".into();
        entry.security = Security::Password;
        assert!(entry.is_password());
        let xml = entry.write("A&B");
        assert!(xml.contains("<hex>412642</hex><name>A&amp;B</name>"));
        assert!(xml.contains("<keyMaterial>a&lt;b&amp;c&gt;d8</keyMaterial>"));
        entry.password = "contraseña".into();
        assert!(!entry.is_password());
        entry.security = Security::Open;
        assert!(entry.is_password() && !entry.write("x").contains("sharedKey"));
    }
}
