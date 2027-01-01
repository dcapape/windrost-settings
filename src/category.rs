//! Of which kind the network of each card is: a public one, or one of those that are trusted. Each
//! network keeps its own, and the firewall has different rules for each kind. In Windows it is said
//! by its list of networks, and in windrost by `iphlpapi.dll`.

use crate::com::{ANYWHERE, Guid, Object, create, guid};
use crate::native::find_in;
use crate::system;
use std::ffi::{CStr, c_void};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Category {
    Public,
    Private,
    /// That of a company, which is decided by its server.
    Domain,
}

/// The ones that can be chosen, in the order of the list.
pub const CHOICES: [(Category, &str); 2] = [
    (Category::Public, "Red pública (recomendado)"),
    (Category::Private, "Red privada"),
];

pub const DOMAIN: &str = "Red de dominio";

/// What goes before the choice when this program opens itself again with permission.
const ORDER: &str = "tipo de red ";

const MANAGER_CLASS: Guid = guid(0xDCB00C01_570F_4A9B_8D69_199FDBA5723B);
const MANAGER: Guid = guid(0xDCB00000_570F_4A9B_8D69_199FDBA5723B);

/// The functions of windrost.
fn own<T: Copy>(name: &CStr) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<*const c_void>()) };
    let found = find_in("iphlpapi.dll", name)?;
    // SAFETY: whoever calls gives the type of that function.
    Some(unsafe { std::mem::transmute_copy(&found) })
}

/// The `INetwork` in which a card of Windows is.
fn network_of(card: &[u8; 16]) -> Option<Object> {
    type Next = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void, *mut u32) -> i32;
    type Give = unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
    let manager = create(&MANAGER_CLASS, ANYWHERE, &MANAGER)?;
    // SAFETY: they are the places of `GetNetworkConnections`, `Next`, `GetAdapterId` and `GetNetwork`
    // in their interfaces, according to `netlistmgr.h`.
    unsafe {
        let all = Object::given(|target| manager.method::<Give>(9)(manager.0, target))?;
        loop {
            let mut count = 0;
            let next = |target| all.method::<Next>(8)(all.0, 1, target, &mut count);
            let connection = Object::given(next)?;
            if connection.get::<[u8; 16]>(12).as_ref() == Some(card) {
                let give = |target| connection.method::<Give>(7)(connection.0, target);
                return Object::given(give);
            }
        }
    }
}

impl Category {
    /// `None` if the card is in no network.
    pub fn read(card: &[u8; 16]) -> Option<Self> {
        let number = match system::is_mi_os() {
            true => own::<extern "system" fn() -> u32>(c"MiosGetCategory")?(),
            // SAFETY: it is the place of `GetCategory`.
            false => unsafe { network_of(card)?.get::<u32>(18)? },
        };
        match (number, system::is_mi_os()) {
            (0, _) => Some(Self::Public),
            (1, _) => Some(Self::Private),
            (2, false) => Some(Self::Domain),
            _ => None,
        }
    }

    /// What has to be run for that card.
    pub fn order(self, card: &[u8; 16]) -> String {
        let card: String = card.iter().map(|byte| format!("{byte:02x}")).collect();
        let name = match self {
            Self::Private => "privada",
            _ => "pública",
        };
        format!("{ORDER}{name} {card}")
    }

    pub fn from_order(order: &str) -> Option<(Self, [u8; 16])> {
        let (name, card) = order.strip_prefix(ORDER)?.split_once(' ')?;
        let category = match name {
            "privada" => Self::Private,
            "pública" => Self::Public,
            _ => return None,
        };
        let number = (card.len() == 32).then(|| u128::from_str_radix(card, 16).ok())??;
        Some((category, number.to_be_bytes()))
    }

    /// It needs an administrator.
    pub fn apply(self, card: &[u8; 16]) -> Result<(), String> {
        type Set = unsafe extern "system" fn(*mut c_void, u32) -> i32;
        const MISSING: &str = "El adaptador ya no está en ninguna red.";
        let number = u32::from(self == Self::Private);
        if system::is_mi_os() {
            let set = own::<extern "system" fn(u32) -> u32>(c"MiosSetCategory");
            let set = set.ok_or("Esta versión de windrost no tiene tipos de red.")?;
            return match set(number) {
                0 => Ok(()),
                error => Err(std::io::Error::from_raw_os_error(error as i32).to_string()),
            };
        }
        let network = network_of(card).ok_or(MISSING)?;
        // SAFETY: it is the place of `SetCategory`.
        match unsafe { network.method::<Set>(19)(network.0, number) } {
            0.. => Ok(()),
            error => Err(std::io::Error::from_raw_os_error(error).to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orders() {
        let card = [0xAB; 16];
        for (category, _) in CHOICES {
            let order = category.order(&card);
            assert_eq!(Category::from_order(&order), Some((category, card)));
        }
        for bad in [
            "tipo de red",
            "tipo de red privada",
            "tipo de red privada 12",
            "tipo de red dominio abababababababababababababababab",
            "tipo de red privada +babababababababababababababababa &",
        ] {
            assert_eq!(Category::from_order(bad), None, "{bad}");
        }
    }

    /// It only reads, in this same computer.
    #[test]
    fn each_card_has_one_or_none() {
        for card in crate::network::cards() {
            let category = Category::read(&card.guid);
            println!("{}: {category:?}", card.name);
            assert!(category.is_none() || card.is_connected);
        }
    }
}
