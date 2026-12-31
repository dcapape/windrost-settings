//! The time zones: which ones there are, which one is set and how to choose another.

use crate::native::{SystemTime, until_null, wide};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::io;
use std::ptr::{null, null_mut};

/// `TIME_ZONE_INFORMATION`. The minutes are those to be added to local time to get universal time.
#[repr(C)]
#[derive(Clone, Copy)]
struct ZoneInformation {
    bias: i32,
    standard_name: [u16; 32],
    standard: SystemTime,
    standard_bias: i32,
    daylight_name: [u16; 32],
    daylight: SystemTime,
    daylight_bias: i32,
}

/// `DYNAMIC_TIME_ZONE_INFORMATION`.
#[repr(C)]
#[derive(Clone, Copy)]
struct DynamicZone {
    zone: ZoneInformation,
    /// Its name for Windows.
    key: [u16; 128],
    /// Do not change the time in summer.
    fixed: u8,
}

const _: () = assert!(size_of::<ZoneInformation>() == 172 && size_of::<DynamicZone>() == 432);

impl ZoneInformation {
    const EMPTY: Self = Self {
        bias: 0,
        standard_name: [0; 32],
        standard: NO_CHANGE,
        standard_bias: 0,
        daylight_name: [0; 32],
        daylight: NO_CHANGE,
        daylight_bias: 0,
    };

    fn has_daylight(&self) -> bool {
        self.standard.month != 0 && self.daylight.month != 0
    }

    /// The offsets and the time changes of another one, without its names.
    fn set_rule(&mut self, other: &Self) {
        *self = Self {
            standard_name: self.standard_name,
            daylight_name: self.daylight_name,
            ..*other
        };
    }
}

const NO_CHANGE: SystemTime = SystemTime {
    year: 0,
    month: 0,
    day_of_week: 0,
    day: 0,
    hour: 0,
    minute: 0,
    second: 0,
    milliseconds: 0,
};

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn CloseHandle(handle: usize) -> i32;
    fn GetDynamicTimeZoneInformation(zone: *mut DynamicZone) -> u32;
    fn GetTimeZoneInformationForYear(
        year: u16,
        zone: *const DynamicZone,
        target: *mut ZoneInformation,
    ) -> i32;
    fn SetDynamicTimeZoneInformation(zone: *const DynamicZone) -> i32;
}

#[link(name = "advapi32", kind = "raw-dylib")]
unsafe extern "system" {
    fn AdjustTokenPrivileges(
        token: usize,
        disable_all: i32,
        new: *const Privileges,
        size: u32,
        old: *mut Privileges,
        old_size: *mut u32,
    ) -> i32;
    fn EnumDynamicTimeZoneInformation(index: u32, zone: *mut DynamicZone) -> u32;
    fn LookupPrivilegeValueW(system: *const u16, name: *const u16, id: *mut [u32; 2]) -> i32;
    fn OpenProcessToken(process: isize, access: u32, token: *mut usize) -> i32;
    fn RegCloseKey(key: usize) -> u32;
    fn RegLoadMUIStringW(
        key: usize,
        name: *const u16,
        text: *mut u16,
        size: u32,
        needed: *mut u32,
        flags: u32,
        folder: *const u16,
    ) -> u32;
    fn RegOpenKeyExW(
        key: isize,
        path: *const u16,
        options: u32,
        access: u32,
        new: *mut usize,
    ) -> u32;
}

/// `TOKEN_PRIVILEGES` with a single one.
#[repr(C)]
struct Privileges {
    count: u32,
    id: [u32; 2],
    attributes: u32,
}

const EMPTY: DynamicZone = DynamicZone {
    zone: ZoneInformation::EMPTY,
    key: [0; 128],
    fixed: 0,
};

pub struct Zone {
    /// As it is shown, such as "(UTC+01:00) Bruselas, Copenhague, Madrid, París".
    pub display: String,
    information: DynamicZone,
}

fn key(zone: &DynamicZone) -> String {
    until_null(&zone.key)
}

/// All of them, from west to east.
pub fn all() -> Vec<Zone> {
    let zones = (0..).map_while(|index| {
        let mut zone = EMPTY;
        // SAFETY: the pointer is valid during the call.
        let status = unsafe { EnumDynamicTimeZoneInformation(index, &mut zone) };
        (status == 0).then_some(zone)
    });
    let list = std::fs::read_to_string(FILE).unwrap_or_default();
    let known = descriptions(&list);
    let describe = |information: DynamicZone| {
        let name = key(&information);
        let display = match known.get(&*name) {
            Some(&display) => display.into(),
            None => description(&name).unwrap_or_else(|| plain(&information.zone)),
        };
        Zone {
            display,
            information,
        }
    };
    let mut zones: Vec<Zone> = zones.map(describe).collect();
    zones.sort_by_cached_key(|zone| (Reverse(zone.information.zone.bias), zone.display.clone()));
    zones
}

/// Where windrost has the descriptions, which in Windows are in the registry.
const FILE: &str = r"C:\Windows\System32\zonas.txt";

/// By the name of the zone. Each one is a line with its name, its description and its rule,
/// separated by tabs; the lines that start with a tab are the rules of other years.
fn descriptions(list: &str) -> HashMap<&str, &str> {
    let lines = list.lines().filter(|line| !line.starts_with('\t'));
    let parts = lines.filter_map(|line| {
        let mut fields = line.split('\t');
        Some((fields.next()?, fields.next()?))
    });
    parts.collect()
}

