//! What is needed to use the COM interfaces that Windows and windrost share. The library is looked for
//! when it is needed: loading it with the program would make the window open later.

use crate::native::{find_in, read_wide};
use std::ffi::c_void;
use std::ptr::null_mut;

/// `GUID`.
#[repr(C)]
#[derive(Clone, Copy, PartialEq)]
pub struct Guid(u32, u16, u16, [u8; 8]);

pub const fn guid(number: u128) -> Guid {
    Guid(
        (number >> 96) as u32,
        (number >> 80) as u16,
        (number >> 64) as u16,
        (number as u64).to_be_bytes(),
    )
}

/// A COM object, which is released when it is no longer used.
pub struct Object(pub *mut c_void);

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
    pub unsafe fn method<T: Copy>(&self, index: usize) -> T {
        const { assert!(size_of::<T>() == size_of::<usize>()) };
        // SAFETY: an object starts with the address of its table.
        unsafe { (*self.0.cast::<*const T>()).add(index).read() }
    }

    /// What a function leaves in its last argument, if it does not fail.
    pub fn given(work: impl FnOnce(*mut *mut c_void) -> i32) -> Option<Self> {
        let mut object = null_mut();
        (work(&mut object) >= 0 && !object.is_null()).then(|| Self(object))
    }

    pub fn query(&self, id: &Guid) -> Option<Self> {
        type Query = unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32;
        // SAFETY: all the interfaces start like this.
        Self::given(|target| unsafe { self.method::<Query>(0)(self.0, id, target) })
    }

    /// One of the functions that only give a value.
    ///
    /// # Safety
    ///
    /// The function in that place takes only a pointer to a `T`.
    pub unsafe fn get<T: Default>(&self, index: usize) -> Option<T> {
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
    pub unsafe fn get_text(&self, index: usize) -> Option<String> {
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
pub unsafe fn free(block: usize) {
    type Free = unsafe extern "system" fn(usize);
    if let Some(address) = find_in("ole32.dll", c"CoTaskMemFree") {
        // SAFETY: it is the type of that function, and the caller guarantees the rest.
        unsafe { std::mem::transmute::<*const c_void, Free>(address)(block) };
    }
}

/// In this process, or in any other.
pub const IN_PROCESS: u32 = 1;
pub const ANYWHERE: u32 = 0x17;

/// An object of that class. The thread that creates it is the one that uses it.
pub fn create(class: &Guid, place: u32, id: &Guid) -> Option<Object> {
    /// `COINIT_APARTMENTTHREADED` without the old DDE.
    const APARTMENT: u32 = 0x2 | 0x4;
    let start = find_in("ole32.dll", c"CoInitializeEx")?;
    let create = find_in("ole32.dll", c"CoCreateInstance")?;
    // SAFETY: they are the types of those functions. Doing it more than once does no harm, and it ends
    // with the program.
    unsafe {
        std::mem::transmute::<*const c_void, Start>(start)(0, APARTMENT);
        let create = std::mem::transmute::<*const c_void, Create>(create);
        Object::given(|target| create(class, null_mut(), place, id, target))
    }
}
