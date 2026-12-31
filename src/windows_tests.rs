//! The settings that Windows also has, changed for real and read again. They only run in a machine that
//! is thrown away: `cargo test -- --ignored` does nothing outside GitHub Actions.

use crate::explorer::{self, Desktop};
use crate::look::{Kind, Look, own_pictures};
use crate::registry::{Place, Root};
use crate::system;
use std::time::Duration;

fn is_disposable() -> bool {
    std::env::var("GITHUB_ACTIONS").is_ok_and(|value| value == "true") && !system::is_mi_os()
}

/// Whether it ends up being so: Explorer does it in its own time.
fn wait(is_so: impl Fn() -> bool) -> bool {
    (0..50).any(|_| {
        std::thread::sleep(Duration::from_millis(200));
        is_so()
    })
}

fn number(path: &'static str, name: &'static str) -> Option<u32> {
    let root = Root::User;
    Place { root, path, name }.number()
}

fn text(path: &'static str, name: &'static str) -> String {
    let root = Root::User;
    Place { root, path, name }.text().unwrap_or_default()
}

#[test]
#[ignore = "it changes the settings of Windows"]
fn the_background_is_changed() {
    if !is_disposable() {
        return;
    }
    let pictures = own_pictures();
    println!(
        "{} {:?}, {} pictures",
        system::name(),
        system::build(),
        pictures.len()
    );
    let picture = pictures.first().expect("Windows brings some").clone();
    let folder = std::path::Path::new(&picture).parent().unwrap();
    let folder = folder.to_string_lossy().into_owned();

    println!("{:?} -> {picture}", Look::read());
    // One by one, to know which one fails.
    println!("fit: {:?}", Look::change(|look| look.fit = 1));
    let chosen = picture.clone();
    println!("picture: {:?}", Look::change(|look| look.picture = chosen));
    let chosen = picture.clone();
    Look::change(|look| (look.kind, look.picture, look.fit) = (Kind::Picture, chosen, 1)).unwrap();
    let is_there = || text(r"Control Panel\Desktop", "WallPaper").eq_ignore_ascii_case(&picture);
    assert!(wait(is_there), "{:?}", Look::read());
    assert_eq!((Look::read().kind, Look::read().fit), (Kind::Picture, 1));

    Look::change(|look| (look.kind, look.color) = (Kind::Color, 0x10_7C10)).unwrap();
    assert!(
        wait(|| Look::read().kind == Kind::Color),
        "{:?}",
        Look::read()
    );
    assert_eq!(Look::read().color, 0x10_7C10);

    let chosen = folder.clone();
    Look::change(|look| {
        (look.kind, look.folder) = (Kind::Slides, chosen);
        (look.seconds, look.shuffles) = (600, true);
    })
    .unwrap();
    assert!(
        wait(|| Look::read().kind == Kind::Slides),
        "{:?}",
        Look::read()
    );
    println!("slideshow: {:?}", explorer::slideshow_folder());
    let turns = r"Control Panel\Personalization\Desktop Slideshow";
    println!(
        "{:?} {:?}",
        number(turns, "Interval"),
        number(turns, "Shuffle")
    );
    let look = Look::read();
    assert_eq!((look.seconds, look.shuffles), (600, true));
    assert!(look.folder.eq_ignore_ascii_case(&folder), "{}", look.folder);

    Look::change(|look| (look.kind, look.picture) = (Kind::Picture, picture.clone())).unwrap();
    assert!(
        wait(|| Look::read().kind == Kind::Picture),
        "{:?}",
        Look::read()
    );
}

