use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tema {
    pub fondo: String,
    pub texto: String,
    pub borde: String,
    pub acento: String,
    pub peligro: String,
}

impl Default for Tema {
    fn default() -> Self {
        Tema {
            fondo: "#1a1b26".into(),
            texto: "#c0caf5".into(),
            borde: "#3b4261".into(),
            acento: "#7aa2f7".into(),
            peligro: "#f7768e".into(),
        }
    }
}

impl Tema {
    /// Colores del tema activo de Omarchy; los que falten quedan con los de fábrica.
    pub fn actual() -> Self {
        let casa = std::env::var_os("HOME").map(PathBuf::from);
        [".local/state/omarchy/current", ".config/omarchy/current"]
            .iter()
            .filter_map(|carpeta| Some(casa.as_ref()?.join(carpeta).join("theme/colors.toml")))
            .find_map(|ruta| std::fs::read_to_string(ruta).ok())
            .map_or_else(Tema::default, |texto| Tema::leer(&texto))
    }

    fn leer(texto: &str) -> Self {
        let color = |claves: &[&str], fabrica: String| {
            claves
                .iter()
                .find_map(|clave| buscar(texto, clave))
                .unwrap_or(fabrica)
        };
        let fabrica = Tema::default();
        Tema {
            fondo: color(&["background"], fabrica.fondo),
            texto: color(&["foreground"], fabrica.texto),
            borde: color(&["muted", "color8"], fabrica.borde),
            acento: color(&["accent"], fabrica.acento),
            peligro: color(&["red", "color1"], fabrica.peligro),
        }
    }
}

fn buscar(texto: &str, clave: &str) -> Option<String> {
    texto.lines().find_map(|linea| {
        let (nombre, valor) = linea.split_once('=')?;
        let valor = valor.trim().trim_matches('"');
        let hex = valor.strip_prefix('#')?;
        (nombre.trim() == clave && hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| valor.to_owned())
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn toma_los_colores_validos_y_completa_el_resto() {
        let tema =
            Tema::leer("accent = \"#e68e0d\"\nbackground = \"rojo; }\"\ncolor1 = \"#D35F5F\"\n");
        assert_eq!(tema.acento, "#e68e0d");
        assert_eq!(tema.peligro, "#D35F5F");
        assert_eq!(tema.fondo, Tema::default().fondo);
    }
}
