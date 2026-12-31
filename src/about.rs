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
        // With how much is used and how much there is, for those that run out.
        let mut rows = vec![
            ("Sistema", system::name(), None),
            ("Procesador", system::processor(), None),
            (
                "Procesadores lógicos",
                system::processors().to_string(),
                None,
            ),
        ];
        if let Some((total, free)) = system::memory() {
            let used = system::size(total - free);
            let text = format!("{}, {used} en uso", system::size(total));
            rows.push(("Memoria", text, Some((total - free, total))));
        }
        if let Some((letter, total, free)) = system::disk() {
            let text = format!(
                "{letter} {}, {} libres",
                system::size(total),
                system::size(free)
            );
            rows.push(("Disco del sistema", text, Some((total - free, total))));
        }
        // That of windrost: in Windows it would seem that of Windows.
        if system::is_mi_os() {
            rows.push(("Licencia", "GPL, versión 3 o posterior".into(), None));
        }
        rows.push((
            "Configuración",
            concat!("versión ", env!("CARGO_PKG_VERSION")).into(),
            None,
        ));
        let mut text = String::new();
        for (name, value, usage) in rows {
            match usage {
                Some((used, total)) => builder.usage(name).show(&value, used, total),
                None => _ = builder.row(name, &value),
            }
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
