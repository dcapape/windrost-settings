//! The pages of the formats: how the user wants dates, numbers and money to be written. Each row is
//! a piece of data of the language (`LOCALE_…`) that is chosen from a list and set at once.

use crate::native::{SystemTime, Window, local_time, until_null, wide};
use crate::window::{Builder, cb};
use std::ffi::c_void;
use std::io;
use std::ptr::null;

#[link(name = "kernel32", kind = "raw-dylib")]
unsafe extern "system" {
    fn EnumDateFormatsExEx(
        callback: unsafe extern "system" fn(*const u16, u32, *mut c_void) -> i32,
        locale: *const u16,
        flags: u32,
        list: *mut c_void,
    ) -> i32;
    fn EnumTimeFormatsEx(
        callback: unsafe extern "system" fn(*const u16, *mut c_void) -> i32,
        locale: *const u16,
        flags: u32,
        list: *mut c_void,
    ) -> i32;
    fn GetCurrencyFormatEx(
        locale: *const u16,
        flags: u32,
        value: *const u16,
        format: *const c_void,
        target: *mut u16,
        size: i32,
    ) -> i32;
    fn GetDateFormatEx(
        locale: *const u16,
        flags: u32,
        date: *const SystemTime,
        format: *const u16,
        target: *mut u16,
        size: i32,
        calendar: *const u16,
    ) -> i32;
    fn GetLocaleInfoEx(locale: *const u16, kind: u32, target: *mut u16, size: i32) -> i32;
    fn GetNumberFormatEx(
        locale: *const u16,
        flags: u32,
        value: *const u16,
        format: *const c_void,
        target: *mut u16,
        size: i32,
    ) -> i32;
    fn GetTimeFormatEx(
        locale: *const u16,
        flags: u32,
        time: *const SystemTime,
        format: *const u16,
        target: *mut u16,
        size: i32,
    ) -> i32;
    fn SetLocaleInfoW(locale: u32, kind: u32, text: *const u16) -> i32;
}

/// The data that is used, with its Windows number.
mod kind {
    pub const LIST: u32 = 0x0C;
    pub const MEASURES: u32 = 0x0D;
    pub const DECIMAL: u32 = 0x0E;
    pub const THOUSANDS: u32 = 0x0F;
    pub const GROUPS: u32 = 0x10;
    pub const DIGITS: u32 = 0x11;
    pub const NEGATIVE_SIGN: u32 = 0x51;
    pub const LEADING_ZERO: u32 = 0x12;
    pub const SYMBOL: u32 = 0x14;
    pub const MONEY_DECIMAL: u32 = 0x16;
    pub const MONEY_THOUSANDS: u32 = 0x17;
    pub const MONEY_GROUPS: u32 = 0x18;
    pub const MONEY_DIGITS: u32 = 0x19;
    pub const POSITIVE_MONEY: u32 = 0x1B;
    pub const NEGATIVE_MONEY: u32 = 0x1C;
    pub const SHORT_DATE: u32 = 0x1F;
    pub const LONG_DATE: u32 = 0x20;
    pub const MORNING: u32 = 0x28;
    pub const AFTERNOON: u32 = 0x29;
    pub const SHORT_TIME: u32 = 0x79;
    pub const LONG_TIME: u32 = 0x1003;
    pub const FIRST_DAY: u32 = 0x100C;
    pub const NEGATIVE: u32 = 0x1010;
}

/// What a language says about something, with the changes of the user.
pub fn data(locale: *const u16, kind: u32) -> String {
    let mut text = [0; 256];
    // SAFETY: the room is given, and the name of the language, if there is one, ends in a null.
    unsafe { GetLocaleInfoEx(locale, kind, text.as_mut_ptr(), text.len() as i32) };
    until_null(&text)
}

fn current(kind: u32) -> String {
    data(null(), kind)
}

