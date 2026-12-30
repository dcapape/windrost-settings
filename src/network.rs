//! The network cards: what the system knows of them, and the list with which one is chosen.

use crate::native::{Window, find_in, until_null};
use crate::window::{Builder, cb};
use std::cell::RefCell;
use std::ffi::c_void;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

/// An address and how many bits all those of its network share.
#[derive(Clone, PartialEq, Debug)]
pub struct Address {
    pub ip: IpAddr,
    pub length: u8,
    /// Someone has chosen it.
    pub is_manual: bool,
}

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Card {
    pub index: u32,
    pub guid: [u8; 16],
    /// How the user calls it, and what it is.
    pub name: String,
    pub description: String,
    pub mac: String,
    pub is_on: bool,
    pub is_connected: bool,
    /// In bits per second.
    pub speed: u64,
    pub received: u64,
    pub sent: u64,
    /// The IPv4 address is asked for from the network.
    pub is_automatic: bool,
    pub addresses: Vec<Address>,
    pub gateways: Vec<IpAddr>,
    /// The IPv6 one, if someone has chosen it instead of the network saying it.
    pub manual_gateway: Option<IpAddr>,
    /// Those that are used to look for names, and those that someone has chosen.
    pub dns: Vec<IpAddr>,
    pub chosen_dns: Vec<IpAddr>,
}

impl Card {
    /// Its addresses of a version. With IPv6, those of the network itself go last.
    pub fn of(&self, is_long: bool) -> Vec<&Address> {
        let all = self.addresses.iter();
        let mut all: Vec<_> = all.filter(|one| one.ip.is_ipv6() == is_long).collect();
        all.sort_by_key(|one| is_near(one.ip));
        all
    }

    pub fn gateway(&self, is_long: bool) -> Option<IpAddr> {
        let mut all = self.gateways.iter();
        all.find(|one| one.is_ipv6() == is_long).copied()
    }
}

/// Is it only valid in its own network?
fn is_near(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V6(ip) if ip.is_unicast_link_local())
}

/// `MIB_IF_ROW2`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Row {
    luid: u64,
    index: u32,
    guid: [u8; 16],
    alias: [u16; 257],
    description: [u16; 257],
    mac_length: u32,
    mac: [u8; 32],
    permanent_mac: [u8; 32],
    mtu: u32,
    kind: u32,
    others: [u32; 5],
    flags: u8,
    status: u32,
    wanted: u32,
    connected: u32,
    network: [u8; 16],
    connection: u32,
    speeds: [u64; 2],
    /// First everything received, and then everything sent.
    counters: [u64; 18],
}

const _: () = assert!(size_of::<Row>() == 1352);

/// `DNS_INTERFACE_SETTINGS`.
#[repr(C)]
struct Names {
    version: u32,
    flags: u64,
    domain: *mut u16,
    servers: *mut u16,
    search: *mut u16,
    others: [u32; 4],
    profile: *mut u16,
}

/// The functions of a library, with their types. The DLL is only loaded when a page needs it.
fn library<T: Copy>(name: &std::ffi::CStr) -> Option<T> {
    const { assert!(size_of::<T>() == size_of::<*const c_void>()) };
    let found = find_in("iphlpapi.dll", name)?;
    // SAFETY: whoever calls gives the type of that function.
    Some(unsafe { std::mem::transmute_copy(&found) })
}

/// Reads a value at a distance from the start of a structure.
unsafe fn at<T: Copy>(place: usize, offset: usize) -> T {
    // SAFETY: the caller guarantees it.
    unsafe { ((place + offset) as *const T).read_unaligned() }
}

/// The places of a linked list of `IP_ADAPTER_*`: all have the next one at the same distance.
unsafe fn list(first: usize) -> Vec<usize> {
    let mut all = Vec::new();
    let mut next = first;
    while next != 0 {
        all.push(next);
        // SAFETY: the caller guarantees it.
        next = unsafe { at(next, 8) };
    }
    all
}

