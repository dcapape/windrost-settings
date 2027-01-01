//! The few settings that no function gives: those of the taskbar, of how everything looks, of the
//! network time and of the page file. And the keys of the installed applications, which are only
//! in the registry.

use crate::native::{until_null, wide};
use std::ffi::c_void;
use std::io;
use std::ptr::{null, null_mut};

#[link(name = "advapi32", kind = "raw-dylib")]
unsafe extern "system" {
    fn RegGetValueW(
        key: isize,
        path: *const u16,
        name: *const u16,
        kinds: u32,
        kind: *mut u32,
        data: *mut c_void,
        size: *mut u32,
    ) -> u32;
    fn RegOpenKeyExW(
        key: isize,
        path: *const u16,
        options: u32,
        access: u32,
        opened: *mut usize,
    ) -> u32;
    fn RegEnumKeyExW(
        key: usize,
        index: u32,
        name: *mut u16,
        size: *mut u32,
        reserved: usize,
        class: *mut u16,
        class_size: *mut u32,
        modified: *mut u64,
    ) -> u32;
    fn RegCloseKey(key: usize) -> u32;
    fn RegSetKeyValueW(
        key: isize,
        path: *const u16,
        name: *const u16,
        kind: u32,
        data: *const c_void,
        size: u32,
    ) -> u32;
}

#[derive(Clone, Copy)]
pub enum Root {
    User = 0x8000_0001_u32 as i32 as isize,
    Machine = 0x8000_0002_u32 as i32 as isize,
}

/// A key and one of its values.
pub struct Place {
    pub root: Root,
    pub path: &'static str,
    pub name: &'static str,
}

impl Place {
    /// `kinds` says which ones are valid. The size that has been read is in bytes.
    fn read<T: Copy>(&self, kinds: u32, mut data: T) -> Option<T> {
        let (path, name) = (wide(self.path), wide(self.name));
        let mut size = size_of::<T>() as u32;
        let root = self.root as isize;
        // SAFETY: the texts end in a null and the size of the room is given.
        let status = unsafe {
            let target = (&raw mut data).cast();
            let (path, name) = (path.as_ptr(), name.as_ptr());
            RegGetValueW(root, path, name, kinds, null_mut(), target, &mut size)
        };
        (status == 0).then_some(data)
    }

    pub fn number(&self) -> Option<u32> {
        const ONLY_DWORD: u32 = 0x10;
        self.read(ONLY_DWORD, 0)
    }

    pub fn long_number(&self) -> Option<i64> {
        const ONLY_QWORD: u32 = 0x40;
        self.read(ONLY_QWORD, 0)
    }

    pub fn text(&self) -> Option<String> {
        const ONLY_TEXT: u32 = 0x2;
        let text = self.read(ONLY_TEXT, [0; 2048])?;
        Some(until_null(&text))
    }

    /// Those of a `REG_MULTI_SZ`.
    pub fn texts(&self) -> Option<Vec<String>> {
        const ONLY_TEXTS: u32 = 0x20;
        let units = self.read(ONLY_TEXTS, [0_u16; 1024])?;
        let texts = units.split(|&unit| unit == 0);
        let texts = texts.take_while(|text| !text.is_empty());
        Some(texts.map(String::from_utf16_lossy).collect())
    }

    pub fn set_texts(&self, texts: &[String]) -> io::Result<()> {
        const TEXTS: u32 = 7;
        let units = texts.iter().flat_map(|text| wide(text)).chain([0]);
        let data: Vec<u8> = units.flat_map(u16::to_le_bytes).collect();
        self.write(TEXTS, &data)
    }

    /// With its size, which cannot be larger than this.
    pub fn bytes(&self) -> Option<Vec<u8>> {
        const ONLY_BYTES: u32 = 0x8;
        // They start with their size.
        let data = self.read(ONLY_BYTES, [0_u8; 256])?;
        let size = u32::from_le_bytes(data[..4].try_into().ok()?) as usize;
        Some(data.get(..size)?.to_vec())
    }