fn set(kind: u32, text: &str) -> io::Result<()> {
    const USER: u32 = 0x400;
    // SAFETY: the text ends in a null.
    match unsafe { SetLocaleInfoW(USER, kind, wide(text).as_ptr()) } {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}

// --- What can be chosen ---

/// A row of a list: what is set, one text for each piece of data, and how it is shown.
#[derive(Clone, PartialEq, Debug)]
struct Choice {
    values: Vec<String>,
    shown: String,
}

impl Choice {
    fn new(value: impl Into<String>, shown: impl Into<String>) -> Self {
        Self {
            values: vec![value.into()],
            shown: shown.into(),
        }
    }
}

struct Setting {
    name: &'static str,
    /// The data it changes, almost always one.
    kinds: &'static [u32],
    choices: fn() -> Vec<Choice>,
    /// How a value that is not in the list is shown.
    show: fn(&str) -> String,
}

fn as_is(value: &str) -> String {
    value.into()
}

const DATES: [Setting; 6] = [
    Setting {
        name: "Primer día de la semana",
        kinds: &[kind::FIRST_DAY],
        choices: week_days,
        show: as_is,
    },
    Setting {
        name: "Fecha corta",
        kinds: &[kind::SHORT_DATE],
        choices: || dates(1),
        show: show_date,
    },
    Setting {
        name: "Fecha larga",
        kinds: &[kind::LONG_DATE],
        choices: || dates(2),
        show: show_date,
    },
    Setting {
        name: "Hora corta",
        kinds: &[kind::SHORT_TIME],
        choices: || times(2),
        show: show_time,
    },
    Setting {
        name: "Hora larga",
        kinds: &[kind::LONG_TIME],
        choices: || times(0),
        show: show_time,
    },
    Setting {
        name: "Mañana y tarde",
        kinds: &[kind::MORNING, kind::AFTERNOON],
        choices: halves,
        show: as_is,
    },
];

const NUMBERS: [Setting; 9] = [
    Setting {
        name: "Símbolo decimal",
        kinds: &[kind::DECIMAL],
        choices: decimals,
        show: as_is,
    },
    Setting {
        name: "Decimales",
        kinds: &[kind::DIGITS],
        choices: digits,
        show: as_is,
    },
    Setting {
        name: "Separador de miles",
        kinds: &[kind::THOUSANDS],
        choices: thousands,
        show: name_spaces,
    },
    Setting {
        name: "Grupos de cifras",
        kinds: &[kind::GROUPS],
        choices: || groups(&current(kind::THOUSANDS)),
        show: as_is,
    },
    Setting {
        name: "Signo negativo",
        kinds: &[kind::NEGATIVE_SIGN],
        choices: negative_signs,
        show: as_is,
    },
    Setting {
        name: "Números negativos",
        kinds: &[kind::NEGATIVE],
        choices: || negatives(&sample(kind::DECIMAL)),
        show: as_is,
    },
    Setting {
        name: "Menores que uno",
        kinds: &[kind::LEADING_ZERO],
        choices: || leading_zeros(&current(kind::DECIMAL)),
        show: as_is,
    },
    Setting {
        name: "Separador de listas",
        kinds: &[kind::LIST],
        choices: lists,
        show: as_is,
    },
    Setting {
        name: "Sistema de medidas",
        kinds: &[kind::MEASURES],
        choices: measures,
        show: as_is,
    },
];

const MONEY: [Setting; 7] = [
    Setting {
        name: "Símbolo",
        kinds: &[kind::SYMBOL],
        choices: symbols,
        show: as_is,
    },
    Setting {
        name: "Cantidades positivas",
        kinds: &[kind::POSITIVE_MONEY],
        choices: || {
            money(
                &POSITIVE,
                &sample(kind::MONEY_DECIMAL),
                &current(kind::SYMBOL),
            )
        },
        show: as_is,
    },
    Setting {
        name: "Cantidades negativas",
        kinds: &[kind::NEGATIVE_MONEY],
        choices: || {
            money(
                &NEGATIVE,
                &sample(kind::MONEY_DECIMAL),
                &current(kind::SYMBOL),
            )
        },
        show: as_is,
    },
    Setting {
        name: "Símbolo decimal",
        kinds: &[kind::MONEY_DECIMAL],
        choices: decimals,
        show: as_is,
    },
    Setting {
        name: "Decimales",
        kinds: &[kind::MONEY_DIGITS],
        choices: digits,
        show: as_is,
    },
    Setting {
        name: "Separador de miles",
        kinds: &[kind::MONEY_THOUSANDS],
        choices: thousands,
        show: name_spaces,
    },
    Setting {
        name: "Grupos de cifras",
        kinds: &[kind::MONEY_GROUPS],
        choices: || groups(&current(kind::MONEY_THOUSANDS)),
        show: as_is,
    },
];

/// From Monday, which is how Windows numbers them here.
const DAYS: [&str; 7] = [
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
    "domingo",
];

fn numbered<'a>(shown: impl IntoIterator<Item = &'a str>) -> Vec<Choice> {
    let shown = shown.into_iter().enumerate();
    shown
        .map(|(number, shown)| Choice::new(number.to_string(), shown))
        .collect()
}