/// The `SOCKET_ADDRESS` of one of its elements.
unsafe fn address(element: usize) -> Option<IpAddr> {
    const SHORT: u16 = 2;
    const LONG: u16 = 23;
    // SAFETY: the caller guarantees it.
    unsafe {
        let address: usize = at(element, 16);
        match at::<u16>(address, 0) {
            SHORT => Some(Ipv4Addr::from(at::<[u8; 4]>(address, 4)).into()),
            LONG => Some(Ipv6Addr::from(at::<[u8; 16]>(address, 8)).into()),
            _ => None,
        }
    }
}

/// Each card, even if it is switched off.
fn rows() -> Vec<Row> {
    type Get = unsafe extern "system" fn(*mut usize) -> u32;
    type Free = unsafe extern "system" fn(usize);
    let (Some(get), Some(free)) = (
        library::<Get>(c"GetIfTable2"),
        library::<Free>(c"FreeMibTable"),
    ) else {
        return Vec::new();
    };
    let mut table = 0;
    // SAFETY: the table has as many rows as it says, after its count.
    unsafe {
        if get(&mut table) != 0 {
            return Vec::new();
        }
        let count: u32 = at(table, 0);
        let rows = (0..count as usize).map(|row| at(table, 8 + row * size_of::<Row>()));
        let rows = rows.collect();
        free(table);
        rows
    }
}

/// The IPv6 gateways that someone has chosen, with the number of their card.
fn manual_gateways() -> Vec<(u32, IpAddr)> {
    type Get = unsafe extern "system" fn(u16, *mut usize) -> u32;
    type Free = unsafe extern "system" fn(usize);
    const LONG: u16 = 23;
    const ROW: usize = 104;
    const MANUAL: u32 = 0;
    let (Some(get), Some(free)) = (
        library::<Get>(c"GetIpForwardTable2"),
        library::<Free>(c"FreeMibTable"),
    ) else {
        return Vec::new();
    };
    let mut table = 0;
    let mut all = Vec::new();
    // SAFETY: the table has as many `MIB_IPFORWARD_ROW2` as it says, after its count.
    unsafe {
        if get(LONG, &mut table) != 0 {
            return all;
        }
        let count: u32 = at(table, 0);
        for row in (0..count as usize).map(|row| table + 8 + row * ROW) {
            let next = Ipv6Addr::from(at::<[u8; 16]>(row, 44 + 8));
            let is_default = at::<u8>(row, 40) == 0;
            if is_default && at::<u32>(row, 100) == MANUAL && !next.is_unspecified() {
                all.push((at(row, 8), next.into()));
            }
        }
        free(table);
    }
    all
}

/// Those someone has chosen to look for names. Older versions of Windows do not say it.
fn chosen_dns(guid: &[u8; 16], is_long: bool) -> Vec<IpAddr> {
    type Get = unsafe extern "system" fn(*const [u8; 16], *mut Names) -> u32;
    type Free = unsafe extern "system" fn(*mut Names);
    const VERSION: u32 = 1;
    const IS_LONG: u64 = 1;
    const SERVERS: u64 = 2;
    let (Some(get), Some(free)) = (
        library::<Get>(c"GetInterfaceDnsSettings"),
        library::<Free>(c"FreeInterfaceDnsSettings"),
    ) else {
        return Vec::new();
    };
    let none = std::ptr::null_mut();
    let mut names = Names {
        version: VERSION,
        flags: SERVERS | if is_long { IS_LONG } else { 0 },
        domain: none,
        servers: none,
        search: none,
        others: [0; 4],
        profile: none,
    };
    // SAFETY: the pointers are valid during the calls, and the text ends in a null.
    let text = unsafe {
        if get(guid, &mut names) != 0 {
            return Vec::new();
        }
        let text = match names.servers.is_null() {
            true => String::new(),
            false => {
                let size = (0..).take_while(|&at| *names.servers.add(at) != 0).count();
                String::from_utf16_lossy(std::slice::from_raw_parts(names.servers, size))
            }
        };
        free(&mut names);
        text
    };
    split_addresses(&text)
}

