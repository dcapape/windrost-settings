//! What the system says about itself, asked in ways that windrost and Windows share.

use crate::native::{find_function, find_in, until_null, wide};
use crate::registry::{Place, Root};
use std::arch::x86_64::__cpuid;
use std::ffi::{CStr, c_void};
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

/// `RTL_OSVERSIONINFOW`.
#[repr(C)]
struct Version {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
    text: [u16; 128],
}

/// `MEMORYSTATUSEX`.
#[repr(C)]
#[derive(Default)]
struct Memory {
    size: u32,
    load: u32,
    total: u64,
    free: u64,
    rest: [u64; 5],
}

#[link(name = "ntdll", kind = "raw-dylib")]
unsafe extern "system" {
    /// `GetVersionExW` lies to programs whose manifest does not name the current Windows.
    fn RtlGetVersion(version: *mut Version) -> i32;
}

#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn FindWindowW(class: *const u16, title: *const u16) -> usize;
}

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn GetActiveProcessorCount(group: u16) -> u32;
    fn GetDiskFreeSpaceExW(
        folder: *const u16,
        available: *mut u64,
        total: *mut u64,
        free: *mut u64,
    ) -> i32;
    fn GetWindowsDirectoryW(target: *mut u16, size: u32) -> u32;
    fn GlobalMemoryStatusEx(memory: *mut Memory) -> i32;
}

/// The version of windrost, if this is windrost: its `kernel32.dll` has a function that says it.
fn mi_os_version() -> Option<String> {
    type Say = unsafe extern "system" fn() -> *const i8;
    let address = find_function(c"MiosVersion")?;
    // SAFETY: it is the type of that function, and what it gives ends in a null and is never freed.
    unsafe {
        let say = std::mem::transmute::<*const c_void, Say>(address);
        Some(CStr::from_ptr(say()).to_string_lossy().into_owned())
    }
}

pub fn is_mi_os() -> bool {
    mi_os_version().is_some()
}

/// The one that the package manager of windrost keeps up to date. The record is written last: without
/// it, it has not been installed whole.
const UPDATED: &str = r"C:\Program Files\Gestor\configuracion\configuracion.exe";
const RECORD: &str = r"C:\Program Files\Gestor\configuracion\gestor.txt";

/// Whether `program` is the copy that windrost has in its own folder, which is only for when there is
/// no other.
fn is_spare(program: &Path, windows: &Path) -> bool {
    let same = |one: &Path, other: &Path| one.as_os_str().eq_ignore_ascii_case(other);
    program.parent().is_some_and(|folder| same(folder, windows))
}

/// In windrost, opens the updated one in place of the spare one, with the same arguments. If it cannot,
/// this one goes on.
pub fn has_opened_updated() -> bool {
    let is_spare = || std::env::current_exe().is_ok_and(|program| is_spare(&program, &folder()));
    if !is_mi_os() || !is_spare() || !Path::new(RECORD).is_file() {
        return false;
    }
    let mut updated = std::process::Command::new(UPDATED);
    updated.args(std::env::args_os().skip(1)).spawn().is_ok()
}

/// Whether RustShell is the desktop, as in windrost: it can also be used in Windows.
pub fn has_rust_shell() -> bool {
    // SAFETY: the name ends in a null.
    is_mi_os() || unsafe { FindWindowW(wide("RustShellV1").as_ptr(), std::ptr::null()) != 0 }
}

/// Whether this program has the rights of an administrator.
pub fn is_elevated() -> bool {
    type IsAdministrator = unsafe extern "system" fn() -> i32;
    find_in("shell32.dll", c"IsUserAnAdmin").is_some_and(|address| {
        // SAFETY: it is the type of that function.
        unsafe { std::mem::transmute::<*const c_void, IsAdministrator>(address)() != 0 }
    })
}

pub fn name() -> String {
    if let Some(version) = mi_os_version() {
        return format!("windrost {version}");
    }
    let (major, build) = version();
    windows_name(major, build)
}

/// The version of Windows, and its build.
fn version() -> (u32, u32) {
    let mut version = Version {
        size: size_of::<Version>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        text: [0; 128],
    };
    // SAFETY: the structure says its size.
    unsafe { RtlGetVersion(&mut version) };
    (version.major, version.build)
}