fn week_days() -> Vec<Choice> {
    numbered(DAYS)
}

/// A symbol and what it is called, which on its own would hardly be seen.
fn symbol((symbol, name): (&str, &str)) -> Choice {
    let shown = match symbol.trim() {
        "" => name.into(),
        symbol => format!("{symbol}  ({name})"),
    };
    Choice::new(symbol, shown)
}

fn decimals() -> Vec<Choice> {
    [(",", "coma"), (".", "punto")].map(symbol).into()
}

fn thousands() -> Vec<Choice> {
    let all = [
        (".", "punto"),
        (",", "coma"),
        (" ", "Espacio"),
        ("'", "apóstrofo"),
    ];
    all.map(symbol).into()
}

/// Some languages have a narrow one, or one where the line does not break.
fn name_spaces(value: &str) -> String {
    match value.trim() {
        "" if value.is_empty() => "Ninguno".into(),
        "" => "Espacio".into(),
        value => value.into(),
    }
}

fn negative_signs() -> Vec<Choice> {
    [("-", "guion"), ("\u{2212}", "signo menos")]
        .map(symbol)
        .into()
}

fn lists() -> Vec<Choice> {
    [(";", "punto y coma"), (",", "coma")].map(symbol).into()
}

fn digits() -> Vec<Choice> {
    let digits = (0..=9).map(|digits| digits.to_string());
    digits.map(|digits| Choice::new(&digits, &digits)).collect()
}

fn groups(separator: &str) -> Vec<Choice> {
    let all = [
        ("3;0", "123,456,789"),
        ("0;0", "123456789"),
        ("3;2;0", "12,34,56,789"),
    ];
    all.map(|(value, shown)| Choice::new(value, shown.replace(',', separator)))
        .into()
}

/// The number of the examples, such as "1,1".
fn sample(decimal: u32) -> String {
    format!("1{}1", current(decimal))
}

fn negatives(number: &str) -> Vec<Choice> {
    let sign = current(kind::NEGATIVE_SIGN);
    let write = |shown: &str| shown.replace('-', &sign).replace('n', number);
    let all = ["(n)", "-n", "- n", "n-", "n -"].map(write);
    numbered(all.iter().map(String::as_str))
}

fn leading_zeros(decimal: &str) -> Vec<Choice> {
    vec![
        Choice::new("1", format!("0{decimal}7")),
        Choice::new("0", format!("{decimal}7")),
    ]
}

fn measures() -> Vec<Choice> {
    numbered(["Métrico", "Estados Unidos"])
}

fn symbols() -> Vec<Choice> {
    let all = [
        ("€", "euro"),
        ("$", "dólar, peso"),
        ("£", "libra"),
        ("¥", "yen, yuan"),
    ];
    all.map(symbol).into()
}

/// In the order of `LOCALE_ICURRENCY`, and the next one in that of `LOCALE_INEGCURR`.
const POSITIVE: [&str; 4] = ["$n", "n$", "$ n", "n $"];
const NEGATIVE: [&str; 16] = [
    "($n)", "-$n", "$-n", "$n-", "(n$)", "-n$", "n-$", "n$-", "-n $", "-$ n", "n $-", "$ n-",
    "$ -n", "n- $", "($ n)", "(n $)",
];

fn money(orders: &[&str], number: &str, symbol: &str) -> Vec<Choice> {
    let sign = current(kind::NEGATIVE_SIGN);
    // The symbol goes last: it may have any letter.
    let write = |order: &&str| {
        let order = order.replace('-', &sign).replace('n', number);
        order.replace('$', symbol)
    };
    let all: Vec<String> = orders.iter().map(write).collect();
    numbered(all.iter().map(String::as_str))
}

fn halves() -> Vec<Choice> {
    let all = [("a. m.", "p. m."), ("a.m.", "p.m."), ("AM", "PM")];
    let all = all.map(|(morning, afternoon)| Choice {
        values: vec![morning.into(), afternoon.into()],
        shown: format!("{morning} / {afternoon}"),
    });
    let none = Choice {
        values: vec![String::new(); 2],
        shown: "Sin indicar".into(),
    };
    all.into_iter().chain([none]).collect()
}

// --- Dates and times ---

/// The fifth of April, so that the day and the month are not mixed up, at 9:40:07.
fn example() -> SystemTime {
    SystemTime {
        year: local_time().year,
        month: 4,
        day: 5,
        hour: 9,
        minute: 40,
        second: 7,
        ..SystemTime::default()
    }
}

