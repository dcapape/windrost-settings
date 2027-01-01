//! Changing the network with the programs of the system, `netsh.exe` and `ipconfig.exe`, which are
//! the same in Windows and in windrost. Only an administrator can: this program opens itself again with
//! permission, and that other one is what runs them. The clock and the page file are set in the same
//! way.

use crate::category::Category;
use crate::memory;
use crate::native::{Window, decode_console, run_as_administrator, wm};
use crate::network::Card;
use crate::system;
use std::net::IpAddr;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// The argument with which this program opens itself again, before what has to be run.
pub const APPLY: &str = "--aplicar";

/// What one of the two versions of the protocol has to use.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Wanted {
    /// The address, its length and the gateway. Without it, they are asked for from the network.
    pub address: Option<(IpAddr, u8, Option<IpAddr>)>,
    /// Whom to ask for names. Without any, whoever the network says.
    pub dns: Vec<IpAddr>,
}

impl Wanted {
    /// What the card is using now.
    pub fn of(card: &Card, is_long: bool) -> Self {
        let address = match is_long {
            false if card.is_automatic => None,
            false => card.of(false).first().copied(),
            true => card.of(true).into_iter().find(|one| one.is_manual),
        };
        let gateway = match is_long {
            true => card.manual_gateway,
            false => card.gateway(false),
        };
        let dns = card.chosen_dns.iter().filter(|ip| ip.is_ipv6() == is_long);
        Self {
            address: address.map(|one| (one.ip, one.length, gateway)),
            dns: dns.copied().collect(),
        }
    }
}

/// `255.255.255.0` for 24.
pub fn write_mask(length: u8) -> String {
    let bits = u32::MAX.checked_shl(32 - u32::from(length)).unwrap_or(0);
    std::net::Ipv4Addr::from(bits).to_string()
}

/// The other way around, or how many bits it is worth, in writing.
pub fn read_mask(text: &str) -> Option<u8> {
    let text = text.trim().trim_start_matches('/');
    if let Ok(length) = text.parse() {
        return (1..=32).contains(&length).then_some(length);
    }
    let bits = text.parse::<std::net::Ipv4Addr>().ok()?.to_bits();
    let length = bits.leading_ones();
    (length > 0 && length + bits.trailing_zeros() == 32).then_some(length as u8)
}