/// The build of Windows and that of its last update.
pub fn build() -> (u32, u32) {
    const UPDATE: Place = Place {
        root: Root::Machine,
        path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        name: "UBR",
    };
    (version().1, UPDATE.number().unwrap_or_default())
}

/// Windows 11 still says it is version 10.
fn windows_name(major: u32, build: u32) -> String {
    const FIRST_11: u32 = 22000;
    let number = match (major, build) {
        (10, FIRST_11..) => 11,
        _ => major,
    };
    format!("Windows {number} (compilación {build})")
}

/// As its maker calls it.
pub fn processor() -> String {
    const LAST: u32 = 0x8000_0004;
    if __cpuid(0x8000_0000).eax < LAST {
        return "x86-64".into();
    }
    let parts = (LAST - 2..=LAST).map(__cpuid);
    let bytes: Vec<u8> = parts
        .flat_map(|part| [part.eax, part.ebx, part.ecx, part.edx])
        .flat_map(u32::to_le_bytes)
        .take_while(|&byte| byte != 0)
        .collect();
    // Some fill it in with spaces.
    let text = String::from_utf8_lossy(&bytes);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn processors() -> u32 {
    const ALL_GROUPS: u16 = 0xFFFF;
    // SAFETY: it carries no pointers.
    unsafe { GetActiveProcessorCount(ALL_GROUPS) }
}

/// The whole memory and what is free, in bytes.
pub fn memory() -> Option<(u64, u64)> {
    let mut memory = Memory {
        size: size_of::<Memory>() as u32,
        ..Memory::default()
    };
    // SAFETY: the structure says its size.
    let done = unsafe { GlobalMemoryStatusEx(&mut memory) };
    (done != 0).then_some((memory.total, memory.free))
}

/// The one of Windows, such as `C:\\Windows`.
pub fn folder() -> PathBuf {
    let mut folder = [0; 260];
    // SAFETY: the room of the text is given.
    unsafe { GetWindowsDirectoryW(folder.as_mut_ptr(), folder.len() as u32) };
    until_null(&folder).into()
}

/// The disk the system is on, such as `C:`, its size and what is free.
pub fn disk() -> Option<(String, u64, u64)> {
    let (mut total, mut free) = (0, 0);
    let letter: String = folder().to_string_lossy().chars().take(2).collect();
    // SAFETY: the root ends in a null.
    unsafe {
        let root = wide(&format!("{letter}\\"));
        let done = GetDiskFreeSpaceExW(root.as_ptr(), null_mut(), &mut total, &mut free);
        (done != 0).then_some((letter, total, free))
    }
}

/// With at most one decimal, and a comma.
pub fn size(bytes: u64) -> String {
    const MEGABYTE: u64 = 1 << 20;
    const GIGABYTE: u64 = 1 << 30;
    // Rounded, it would be written "1024 MB".
    if bytes < GIGABYTE - MEGABYTE / 2 {
        return format!("{} MB", (bytes + MEGABYTE / 2) / MEGABYTE);
    }
    let tenths = (u128::from(bytes) * 10 + u128::from(GIGABYTE / 2)) / u128::from(GIGABYTE);
    match tenths % 10 {
        0 => format!("{} GB", tenths / 10),
        rest => format!("{},{rest} GB", tenths / 10),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_copy_of_the_system_is_spare() {
        let windows = Path::new(r"C:\Windows");
        assert!(is_spare(
            Path::new(r"c:\windows\configuracion.exe"),
            windows
        ));
        assert!(!is_spare(Path::new(UPDATED), windows));
        assert!(!is_spare(Path::new(r"C:\Windows\Temp\a.exe"), windows));
    }

    #[test]
    fn sizes() {
        assert_eq!(size(0), "0 MB");
        assert_eq!(size(640 << 20), "640 MB");
        assert_eq!(size((1 << 30) - 1), "1 GB");
        assert_eq!(size(2 << 30), "2 GB");
        assert_eq!(size((5 << 30) + (100 << 20)), "5,1 GB");
        assert_eq!(size(u64::MAX), "17179869184 GB");
    }

    #[test]
    fn names_of_windows() {
        assert_eq!(windows_name(10, 19045), "Windows 10 (compilación 19045)");
        assert_eq!(windows_name(10, 22000), "Windows 11 (compilación 22000)");
        assert_eq!(windows_name(10, 26300), "Windows 11 (compilación 26300)");
    }
}
