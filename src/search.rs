//! Finds pages by what they have, for the box that is above the tree.

use crate::Page;

/// What each page has, apart from its title. Without accents, as what is written is compared.
fn words(page: Page) -> &'static str {
    match page {
        Page::Clock => "reloj zona horaria horario verano internet sincronizar segundos",
        Page::Region => "pais formato semana fecha corta larga hora",
        Page::Numbers => "decimales separador miles negativo digitos cifras medidas metrico listas",
        Page::Money => "divisa simbolo euro dolar cantidades decimales separador",
        Page::Languages => "lengua traduccion espanol ingles preferido programas texto",
        Page::Network => {
            "internet ethernet adaptador tarjeta mac dhcp conexion estado dns perfil publica privada \
             firewall"
        }
        Page::Wifi => "inalambrica redes contrasena conexion internet wlan",
        Page::Short => "direccion ip mascara subred puerta enlace gateway dns servidor dhcp",
        Page::Long => "direccion ip prefijo puerta enlace gateway dns servidor",
        Page::Proxy => "servidor excepciones puerto internet",
        Page::Bluetooth => {
            "dispositivos inalambrico auriculares emparejar vincular conectar quitar"
        }
        Page::NewDevice => "bluetooth anadir emparejar vincular auriculares teclado raton buscar",
        Page::Display => "monitor resolucion orientacion frecuencia hercios brillo girar escala",
        Page::Night => "azul calida intensidad horario noche pantalla brillo",
        Page::Tint => "filtro color pantalla intensidad contraste",
        Page::Personal => "temas tema claro oscuro apariencia aspecto guardar",
        Page::Background => {
            "imagen escritorio papel tapiz wallpaper presentacion carpeta ajuste color"
        }
        Page::Colors => "enfasis acento modo oscuro claro tema barras titulo ventanas",
        Page::Desktop => "iconos extensiones archivo tamano ordenar mostrar",
        Page::Start => "menu reproduccion musica anclados programas",
        Page::Pointer => "cursor raton flecha tamano color forma",
        Page::Taskbar => {
            "posicion alineacion centro izquierda buscar busqueda ocultar automaticamente agrupar \
             etiquetas ventanas iconos notificacion"
        }
        Page::Sound => "volumen altavoces microfono silenciar balance audio mono salida entrada",
        Page::Programs => "volumen aplicaciones mezclador silenciar audio sonido",
        Page::Keyboard => "repeticion retraso velocidad teclas distribucion",
        Page::Layouts => "teclado idioma escribir anadir quitar predeterminada",
        Page::Aids => "teclas especiales filtro mayus ctrl alt bloqueo sonido ayuda teclado",
        Page::Mouse => {
            "velocidad puntero precision boton principal zurdo rueda lineas doble clic panel tactil"
        }
        Page::Apps => "desinstalar quitar eliminar borrar programas instaladas version tamano",
        Page::System => "memoria ram archivo paginacion virtual tamano",
        Page::About => "version licencia procesador memoria disco equipo informacion",
    }
}

/// In small letters and without accents.
fn plain(text: &str) -> String {
    let letters = text.chars().flat_map(char::to_lowercase);
    let plain = letters.map(|letter| match letter {
        'á' | 'à' | 'ä' => 'a',
        'é' | 'è' | 'ë' => 'e',
        'í' | 'ì' | 'ï' => 'i',
        'ó' | 'ò' | 'ö' => 'o',
        'ú' | 'ù' | 'ü' => 'u',
        'ñ' => 'n',
        letter if letter.is_alphanumeric() => letter,
        _ => ' ',
    });
    plain.collect()
}

/// The pages that have every word of what is written, or something that starts like it. Those that
/// have it in their title go first.
pub fn find(pages: &[Page], text: &str) -> Vec<Page> {
    let text = plain(text);
    let wanted: Vec<_> = text.split_whitespace().collect();
    let has = |all: &str, one: &str| all.split_whitespace().any(|word| word.starts_with(one));
    let place = |page: &Page| {
        let title = plain(page.title());
        let is_title = |one: &&str| has(&title, one);
        match wanted.iter().all(is_title) {
            true => Some(0),
            false => wanted
                .iter()
                .all(|one| is_title(one) || has(words(*page), one))
                .then_some(1),
        }
    };
    let mut found: Vec<_> = pages
        .iter()
        .filter_map(|page| Some((place(page)?, *page)))
        .collect();
    found.sort_by_key(|(place, _)| *place);
    found.into_iter().map(|(_, page)| page).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_found_by_what_they_have() {
        let find = |text| find(&Page::ALL, text);
        assert_eq!(find("énfasis"), [Page::Colors]);
        assert_eq!(find("ENFASIS"), [Page::Colors]);
        assert_eq!(find("resol"), [Page::Display]);
        assert_eq!(find("doble clic"), [Page::Mouse]);
        assert_eq!(find("clic resolucion"), []);
        assert_eq!(find("impresora"), []);
        // The one that is called that goes before those that only have it.
        assert_eq!(find("teclado")[0], Page::Keyboard);
        assert!(find("teclado").contains(&Page::Layouts));
        assert_eq!(find("fondo"), [Page::Background]);
        assert_eq!(find("wi-fi"), [Page::Wifi]);
        assert_eq!(find("desinstalar"), [Page::Apps]);
    }

    #[test]
    fn words_are_already_plain() {
        for page in Page::ALL {
            assert_eq!(plain(words(page)), words(page), "{page:?}");
        }
    }
}
