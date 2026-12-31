//! The date and time page.

use crate::formats::write_moment;
use crate::native::{Window, local_time};
use crate::taskbar::Extras;
use crate::window::{Builder, cb};
use crate::zones::{self, Zone};

const ZONE: u16 = 200;
const DAYLIGHT: u16 = 201;
const MORE: u16 = 202;
const MORE_IN_WINDOWS: &str = "ms-settings:dateandtime";

pub struct Clock {
    now: Window,
    choice: Window,
    daylight: Window,
    /// Only in windrost.
    extras: Option<Extras>,
    zones: Vec<Zone>,
}

impl Clock {
    pub fn build(builder: &mut Builder) -> Self {
        let now = builder.row("Ahora", "");
        let choice = builder.choice("Zona horaria", ZONE);
        let daylight = builder.switch("Horario de verano", DAYLIGHT, "");
        let extras = crate::system::is_mi_os().then(|| Extras::build(builder));
        if extras.is_none() {
            builder.button("Más opciones en Windows", MORE);
        }
        let zones = zones::all();
        for zone in &zones {
            choice.send_text(cb::ADD, &zone.display);
        }
        let clock = Self {
            now,
            choice,
            daylight,
            extras,
            zones,
        };
        clock.refresh();
        clock
    }

    /// With the formats of the user.
    pub fn show_time(&self) {
        self.now.set_text(&write_moment(&local_time()));
    }

    fn is_open(&self) -> bool {
        self.choice.send(cb::IS_OPEN, 0, 0) != 0
    }

    pub fn refresh(&self) {
        self.show_time();
        if let Some(extras) = &self.extras {
            extras.refresh();
        }
        // While someone is choosing, it is left alone.
        if self.is_open() {
            return;
        }
        // Without any selected if it is one that is not in the list.
        let index = zones::chosen(&self.zones);
        self.choice
            .send(cb::SET_SELECTED, index.unwrap_or(usize::MAX), 0);
        let zone = index.and_then(|index| self.zones.get(index));
        let has_daylight = zone.is_some_and(Zone::has_daylight);
        self.daylight.set_text(match has_daylight {
            true => "Cambiar la hora automáticamente",
            false => "No se aplica en esta zona",
        });
        let is_on = has_daylight && zones::follows_daylight();
        self.daylight.enable(has_daylight);
        self.daylight.send(cb::SET_CHECK, is_on.into(), 0);
    }

    /// Says whether something has been chosen.
    pub fn command(&self, window: Window, id: u16, notice: u16) -> bool {
        match id {
            ZONE => cb::has_chosen(notice),
            // The click, which is zero: the rest are about the focus.
            DAYLIGHT => notice == 0,
            MORE => {
                window.open(MORE_IN_WINDOWS);
                false
            }
            _ => {
                let extras = self.extras.as_ref();
                extras.is_some_and(|extras| extras.command(window, id, notice))
            }
        }
    }

    /// Sets the zone that has been chosen, if anything is different. If it cannot, says why.
    pub fn apply(&self, window: Window) -> Result<(), String> {
        if let Some(extras) = &self.extras {
            let result = extras.apply(window);
            result.map_err(|error| format!("No se puede guardar.\r\n\r\n{error}"))?;
        }
        if self.is_open() {
            return Ok(());
        }
        let index = self.choice.send(cb::GET_SELECTED, 0, 0) as usize;
        let Some(zone) = self.zones.get(index) else {
            return Ok(());
        };
        let is_same = zones::chosen(&self.zones) == Some(index);
        // In another zone, it changes on its own again.
        let daylight = !is_same || self.daylight.send(cb::GET_CHECK, 0, 0) != 0;
        if is_same && (!zone.has_daylight() || daylight == zones::follows_daylight()) {
            return Ok(());
        }
        let result = zones::choose(zone, local_time().year, daylight);
        self.refresh();
        result.map_err(|error| format!("No se puede cambiar la zona horaria.\r\n\r\n{error}"))
    }
}
