# Windrost Settings

The settings of the system in one plain window: a tree with a few pages, where only the branch in use
is open, a box that finds pages by what they have (Ctrl+F), and nothing else to load. It is a native
Win32 program written in Rust, with no dependencies, in a single file of little more than a megabyte.

It works on Windows 10 (1709 or later) and 11, and it is the settings window of windrost, an operating
system that runs Windows programs. Its interface is in Spanish.

| | |
|---|---|
| ![Background](screenshots/light/fondo.png) | ![Colors](screenshots/dark/colores.png) |
| ![Themes](screenshots/light/personalizacion.png) | ![Pointer](screenshots/dark/puntero.png) |
| ![Taskbar](screenshots/light/barra.png) | ![Tint](screenshots/dark/tono.png) |
| ![Network](screenshots/light/red.png) | ![Region](screenshots/dark/region.png) |
| ![Sound](screenshots/light/sonido.png) | ![About](screenshots/dark/acerca.png) |

All the pages, in light and in dark, are in [`screenshots`](screenshots). They were taken in a virtual
machine with windrost.

## Pages

| Page | What it has | Opens with |
|---|---|---|
| Fecha y hora | Time zone and daylight saving time; in windrost, also the clock of the taskbar and Internet time | `hora` |
| Región | Country, first day of the week, and how dates and times are written, with an example at the top | `región` |
| Región → Números | Decimal and thousands separators, digits, groups, negative numbers, lists and measures | `números` |
| Región → Moneda | Symbol, position, separators and digits of the amounts of money | `moneda` |
| Red | Each network card: state, addresses, DNS servers and data. Turning it off and on, changing its name, whether its network is public or private, and asking for the address again. It can be copied as text | `red` |
| Red → Wi-Fi | Only in windrost: turning it on and off, the networks around and those that are known, going into them, also into the hidden ones, and forgetting them | `wifi` |
| Red → IPv4 | Address, mask, gateway and DNS servers, automatic or chosen | `ipv4` |
| Red → IPv6 | The same, with IPv6 | `ipv6` |
| Red → Proxy | Proxy server and its exceptions; on Windows, also automatic detection and the script | `proxy` |
| Bluetooth | The paired devices, by groups, and removing them. In windrost, also turning it on and off, and connecting and disconnecting each device | `bluetooth` |
| Bluetooth → Agregar dispositivo | Only in windrost: the devices around, and pairing with them. It is only in the tree if there is an adapter | `agregar` |
| Pantalla | Resolution, orientation and refresh rate of each screen, which go back by themselves unless they are confirmed, and the brightness | `pantalla` |
| Pantalla → Luz nocturna | Only in windrost: how warm it is, and its hours | `luz` |
| Pantalla → Tono | Only in windrost: a tint for the whole screen, from a grid of colors or any other | `tono` |
| Personalización | The themes, which keep the background, the colors and the pointer | `personalización` |
| Personalización → Fondo | A picture, a color or the pictures of a folder by turns | `fondo` |
| Personalización → Colores | Light or dark, and the accent color | `colores` |
| Personalización → Escritorio | Its icons, their size and their order, and the extensions of the files | `escritorio` |
| Personalización → Inicio | Only in windrost: whether it shows what is playing | `inicio` |
| Personalización → Puntero | A file for each shape. In windrost, also its size and its color | `puntero` |
| Personalización → Barra de tareas | A drawing of how it looks, its position, alignment and size, the search, how windows are grouped and whether it hides: in Windows, what that one has. In windrost, also which icons it shows | `barra` |
| Sonido | Volume, balance and mute of the speakers, their format, the other devices and a test sound; the microphone too, if there is one. In windrost, also mono sound | `sonido` |
| Sonido → Programas | The volume of the system and of each program that is using the sound, and a button that puts all of them back | `programas` |
| Idioma | The languages in which programs show their texts. In windrost, also adding them, removing them and putting them in order | `idioma` |
| Teclado | Layout in use, how long a key takes to repeat and how fast it does, with a field to try it | `teclado` |
| Teclado → Distribuciones | The layouts to type with: adding, removing and choosing the first one | `distribuciones` |
| Teclado → Accesibilidad | Sticky keys, filter keys and a sound for the lock keys | `accesibilidad` |
| Ratón | Speed of the pointer, and going further when it is moved fast; the main button, the lines of the wheel and the time of the double click. In windrost, also the speed of the touchpad, if there is one | `ratón` |
| Aplicaciones | Those that are installed, with their version, what they take up and when they were installed, and removing them with their own uninstaller. In windrost, those of `gestor` are there too, because it records them in the registry like the others | `aplicaciones` |
| Sistema | The memory, and the page file with its size and how much of it is in use. In windrost, also choosing that the system manages it, its smallest and largest sizes, or having none, as in the "Virtual memory" window of Windows; it is applied on restarting. In Windows, a button opens that window | `sistema` |
| Sistema → Acerca de | System, processor, memory and disk, which can be copied as text | `acerca` |

