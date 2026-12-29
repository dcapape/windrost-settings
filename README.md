# Windrost Settings

The settings of the system in one plain window: a list of pages, a single level, and nothing else to
load. It is a native Win32 program written in Rust, with no dependencies, in a single file of about
half a megabyte.

It works on Windows 10 (1709 or later) and 11, and it is the settings window of mi-os, an operating
system that runs Windows programs. Its interface is in Spanish.

## Pages

| Page | What it has | Opens with |
|---|---|---|
| Fecha y hora | Time zone and daylight saving time; in mi-os, also the clock of the taskbar and Internet time | `hora` |
| Región | Country, first day of the week, and how dates and times are written | `región` |
| Números | Decimal and thousands separators, digits, groups, negative numbers, lists and measures | `números` |
| Moneda | Symbol, position, separators and digits of the amounts of money | `moneda` |
| Acerca de | System, processor, memory and disk, which can be copied as text | `acerca` |

`windrost-settings región` opens that page. The names Windows gives them, such as
`ms-settings:dateandtime`, are also valid.

**Changes are applied as soon as something is chosen**, for the whole system or the user, with the
same functions as any other program: `SetDynamicTimeZoneInformation`, `SetUserGeoName` and
`SetLocaleInfoW`.

## Differences between systems

- The language of the formats can only be chosen in mi-os: Windows does not let programs change it.
  There, the page shows it and has a button that opens the page of Windows.
- The clock of the taskbar and Internet time can only be changed in mi-os: Windows has no functions for
  them. There, a button opens the page of Windows. In mi-os they are in the same registry values as in
  Windows, and `w32tm.exe` sets the time.
- The languages of the system, keyboard, voice, other calendars and native digits are not included.

## State

The tests that change settings are run in mi-os, in a virtual machine. On Windows it has only been
checked that all the functions it uses exist: **changing the region, number and money formats has not
been tested there yet**.

## Build

With a recent stable Rust:

```
cargo build --release
```

The program is left in `target\release\windrost-settings.exe` and does not need to be installed.

It is built with the GNU version of Rust (`x86_64-pc-windows-gnu`), which needs `dlltool.exe`, from
MinGW-w64, in the `PATH`. The MSVC version should not need it, but it has not been tested.

```
cargo test
```

The tests do not change any setting.

## License

[GPL](LICENSE), version 3 or later.