pub fn split_addresses(text: &str) -> Vec<IpAddr> {
    let all = text.split([',', ' ', ';']);
    all.filter_map(|one| one.parse().ok()).collect()
}

/// Those that Windows puts when there is none.
fn is_filler(ip: &IpAddr) -> bool {
    matches!(ip, IpAddr::V6(ip) if ip.segments()[0] == 0xFEC0)
}

/// What the addresses are, of the cards that are on.
fn add_addresses(cards: &mut [Card]) {
    type Get = unsafe extern "system" fn(u32, u32, usize, *mut u64, *mut u32) -> u32;
    const WITH_GATEWAYS: u32 = 0x80;
    const TOO_SMALL: u32 = 111;
    const DHCP: u32 = 0x4;
    const MANUAL: u32 = 1;
    let Some(get) = library::<Get>(c"GetAdaptersAddresses") else {
        return;
    };
    let mut data = vec![0u64; 2048];
    // SAFETY: the size of the room is given, and the lists are inside.
    unsafe {
        loop {
            let mut size = 8 * data.len() as u32;
            match get(0, WITH_GATEWAYS, 0, data.as_mut_ptr(), &mut size) {
                0 => break,
                TOO_SMALL => data = vec![0; size as usize / 8 + 1024],
                _ => return,
            }
        }
        for place in list(data.as_ptr() as usize) {
            let numbers: [u32; 2] = [at(place, 4), at(place, 108)];
            let Some(card) = cards.iter_mut().find(|card| numbers.contains(&card.index)) else {
                continue;
            };
            card.is_automatic = at::<u32>(place, 92) & DHCP != 0;
            for one in list(at(place, 24)) {
                card.addresses.extend(address(one).map(|ip| Address {
                    ip,
                    length: at(one, 56),
                    is_manual: at::<u32>(one, 32) == MANUAL,
                }));
            }
            let all = |first| list(first).into_iter().filter_map(|one| address(one));
            card.dns = all(at(place, 48)).filter(|ip| !is_filler(ip)).collect();
            card.gateways = all(at(place, 208)).collect();
        }
    }
}

/// The real cards, and those that are being used.
pub fn cards() -> Vec<Card> {
    const LOOPBACK: u32 = 24;
    const TUNNEL: u32 = 131;
    const HARDWARE: u8 = 0x1;
    /// What some programs put in between, which is not a card.
    const FILTER: u8 = 0x2;
    const UP: u32 = 1;
    let rows = rows().into_iter().filter(|row| {
        let is_card = ![LOOPBACK, TUNNEL].contains(&row.kind) && row.flags & FILTER == 0;
        is_card && (row.flags & HARDWARE != 0 || row.status == UP)
    });
    let mut cards: Vec<Card> = rows
        .map(|row| {
            let mac = &row.mac[..(row.mac_length as usize).min(row.mac.len())];
            let mac: Vec<String> = mac.iter().map(|byte| format!("{byte:02X}")).collect();
            let speed = row.speeds[0].max(row.speeds[1]);
            Card {
                index: row.index,
                guid: row.guid,
                name: until_null(&row.alias),
                description: until_null(&row.description),
                mac: mac.join("-"),
                is_on: row.wanted == UP,
                is_connected: row.status == UP,
                // Without a connection it is the largest number.
                speed: if speed >= u64::MAX >> 1 { 0 } else { speed },
                received: row.counters[0],
                sent: row.counters[9],
                ..Card::default()
            }
        })
        // The ones Windows hides.
        .filter(|card| !card.name.contains("* "))
        .collect();
    add_addresses(&mut cards);
    let gateways = manual_gateways();
    for card in cards.iter_mut().filter(|card| card.is_on) {
        let [short, long] = [false, true].map(|is_long| chosen_dns(&card.guid, is_long));
        card.chosen_dns = [short, long].concat();
        let mut gateways = gateways.iter();
        let gateway = gateways.find(|(index, _)| *index == card.index);
        card.manual_gateway = gateway.map(|&(_, ip)| ip);
    }
    cards
}

