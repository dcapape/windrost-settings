//! What only mi-os has in the date and time page: the clock of the taskbar and the network time. In
//! Windows its own page does it, which opens with a button.

use crate::formats::write_moment;
use crate::native::{Window, announce_change, local_from_units, wm};
use crate::registry::{Place, Root};
use crate::window::{Builder, cb};
use std::io;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::Mutex;

const CLOCK: u16 = 210;
const SECONDS: u16 = 211;
const AUTOMATIC: u16 = 212;
const NOW: u16 = 213;

const EXPLORER: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const SHOWS_CLOCK: Place = Place {
    root: Root::User,
    path: EXPLORER,
    name: "ShowSystrayDateTimeValueName",
};
const SHOWS_SECONDS: Place = Place {
    root: Root::User,
    path: EXPLORER,
    name: "ShowSecondsInSystemClock",
};
/// `NTP`, or `NoSync` if it is not set over the network.
const KIND: Place = Place {
    root: Root::Machine,
    path: r"SYSTEM\CurrentControlSet\Services\W32Time\Parameters",
    name: "Type",
};
/// When it was last set over the network, as a `FILETIME`.
const LAST: Place = Place {
    root: Root::Machine,
    path: r"SYSTEM\CurrentControlSet\Services\W32Time\Config",
    name: "LastKnownGoodTime",
};

/// How the last question to the network is going.
enum Asking {
    No,
    Yes,
    Failed(String),
}

static ASKING: Mutex<Asking> = Mutex::new(Asking::No);

fn set_asking(new: Asking) {
    // Nobody can fail with it locked.
    if let Ok(mut asking) = ASKING.lock() {
        *asking = new;
    }
}

pub struct Extras {
    clock: Window,
    seconds: Window,
    automatic: Window,
    last: Window,
    button: Window,
}

impl Extras {
    pub fn build(builder: &mut Builder) -> Self {
        let clock = builder.check("Reloj de la barra", CLOCK);
        clock.set_text("Mostrar la hora y la fecha");
        let seconds = builder.check("", SECONDS);
        seconds.set_text("Mostrar los segundos");
        let automatic = builder.check("Hora por Internet", AUTOMATIC);
        automatic.set_text("Poner en hora al encender");
        Self {
            clock,
            seconds,
            automatic,
            last: builder.row("Última vez", ""),
            button: builder.button("Poner en hora ahora", NOW),
        }
    }

    pub fn refresh(&self) {
        let shows_clock = SHOWS_CLOCK.number() != Some(0);
        self.clock.send(cb::SET_CHECK, shows_clock.into(), 0);
        let shows_seconds = SHOWS_SECONDS.number().is_some_and(|number| number != 0);
        self.seconds.send(cb::SET_CHECK, shows_seconds.into(), 0);
        self.seconds.enable(shows_clock);
        self.automatic.send(cb::SET_CHECK, is_automatic().into(), 0);
        let Ok(asking) = ASKING.lock() else {
            return;
        };
        self.button.enable(!matches!(*asking, Asking::Yes));
        self.last.set_text(&match &*asking {
            Asking::Yes => "Preguntando la hora…".into(),
            Asking::Failed(problem) => problem.clone(),
            Asking::No => LAST.long_number().map_or("Nunca".into(), |units| {
                write_moment(&local_from_units(units))
            }),
        });
    }

    /// Says whether something has been chosen.
    pub fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        // The rest are about the focus.
        const CLICKED: u16 = 0;
        if notice == CLICKED && id == NOW {
            self.ask(window);
        }
        notice == CLICKED && [CLOCK, SECONDS, AUTOMATIC].contains(&id)
    }

    fn ask(&self, window: Window) {
        set_asking(Asking::Yes);
        std::thread::spawn(move || {
            set_asking(match synchronize() {
                Ok(()) => Asking::No,
                Err(problem) => Asking::Failed(problem),
            });
            window.post(wm::TIME_CHANGE, 0, 0);
        });
        self.refresh();
    }

    /// Sets what has been changed. In mi-os the taskbar notices it by itself.
    pub fn apply(&self, window: Window) -> io::Result<()> {
        let is_on = |control: Window| control.send(cb::GET_CHECK, 0, 0) != 0;
        let (clock, seconds) = (is_on(self.clock), is_on(self.seconds));
        if clock != (SHOWS_CLOCK.number() != Some(0)) {
            SHOWS_CLOCK.set_number(clock.into())?;
            announce_change();
            self.refresh();
        }
        if seconds != SHOWS_SECONDS.number().is_some_and(|number| number != 0) {
            SHOWS_SECONDS.set_number(seconds.into())?;
            announce_change();
        }
        let automatic = is_on(self.automatic);
        if automatic != is_automatic() {
            KIND.set_text(if automatic { "NTP" } else { "NoSync" })?;
            // Whoever turns it on does not want to wait until the next time.
            if automatic {
                self.ask(window);
            }
        }
        Ok(())
    }
}

fn is_automatic() -> bool {
    KIND.text()
        .is_some_and(|kind| kind.eq_ignore_ascii_case("NTP"))
}

/// The one that knows how to do it is a command, as in Windows.
fn synchronize() -> Result<(), String> {
    const NO_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new(r"C:\Windows\System32\w32tm.exe");
    let output = command.arg("/resync").creation_flags(NO_WINDOW).output();
    let output = output.map_err(|error| error.to_string())?;
    match output.status.success() {
        true => Ok(()),
        false => {
            // Only what has happened: the reason does not fit.
            let problem = String::from_utf8_lossy(&output.stderr);
            let short = problem.split(": ").next().unwrap_or_default();
            Err(short.trim().into())
        }
    }
}