/// What has to be run to go from `now` to `wanted`: only what is different, because `netsh` fails
/// when asking for what there already is.
pub fn changes(name: &str, is_long: bool, now: &Wanted, wanted: &Wanted) -> Vec<String> {
    let version = if is_long { "ipv6" } else { "ipv4" };
    let mut all = Vec::new();
    let mut add = |text: String| all.push(format!("netsh interface {version} {text}"));
    if now.address != wanted.address {
        match (is_long, wanted.address) {
            (false, None) => add(format!(r#"set address name="{name}" source=dhcp"#)),
            (false, Some((ip, length, gateway))) => {
                let mask = write_mask(length);
                let gateway = gateway.map_or("none".into(), |ip| ip.to_string());
                add(format!(
                    r#"set address name="{name}" source=static address={ip} mask={mask} gateway={gateway}"#
                ));
            }
            (true, wanted) => {
                // They are added to the ones there already are: the old ones have to be removed.
                let (old, new) = (now.address, wanted);
                let place = |one: Option<(IpAddr, u8, _)>| one.map(|one| (one.0, one.1));
                let gateway = |one: Option<(IpAddr, u8, Option<IpAddr>)>| one.and_then(|one| one.2);
                if place(old) != place(new) {
                    if let Some((ip, _)) = place(old) {
                        add(format!(r#"delete address interface="{name}" address={ip}"#));
                    }
                    if let Some((ip, length)) = place(new) {
                        add(format!(
                            r#"add address interface="{name}" address={ip}/{length}"#
                        ));
                    }
                }
                if gateway(old) != gateway(new) {
                    if let Some(ip) = gateway(old) {
                        add(format!(
                            r#"delete route prefix=::/0 interface="{name}" nexthop={ip}"#
                        ));
                    }
                    if let Some(ip) = gateway(new) {
                        add(format!(
                            r#"add route prefix=::/0 interface="{name}" nexthop={ip}"#
                        ));
                    }
                }
            }
        }
    }
    if now.dns != wanted.dns {
        match wanted.dns.first() {
            None => add(format!(r#"set dnsservers name="{name}" source=dhcp"#)),
            Some(first) => add(format!(
                r#"set dnsservers name="{name}" source=static address={first} register=primary validate=no"#
            )),
        }
        for (at, ip) in wanted.dns.iter().enumerate().skip(1) {
            let index = at + 1;
            add(format!(
                r#"add dnsservers name="{name}" address={ip} index={index} validate=no"#
            ));
        }
    }
    all
}

pub fn switch(name: &str, is_on: bool) -> String {
    let how = if is_on { "enabled" } else { "disabled" };
    format!(r#"netsh interface set interface name="{name}" admin={how}"#)
}

pub fn rename(name: &str, new: &str) -> String {
    format!(r#"netsh interface set interface name="{name}" newname="{new}""#)
}

pub fn renew(name: &str) -> String {
    format!(r#"ipconfig /renew "{name}""#)
}

// --- Running them ---

static IS_RUNNING: AtomicBool = AtomicBool::new(false);
static RESULT: Mutex<Option<Result<(), String>>> = Mutex::new(None);

pub fn is_running() -> bool {
    IS_RUNNING.load(Relaxed)
}

/// Runs them on another thread, because they may take long. When they end, the window receives
/// `wm::NETWORK_DONE`.
pub fn start(window: Window, orders: Vec<String>) {
    if orders.is_empty() || IS_RUNNING.swap(true, Relaxed) {
        return;
    }
    std::thread::spawn(move || {
        let result = carry_out(&orders);
        if let Ok(mut place) = RESULT.lock() {
            *place = Some(result);
        }
        IS_RUNNING.store(false, Relaxed);
        window.post(wm::NETWORK_DONE, 0, 0);
    });
}

/// How they have ended.
pub fn take_result() -> Result<(), String> {
    let result = RESULT.lock().ok().and_then(|mut result| result.take());
    result.unwrap_or(Ok(()))
}

/// Runs them, and asks for permission if it is needed. Not getting it is not a failure.
pub fn carry_out(orders: &[String]) -> Result<(), String> {
    match system::is_elevated() {
        true => run(orders),
        false => ask_for_permission(orders),
    }
}

/// One by one, until one fails.
fn run(orders: &[String]) -> Result<(), String> {
    const WITHOUT_CONSOLE: u32 = 0x0800_0000;
    let folder = system::folder();
    for order in orders {
        // These two need no other program.
        if let Some(choice) = memory::Choice::from_order(order) {
            choice.keep()?;
            continue;
        }
        if let Some((category, card)) = Category::from_order(order) {
            category.apply(&card)?;
            continue;
        }
        let (program, arguments) = order.split_once(' ').unwrap_or((order, ""));
        let path: PathBuf = folder.join("System32").join(format!("{program}.exe"));
        let output = Command::new(&path)
            .raw_arg(arguments)
            .creation_flags(WITHOUT_CONSOLE)
            .output()
            .map_err(|error| format!("No se puede abrir {}: {error}", path.display()))?;
        if !output.status.success() {
            let text = decode_console(&[output.stdout, output.stderr].concat());
            return Err(match text.trim() {
                "" => format!("{program} ha fallado."),
                text => text.into(),
            });
        }
    }
    Ok(())
}

/// In hexadecimal: this way it does not matter which quotes they have.
fn encode(orders: &[String]) -> String {
    let bytes = orders.join("\n").into_bytes();
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Only what this program asks for.
fn decode(text: &str) -> Option<Vec<String>> {
    let bytes = text.as_bytes().chunks(2);
    let bytes = bytes.map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok());
    let text = String::from_utf8(bytes.collect::<Option<Vec<u8>>>()?).ok()?;
    let orders: Vec<String> = text.split('\n').map(String::from).collect();
    let is_ours = |order: &String| {
        let starts = ["netsh interface ", "ipconfig /renew ", "w32tm /"];
        starts.iter().any(|start| order.starts_with(start))
            || memory::Choice::from_order(order).is_some()
            || Category::from_order(order).is_some()
    };
    orders.iter().all(is_ours).then_some(orders)
}

fn ask_for_permission(orders: &[String]) -> Result<(), String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let arguments = format!("{APPLY} {}", encode(orders));
    run_as_administrator(&program, &arguments)
}

/// What the program does when it has been opened with permission. It says by itself what fails.
pub fn apply(encoded: &str) -> bool {
    let result = match decode(encoded) {
        Some(orders) => run(&orders),
        None => Err("La solicitud de cambio no es válida.".into()),
    };
    if let Err(problem) = &result {
        Window(0).error(&format!("No se ha podido cambiar.\r\n\r\n{problem}"));
    }
    result.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn masks() {
        assert_eq!(write_mask(24), "255.255.255.0");
        assert_eq!(write_mask(0), "0.0.0.0");
        assert_eq!(write_mask(32), "255.255.255.255");
        assert_eq!(read_mask("255.255.255.0"), Some(24));
        assert_eq!(read_mask(" 16 "), Some(16));
        assert_eq!(read_mask("/8"), Some(8));
        for bad in ["255.0.255.0", "0.0.0.0", "0", "33", "x", ""] {
            assert_eq!(read_mask(bad), None, "{bad}");
        }
    }

    #[test]
    fn short_changes() {
        let automatic = Wanted::default();
        let manual = Wanted {
            address: Some((ip("10.0.0.2"), 24, Some(ip("10.0.0.1")))),
            dns: vec![ip("1.1.1.1"), ip("8.8.8.8")],
        };
        let start = "netsh interface ipv4";
        assert_eq!(
            changes("Mi red", false, &automatic, &manual),
            [
                format!(
                    r#"{start} set address name="Mi red" source=static address=10.0.0.2 mask=255.255.255.0 gateway=10.0.0.1"#
                ),
                format!(
                    r#"{start} set dnsservers name="Mi red" source=static address=1.1.1.1 register=primary validate=no"#
                ),
                format!(
                    r#"{start} add dnsservers name="Mi red" address=8.8.8.8 index=2 validate=no"#
                ),
            ]
        );
        assert_eq!(
            changes("Mi red", false, &manual, &automatic),
            [
                format!(r#"{start} set address name="Mi red" source=dhcp"#),
                format!(r#"{start} set dnsservers name="Mi red" source=dhcp"#),
            ]
        );
        assert!(changes("Mi red", false, &manual, &manual).is_empty());
    }

    #[test]
    fn long_changes() {
        let old = Wanted {
            address: Some((ip("2001:db8::2"), 64, Some(ip("fe80::1")))),
            dns: Vec::new(),
        };
        let mut new = old.clone();
        new.address = Some((ip("2001:db8::3"), 64, Some(ip("fe80::1"))));
        let start = "netsh interface ipv6";
        assert_eq!(
            changes("E", true, &old, &new),
            [
                format!(r#"{start} delete address interface="E" address=2001:db8::2"#),
                format!(r#"{start} add address interface="E" address=2001:db8::3/64"#),
            ]
        );
        assert_eq!(
            changes("E", true, &old, &Wanted::default()),
            [
                format!(r#"{start} delete address interface="E" address=2001:db8::2"#),
                format!(r#"{start} delete route prefix=::/0 interface="E" nexthop=fe80::1"#),
            ]
        );
    }

    #[test]
    fn orders_in_an_argument() {
        let category = Category::Private.order(&[7; 16]);
        let orders = vec![switch("Red ñ", false), renew("Red ñ"), category];
        assert_eq!(decode(&encode(&orders)), Some(orders));
        assert_eq!(decode(&encode(&["cmd /c dir".into()])), None);
        assert_eq!(decode("xx"), None);
    }
}