    pub fn set_bytes(&self, data: &[u8]) -> io::Result<()> {
        const BYTES: u32 = 3;
        self.write(BYTES, data)
    }

    pub fn set_text(&self, text: &str) -> io::Result<()> {
        const TEXT: u32 = 1;
        let data: Vec<u8> = wide(text).into_iter().flat_map(u16::to_le_bytes).collect();
        self.write(TEXT, &data)
    }

    pub fn set_number(&self, number: u32) -> io::Result<()> {
        const DWORD: u32 = 4;
        self.write(DWORD, &number.to_le_bytes())
    }

    fn write(&self, kind: u32, data: &[u8]) -> io::Result<()> {
        let (path, name) = (wide(self.path), wide(self.name));
        let root = self.root as isize;
        // SAFETY: the texts end in a null and the size of the data is its own.
        let status = unsafe {
            let (path, name) = (path.as_ptr(), name.as_ptr());
            RegSetKeyValueW(
                root,
                path,
                name,
                kind,
                data.as_ptr().cast(),
                data.len() as u32,
            )
        };
        match status {
            0 => Ok(()),
            error => Err(io::Error::from_raw_os_error(error as i32)),
        }
    }
}

/// Which registry is read: that of the programs of 64 bits, or that of those of 32, which Windows
/// keeps apart. In windrost there may be only one, and then both give the same.
pub const OF_64: u32 = 0x0100;
pub const OF_32: u32 = 0x0200;

/// A key opened to read it, which is closed when it is dropped.
struct Open(usize);

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: the key is ours.
        unsafe { RegCloseKey(self.0) };
    }
}

fn open(root: Root, path: &str, view: u32) -> Option<Open> {
    const READ: u32 = 0x2_0019;
    let mut key = 0;
    // SAFETY: the text ends in a null.
    let status =
        unsafe { RegOpenKeyExW(root as isize, wide(path).as_ptr(), 0, READ | view, &mut key) };
    (status == 0).then_some(Open(key))
}

/// The keys inside one, in the order the system gives them.
pub fn subkeys(root: Root, path: &str, view: u32) -> Vec<String> {
    let Some(key) = open(root, path, view) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for index in 0.. {
        let mut name = [0; 256];
        let mut size = name.len() as u32;
        // SAFETY: the size of the room is given, and what is not used is nothing.
        let status = unsafe {
            RegEnumKeyExW(
                key.0,
                index,
                name.as_mut_ptr(),
                &mut size,
                0,
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        if status != 0 {
            break;
        }
        names.push(until_null(&name[..size as usize]));
    }
    names
}

/// A text of a key that is only known when it is read. Those with variables in them come expanded.
pub fn text_of(root: Root, path: &str, name: &str, view: u32) -> Option<String> {
    const TEXT: u32 = 0x2 | 0x4;
    let key = open(root, path, view)?;
    let mut text = [0; 2048];
    let mut size = (text.len() * 2) as u32;
    // SAFETY: the text ends in a null, and the size of the room is given.
    let status = unsafe {
        RegGetValueW(
            key.0 as isize,
            null(),
            wide(name).as_ptr(),
            TEXT,
            null_mut(),
            text.as_mut_ptr().cast(),
            &mut size,
        )
    };
    (status == 0).then(|| until_null(&text))
}

/// A number of a key that is only known when it is read.
pub fn number_of(root: Root, path: &str, name: &str, view: u32) -> Option<u32> {
    const ONLY_DWORD: u32 = 0x10;
    let key = open(root, path, view)?;
    let mut number = 0;
    let mut size = 4;
    // SAFETY: the text ends in a null, and the size of the room is given.
    let status = unsafe {
        RegGetValueW(
            key.0 as isize,
            null(),
            wide(name).as_ptr(),
            ONLY_DWORD,
            null_mut(),
            (&raw mut number).cast(),
            &mut size,
        )
    };
    (status == 0).then_some(number)
}