`windrost-settings región` opens that page. The names Windows gives them, such as
`ms-settings:dateandtime`, are also valid.

**Changes are applied as soon as something is chosen**, for the whole system or the user, with the
same functions as any other program: `SetDynamicTimeZoneInformation`, `SetUserGeoName` and
`SetLocaleInfoW`. The addresses and the proxy are the exception: half of an address would leave the
computer without a network, so they have a **Guardar** button. So does the page file.

The switches, the grids of colors, pictures, themes and pointers, and the tree are the controls of the
system: a check box, a list and a tree, of which the window only draws the look. The keyboard does the
same in them as in any other program.

What does not apply is not shown: the fields of an address, for example, appear when it is not the
automatic one.

The network is changed with `netsh` and `ipconfig`, on both systems, and only what is different. That
needs an administrator: the window asks for permission when saving, and not before. The proxy belongs
to the user and is changed with `wininet.dll`.

## Differences between systems

- The language of the formats can only be chosen in windrost: Windows does not let programs change it.
  There, the page shows it and has a button that opens the page of Windows.
- The personalization pages work in both, and also have a button there that opens the page of Windows. What
  Windows keeps in the registry has the same names and numbers in windrost, where its desktop and taskbar,
  [RustShell](https://github.com/dcapape/RustShell/tree/mi-os), read them. In Windows, what it has a
  function for is done with it: the background with `IDesktopWallpaper`, the icons of the desktop with
  `IFolderView2` and hiding the taskbar with `SHAppBarMessage`. The themes are `.theme` files in both.
- The taskbar only offers what each Windows has: the position and the size need Windows 11 with the
  updates of build 9278 or later, and Windows 10 does not have the alignment or the small icons.
- The size and the color of the pointer, what Start shows and the icons of the notification area can only
  be changed in windrost, or, except the pointer, also in a Windows that uses RustShell.
- The clock of the taskbar and Internet time can only be changed in windrost: Windows has no functions for
  them. There, a button opens the page of Windows. In windrost they are in the same registry values as in
  Windows, and `w32tm.exe` sets the time, after asking for permission.
- The page file can only be changed in windrost, where it is in the same registry value as in Windows
  (`PagingFiles`), after asking for permission too.
- VPN, airplane mode, mobile hotspot and data usage per program are only in Windows. The network page has
  buttons there that open the pages of Windows, and also that of Wi-Fi: the one here is only for windrost,
  although it only uses `wlanapi.dll`, because it has not been tested in Windows.
- Several addresses on a card, WINS, metrics and sharing are not included. A card that has several IPv4
  addresses is left with one if its address is changed here.
- Bluetooth can only be turned on in windrost: Windows has no functions for it, nor for connecting a device.
  Adding devices is also left to Windows, which has the drivers of each one. There, a button opens its
  page, and devices of low energy are not listed.
- Night light, scale, HDR, color filters, graphics of each program and mono sound have no public functions
  in Windows. The pages of the screen and the sound have buttons there that open those of Windows.
- The brightness is that of the panel of a laptop. That of other screens is not included.
- The device that is used by default can only be changed in Windows, where a button opens the page that
  does it: there is no public function for it.
- The languages of the programs can only be changed in windrost. In Windows the page shows them, and has a button
  that opens the page of Windows, which is also the one that downloads new languages.
- In Windows, adding a layout may also add its language to those of the user: Windows decides it.
- The applications are those recorded in the registry, in both systems, and each one is removed
  with its own uninstaller. Those that are only a file, and the packages of the Microsoft Store,
  are not there.

- Input methods, voice, other calendars and native digits are not included.

## State

The tests that change settings are run in windrost, in a virtual machine. Those of the background, the
colors, the pointer, the icons of the desktop and hiding the taskbar are also run on every push in Windows
Server 2022 and 2025, in machines of GitHub that are thrown away.

**It has not been tested yet in Windows 10 or 11**: neither moving the taskbar, its size, its search and how
it groups the windows, nor changing the region, number and money formats, the network, the proxy, the
screen, the sound, the keyboard and the mouse.

## Download

The program is in [Releases](https://github.com/dcapape/windrost-settings/releases/latest): a single
file that does not need to be installed.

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

## Release

In **Actions > Build and release > Run workflow**, on `main`, choose which part of the version to raise:
`patch` (0.1.0 to 0.1.1), `minor` (0.1.0 to 0.2.0) or `major` (0.1.0 to 1.0.0). It tests and builds the
program, saves the new version in `Cargo.toml` with its tag, and publishes the program in Releases with
its SHA-256. If a test fails, nothing is published.

## License

[GPL](LICENSE), version 3 or later.