#[test]
#[ignore = "it changes the settings of Windows"]
fn the_colors_and_the_pointer_are_changed() {
    if !is_disposable() {
        return;
    }
    let before = Look::read();
    println!("{before:?}");
    // Those of Windows are not taken for chosen ones.
    assert!(
        before.cursors.iter().all(String::is_empty),
        "{:?}",
        before.cursors
    );
    Look::change(|look| {
        (look.is_system_dark, look.are_programs_dark) = (true, true);
        (look.accent, look.has_colored_titles) = (0xE8_1123, true);
    })
    .unwrap();
    let look = Look::read();
    assert!(look.is_system_dark && look.are_programs_dark && look.has_colored_titles);
    assert_eq!(look.accent, 0xE8_1123);

    let cross = system::folder().join(r"Cursors\cross_r.cur");
    let cross = cross.to_string_lossy().into_owned();
    Look::change(|look| look.cursors[0] = cross.clone()).unwrap();
    assert_eq!(Look::read().cursors[0], cross);
    Look::change(|look| look.cursors[0].clear()).unwrap();
    let usual = text(r"Control Panel\Cursors", "Arrow");
    assert!(usual.to_lowercase().ends_with("aero_arrow.cur"), "{usual}");
    before.write(&Look::read()).unwrap();
    assert_eq!(Look::read().is_system_dark, before.is_system_dark);
}

#[test]
#[ignore = "it changes the settings of Windows"]
fn the_desktop_is_changed() {
    if !is_disposable() {
        return;
    }
    let advanced = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
    for are_shown in [true, false] {
        explorer::show_extensions(are_shown).unwrap();
        let hidden = Some(u32::from(!are_shown));
        assert!(wait(|| number(advanced, "HideFileExt") == hidden));
    }
    let desktop = Desktop::open().expect("Explorer is the desktop");
    println!(
        "icons: {:?}, sort: {:?}",
        desktop.icon_size(),
        desktop.sort()
    );
    for size in [96, 32, 48] {
        desktop.set_icon_size(size).unwrap();
        assert!(wait(|| desktop.icon_size() == Some(size)), "{size}");
    }
    for column in [1, 2, 0] {
        desktop.set_sort(column).unwrap();
        assert!(wait(|| desktop.sort() == Some(column)), "{column}");
    }
    desktop.show_icons(false).unwrap();
    println!("HideIcons: {:?}", number(advanced, "HideIcons"));
    desktop.show_icons(true).unwrap();
}

#[test]
#[ignore = "it changes the settings of Windows"]
fn the_taskbar_hides() {
    if !is_disposable() {
        return;
    }
    let before = explorer::taskbar_hides();
    for hides in [!before, before] {
        explorer::hide_taskbar(hides);
        assert!(wait(|| explorer::taskbar_hides() == hides), "{hides}");
    }
}

#[link(name = "user32", kind = "raw-dylib")]
unsafe extern "system" {
    fn FindWindowW(class: *const u16, title: *const u16) -> usize;
    fn GetWindowRect(window: usize, area: *mut [i32; 4]) -> i32;
}

fn taskbar_area() -> [i32; 4] {
    let mut area = [0; 4];
    let class = crate::native::wide("Shell_TrayWnd");
    // SAFETY: the name ends in a null, and there is room for the four numbers.
    unsafe { GetWindowRect(FindWindowW(class.as_ptr(), std::ptr::null()), &mut area) };
    area
}

/// It only says what happens: not every update of Windows lets the taskbar be moved.
#[test]
#[ignore = "it changes the settings of Windows"]
fn the_taskbar_is_moved() {
    if !is_disposable() {
        return;
    }
    println!("{:?}: {:?}", system::build(), taskbar_area());
    for (name, numbers) in [
        ("TaskbarLocation", [1, 0, 2, 3]),
        ("TaskbarSize", [1, 0, 1, 0]),
    ] {
        let place = Place {
            root: Root::User,
            path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
            name,
        };
        let before = place.number();
        for number in numbers {
            place.set_number(number).unwrap();
            crate::native::announce("TraySettings");
            std::thread::sleep(Duration::from_secs(2));
            println!("{name} {before:?} -> {number}: {:?}", taskbar_area());
        }
    }
    // Perhaps it is only read when it starts.
    let place = Place {
        root: Root::User,
        path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced",
        name: "TaskbarLocation",
    };
    for number in [1, 3] {
        place.set_number(number).unwrap();
        let end = std::process::Command::new("taskkill")
            .args(["/f", "/im", "explorer.exe"])
            .status();
        std::thread::sleep(Duration::from_secs(2));
        if taskbar_area() == [0; 4] {
            _ = std::process::Command::new("explorer.exe").spawn();
        }
        std::thread::sleep(Duration::from_secs(8));
        println!(
            "TaskbarLocation, starting again with {number} ({end:?}): {:?}",
            taskbar_area()
        );
    }
}