fn write_date(date: &SystemTime, format: &str) -> String {
    let (format, mut text) = (wide(format), [0; 256]);
    let (room, size) = (text.as_mut_ptr(), text.len() as i32);
    // SAFETY: the format ends in a null and the room is given.
    unsafe { GetDateFormatEx(null(), 0, date, format.as_ptr(), room, size, null()) };
    until_null(&text)
}

fn write_time(time: &SystemTime, format: &str) -> String {
    let (format, mut text) = (wide(format), [0; 256]);
    // SAFETY: same as above.
    unsafe {
        let (room, size) = (text.as_mut_ptr(), text.len() as i32);
        GetTimeFormatEx(null(), 0, time, format.as_ptr(), room, size);
    }
    until_null(&text)
}

/// A date and its time, with the formats of the user.
pub fn write_moment(moment: &SystemTime) -> String {
    let date = write_date(moment, &current(kind::LONG_DATE));
    let time = write_time(moment, &current(kind::SHORT_TIME));
    format!("{date}, {time}")
}

/// Both functions that write amounts are alike.
type Write =
    unsafe extern "system" fn(*const u16, u32, *const u16, *const c_void, *mut u16, i32) -> i32;

/// An amount above zero and the same one below, with the formats of the user.
fn write_amounts(write: Write) -> String {
    let amounts = ["1234567.89", "-1234567.89"].map(|amount| {
        let (amount, mut text) = (wide(amount), [0; 256]);
        let (room, size) = (text.as_mut_ptr(), text.len() as i32);
        // SAFETY: the amount ends in a null and the room is given. Without a format it is that of the
        // user.
        unsafe { write(null(), 0, amount.as_ptr(), null(), room, size) };
        until_null(&text)
    });
    amounts.join("      ")
}

fn show_date(format: &str) -> String {
    write_date(&example(), format)
}

/// In the morning and in the afternoon.
fn show_time(format: &str) -> String {
    let morning = example();
    let afternoon = SystemTime {
        hour: morning.hour + 5,
        ..morning
    };
    let (morning, afternoon) = (write_time(&morning, format), write_time(&afternoon, format));
    format!("{morning} / {afternoon}")
}

/// Adds a format to the list that is being made.
unsafe extern "system" fn note(format: *const u16, list: *mut c_void) -> i32 {
    // SAFETY: it is the list of whoever asks, and Windows gives a text that ends in a null.
    let (list, format) = unsafe {
        let units = (0..).map(|at| *format.add(at));
        let units: Vec<u16> = units.take_while(|&unit| unit != 0).collect();
        let list = &mut *list.cast::<Vec<String>>();
        (list, String::from_utf16_lossy(&units))
    };
    if !list.contains(&format) {
        list.push(format);
    }
    1
}

unsafe extern "system" fn note_date(format: *const u16, _: u32, list: *mut c_void) -> i32 {
    // SAFETY: it is what has been received.
    unsafe { note(format, list) }
}

fn dates(flags: u32) -> Vec<Choice> {
    let mut list: Vec<String> = Vec::new();
    // SAFETY: the list lasts for the whole call.
    unsafe { EnumDateFormatsExEx(note_date, null(), flags, (&raw mut list).cast()) };
    let choices = list
        .iter()
        .map(|format| Choice::new(format, show_date(format)));
    choices.collect()
}

fn times(flags: u32) -> Vec<Choice> {
    let mut list: Vec<String> = Vec::new();
    // SAFETY: same as above.
    unsafe { EnumTimeFormatsEx(note, null(), flags, (&raw mut list).cast()) };
    let choices = list
        .iter()
        .map(|format| Choice::new(format, show_time(format)));
    choices.collect()
}

// --- The page ---

/// The first of the lists; the rest follow it.
const FIRST: u16 = 300;

struct Row {
    setting: &'static Setting,
    control: Window,
    choices: Vec<Choice>,
    /// Which one is set.
    index: usize,
}

impl Row {
    /// Reads it again, and only touches the control if something has changed.
    fn refresh(&mut self) {
        if self.is_open() {
            return;
        }
        let kinds = self.setting.kinds.iter();
        let values: Vec<String> = kinds.map(|&kind| current(kind)).collect();
        let mut choices = (self.setting.choices)();
        // One that was set in another program stays, and goes first.
        let index = choices.iter().position(|choice| choice.values == values);
        let index = index.unwrap_or_else(|| {
            let shown: Vec<_> = values
                .iter()
                .map(|value| (self.setting.show)(value))
                .collect();
            let shown = shown.join(" / ");
            choices.insert(0, Choice { values, shown });
            0
        });
        if choices != self.choices {
            self.control.send(cb::RESET, 0, 0);
            for choice in &choices {
                self.control.send_text(cb::ADD, &choice.shown);
            }
            self.choices = choices;
        }
        self.index = index;
        self.control.send(cb::SET_SELECTED, index, 0);
    }