/// `1 Gbps`, with at most one decimal.
pub fn write_speed(bits: u64) -> String {
    let (unit, name) = match bits {
        1_000_000_000.. => (1_000_000_000, "Gbps"),
        1_000_000.. => (1_000_000, "Mbps"),
        _ => (1000, "Kbps"),
    };
    let tenths = bits * 10 / unit;
    match tenths % 10 {
        0 => format!("{} {name}", tenths / 10),
        rest => format!("{},{rest} {name}", tenths / 10),
    }
}

// --- Choosing one ---

/// Its number. It is the same in all the pages.
static CHOSEN: AtomicU32 = AtomicU32::new(0);

pub struct Cards {
    choice: Window,
    all: RefCell<Vec<Card>>,
}

impl Cards {
    pub const ID: u16 = 200;

    pub fn build(builder: &mut Builder) -> Self {
        Self {
            choice: builder.choice("Adaptador", Self::ID),
            all: RefCell::default(),
        }
    }

    /// Reads everything again.
    pub fn refresh(&self) {
        let new = cards();
        let names = |all: &[Card]| -> Vec<String> {
            let all = all.iter().map(|card| card.name.clone());
            all.collect()
        };
        let is_same = names(&new) == names(&self.all.borrow());
        if self.choice.send(cb::IS_OPEN, 0, 0) != 0 {
            // While someone is choosing, the list does not change.
            return;
        }
        if !is_same {
            self.choice.send(cb::RESET, 0, 0);
            for card in &new {
                self.choice.send_text(cb::ADD, &card.name);
            }
        }
        // It would open with nothing inside.
        self.choice.enable(!new.is_empty());
        *self.all.borrow_mut() = new;
        let chosen = self.chosen().map_or(0, |card| card.index);
        let index = self
            .all
            .borrow()
            .iter()
            .position(|card| card.index == chosen);
        let index = index.unwrap_or(usize::MAX);
        if self.choice.send(cb::GET_SELECTED, 0, 0) as usize != index {
            self.choice.send(cb::SET_SELECTED, index, 0);
        }
    }

    /// Without having chosen any, the one that goes to the Internet.
    pub fn chosen(&self) -> Option<Card> {
        let all = self.all.borrow();
        let index = CHOSEN.load(Relaxed);
        let chosen = all.iter().find(|card| card.index == index);
        let used = || all.iter().find(|card| !card.gateways.is_empty());
        let connected = || all.iter().find(|card| card.is_connected);
        let first = || all.first();
        let found = chosen.or_else(used).or_else(connected).or_else(first);
        found.cloned()
    }

    /// Says whether another one has been chosen.
    pub fn choose(&self) -> bool {
        let before = self.chosen().map(|card| card.index);
        let index = self.choice.send(cb::GET_SELECTED, 0, 0) as usize;
        let now = self.all.borrow().get(index).map(|card| card.index);
        if let Some(now) = now {
            CHOSEN.store(now, Relaxed);
        }
        now.is_some() && now != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speeds() {
        assert_eq!(write_speed(1_000_000_000), "1 Gbps");
        assert_eq!(write_speed(2_500_000_000), "2,5 Gbps");
        assert_eq!(write_speed(100_000_000), "100 Mbps");
        assert_eq!(write_speed(144_400_000), "144,4 Mbps");
        assert_eq!(write_speed(56_000), "56 Kbps");
    }

    #[test]
    fn lists_of_addresses() {
        let all = split_addresses("1.1.1.1,8.8.8.8");
        assert_eq!(
            all,
            ["1.1.1.1", "8.8.8.8"].map(|ip| ip.parse::<IpAddr>().unwrap())
        );
        assert_eq!(split_addresses("::1 x"), ["::1".parse::<IpAddr>().unwrap()]);
        assert!(split_addresses("").is_empty());
    }

    /// It only looks at the network of this computer.
    #[test]
    fn cards_of_this_computer() {
        for card in cards() {
            assert!(!card.name.is_empty());
            assert!(card.addresses.iter().all(|one| one.length <= 128));
            assert!(card.is_on || card.addresses.is_empty());
        }
    }
}
