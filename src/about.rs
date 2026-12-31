//! The page about the system.

use crate::native::Window;
use crate::system;
use crate::window::Builder;

const COPY: u16 = 200;

pub struct About {
    /// What is copied.
    text: String,
}

impl About {
    pub fn build(builder: &mut Builder) -> Self {
        let mut rows = vec![
            ("Sistema", system::name()),
            ("Procesador", system::processor()),
            ("Procesadores lógicos", system::processors().to_string()),
        ];
        if let Some((total, free)) = system::memory() {
            let used = system::size(total - free);
            rows.push(("Memoria", format!("{}, {used} en uso", system::size(total))));
        }
        if let Some((letter, total, free)) = system::disk() {
            let (total, free) = (system::size(total), system::size(free));
            rows.push((
                "Disco del sistema",
                format!("{letter} {total}, {free} libres"),
            ));
        }
        // That of windrost: in Windows it would seem that of Windows.
        if system::is_mi_os() {
            rows.push(("Licencia", "GPL, versión 3 o posterior".into()));
        }
        rows.push((
            "Configuración",
            concat!("versión ", env!("CARGO_PKG_VERSION")).into(),
        ));
        let mut text = String::new();
        for (name, value) in rows {
            builder.row(name, &value);
            text += &format!("{name}: {value}\r\n");
        }
        builder.button("Copiar", COPY);
        Self { text }
    }

    pub fn command(&self, window: Window, id: u16) {
        if id == COPY {
            window.copy(&self.text);
        }
    }
}