    fn is_open(&self) -> bool {
        self.control.send(cb::IS_OPEN, 0, 0) != 0
    }

    /// Sets what has been chosen. Says whether it was another one.
    fn apply(&self) -> io::Result<bool> {
        if self.is_open() {
            return Ok(false);
        }
        let index = self.control.send(cb::GET_SELECTED, 0, 0) as usize;
        let choice = self.choices.get(index).filter(|_| index != self.index);
        let Some(choice) = choice else {
            return Ok(false);
        };
        for (&kind, value) in self.setting.kinds.iter().zip(&choice.values) {
            set(kind, value)?;
        }
        Ok(true)
    }
}

/// How everything that is chosen in the page is seen together.
pub struct Example {
    control: Window,
    write: fn() -> String,
}

impl Example {
    fn build(builder: &mut Builder, write: fn() -> String) -> Self {
        let control = builder.example();
        Self { control, write }
    }

    fn refresh(&self) {
        let text = (self.write)();
        if self.control.text() != text {
            self.control.set_text(&text);
        }
    }
}

pub struct Formats {
    example: Example,
    rows: Vec<Row>,
}

impl Formats {
    /// The one of the dates, which goes before what else its page has.
    pub fn example(builder: &mut Builder) -> Example {
        Example::build(builder, || write_moment(&example()))
    }

    pub fn dates(builder: &mut Builder, example: Example) -> Self {
        Self::build(builder, &DATES, example)
    }

    pub fn numbers(builder: &mut Builder) -> Self {
        let example = Example::build(builder, || write_amounts(GetNumberFormatEx));
        Self::build(builder, &NUMBERS, example)
    }

    pub fn money(builder: &mut Builder) -> Self {
        let example = Example::build(builder, || write_amounts(GetCurrencyFormatEx));
        Self::build(builder, &MONEY, example)
    }

    fn build(builder: &mut Builder, settings: &'static [Setting], example: Example) -> Self {
        let rows = settings.iter().zip(FIRST..).map(|(setting, id)| Row {
            setting,
            control: builder.choice(setting.name, id),
            choices: Vec::new(),
            index: 0,
        });
        let mut formats = Self {
            example,
            rows: rows.collect(),
        };
        formats.refresh();
        formats
    }

    pub fn refresh(&mut self) {
        self.example.refresh();
        self.rows.iter_mut().for_each(Row::refresh);
    }

    /// Says whether something has been chosen.
    pub fn command(&self, id: u16, notice: u16) -> bool {
        id >= FIRST && cb::has_chosen(notice)
    }

    pub fn apply(&mut self) -> Result<(), String> {
        let mut changed = false;
        let mut result = Ok(());
        for row in &self.rows {
            match row.apply() {
                Ok(is_new) => changed |= is_new,
                Err(error) => {
                    let name = row.setting.name;
                    result = Err(format!("No se puede cambiar «{name}».\r\n\r\n{error}"));
                }
            }
        }
        if changed {
            crate::native::announce_formats();
        }
        if changed || result.is_err() {
            // The examples of the others may be written in another way.
            self.refresh();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(choices: Vec<Choice>) -> Vec<String> {
        choices.into_iter().map(|choice| choice.shown).collect()
    }

    #[test]
    fn examples() {
        let grouped = ["123.456.789", "123456789", "12.34.56.789"];
        assert_eq!(shown(groups(".")), grouped);
        assert_eq!(shown(negatives("1,1"))[1], "-1,1");
        assert_eq!(shown(leading_zeros(",")), ["0,7", ",7"]);
        assert_eq!(shown(money(&POSITIVE, "1,1", "€"))[3], "1,1 €");
        assert_eq!(shown(money(&NEGATIVE, "1,1", "€"))[8], "-1,1 €");
        // With letters in the symbol.
        assert_eq!(shown(money(&POSITIVE, "1.1", "kn"))[2], "kn 1.1");
    }

    #[test]
    fn values() {
        assert_eq!(week_days()[6], Choice::new("6", "domingo"));
        assert_eq!(thousands()[2], Choice::new(" ", "Espacio"));
        assert_eq!(decimals()[0], Choice::new(",", ",  (coma)"));
        assert_eq!(digits().len(), 10);
    }
}