/// The one Windows shows, with its cities. No function gives it: it is only in the registry, and
/// this only reads it.
fn description(key: &str) -> Option<String> {
    const LOCAL_MACHINE: isize = 0x8000_0002_u32 as i32 as isize;
    const READ: u32 = 0x2_0019;
    let path = wide(&format!(
        r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Time Zones\{key}"
    ));
    let name = wide("MUI_Display");
    let mut text = [0; 256];
    // SAFETY: the texts end in a null and the room is given in bytes.
    let status = unsafe {
        let mut key = 0;
        if RegOpenKeyExW(LOCAL_MACHINE, path.as_ptr(), 0, READ, &mut key) != 0 {
            return None;
        }
        let (size, target) = (size_of_val(&text) as u32, text.as_mut_ptr());
        let status = RegLoadMUIStringW(key, name.as_ptr(), target, size, null_mut(), 0, null());
        RegCloseKey(key);
        status
    };
    let text = until_null(&text);
    (status == 0 && !text.is_empty()).then_some(text)
}

/// The difference and the name, which always exist.
fn plain(zone: &ZoneInformation) -> String {
    let minutes = zone.bias.unsigned_abs();
    let sign = if zone.bias > 0 { '-' } else { '+' };
    let name = until_null(&zone.standard_name);
    format!("(UTC{sign}{:02}:{:02}) {name}", minutes / 60, minutes % 60)
}

fn current() -> DynamicZone {
    let mut zone = EMPTY;
    // SAFETY: the pointer is valid during the call.
    unsafe { GetDynamicTimeZoneInformation(&mut zone) };
    zone
}

/// Where the one that is set is in the list.
pub fn chosen(zones: &[Zone]) -> Option<usize> {
    let current = key(&current());
    let mut keys = zones.iter().map(|zone| key(&zone.information));
    keys.position(|key| key.eq_ignore_ascii_case(&current))
}

impl Zone {
    /// Whether clocks change in summer there.
    pub fn has_daylight(&self) -> bool {
        self.information.zone.has_daylight()
    }
}

/// Whether the time changes on its own in summer.
pub fn follows_daylight() -> bool {
    current().fixed == 0
}

/// Sets it for the whole system, with the change of time in summer or without it. In `year`, which
/// is the current one, its rule may not be the latest.
pub fn choose(zone: &Zone, year: u16, daylight: bool) -> io::Result<()> {
    let mut new = zone.information;
    // SAFETY: the pointers are valid during the calls.
    unsafe {
        let mut rule = ZoneInformation::EMPTY;
        if GetTimeZoneInformationForYear(year, &new, &mut rule) != 0 {
            new.zone.set_rule(&rule);
        }
        if !daylight {
            new.fixed = 1;
            new.zone.standard = NO_CHANGE;
            new.zone.daylight = NO_CHANGE;
        }
        allow_change();
        if SetDynamicTimeZoneInformation(&new) == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    crate::native::announce_change();
    Ok(())
}

/// In Windows, any user can change the zone, but the program has to say that it is going to.
/// windrost has no permissions, and this does nothing there.
fn allow_change() {
    const THIS_PROCESS: isize = -1;
    const ADJUST_AND_QUERY: u32 = 0x28;
    const ENABLED: u32 = 2;
    let name = wide("SeTimeZonePrivilege");
    let mut new = Privileges {
        count: 1,
        id: [0; 2],
        attributes: ENABLED,
    };
    let mut token = 0;
    // SAFETY: the name ends in a null, and the old privileges are not asked for.
    unsafe {
        if LookupPrivilegeValueW(null(), name.as_ptr(), &mut new.id) == 0
            || OpenProcessToken(THIS_PROCESS, ADJUST_AND_QUERY, &mut token) == 0
        {
            return;
        }
        AdjustTokenPrivileges(token, 0, &new, 0, null_mut(), null_mut());
        CloseHandle(token);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_of_mi_os() {
        let list = "UTC\tUniversal\t0 0\nA B\t(UTC+01:00) C, D\t-60 0\n\t1990\t0\n";
        let known = descriptions(list);
        assert_eq!(known.len(), 2);
        assert_eq!(known["A B"], "(UTC+01:00) C, D");
    }

    #[test]
    fn rules() {
        let mut zone = ZoneInformation::EMPTY;
        zone.standard_name[0] = 0x41;
        assert!(!zone.has_daylight());
        let mut other = ZoneInformation::EMPTY;
        other.bias = -60;
        (other.standard.month, other.daylight.month) = (10, 3);
        zone.set_rule(&other);
        assert!(zone.has_daylight());
        assert_eq!((zone.bias, zone.standard_name[0]), (-60, 0x41));
    }

    #[test]
    fn without_description() {
        let mut zone = ZoneInformation::EMPTY;
        zone.standard_name[..3].copy_from_slice(&[0x41, 0x42, 0x43]);
        assert_eq!(plain(&zone), "(UTC+00:00) ABC");
        zone.bias = -330;
        assert_eq!(plain(&zone), "(UTC+05:30) ABC");
        zone.bias = 180;
        assert_eq!(plain(&zone), "(UTC-03:00) ABC");
    }
}
