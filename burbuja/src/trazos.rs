use std::time::{Duration, Instant};

const VISIBLE: Duration = Duration::from_secs(4);
const DESVANECE: Duration = Duration::from_millis(600);
const PASO_MINIMO: f64 = 2.0;

/// Línea dibujada a mano. Empieza a envejecer cuando se levanta el ratón.
#[derive(Debug, PartialEq)]
pub struct Trazo {
    pub puntos: Vec<(f64, f64)>,
    pub soltado: Option<Instant>,
}

impl Trazo {
    pub fn nuevo(x: f64, y: f64) -> Self {
        Trazo {
            puntos: vec![(x, y)],
            soltado: None,
        }
    }

    /// Devuelve si el punto cambia el dibujo.
    pub fn seguir(&mut self, x: f64, y: f64) -> bool {
        let lejos = self
            .puntos
            .last()
            .is_none_or(|&(ux, uy)| (x - ux).hypot(y - uy) >= PASO_MINIMO);
        if lejos {
            self.puntos.push((x, y));
        }
        lejos
    }

    /// De 1 a 0; `None` cuando ya no queda nada que mostrar.
    pub fn opacidad(&self, ahora: Instant) -> Option<f64> {
        let edad = self
            .soltado
            .map_or(Duration::ZERO, |desde| ahora.duration_since(desde));
        let restante = (VISIBLE + DESVANECE).checked_sub(edad)?;
        (!restante.is_zero()).then(|| (restante.as_secs_f64() / DESVANECE.as_secs_f64()).min(1.0))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_trazo_dura_cuatro_segundos_y_se_desvanece() {
        let t = Instant::now();
        let mut trazo = Trazo::nuevo(1.0, 1.0);
        assert_eq!(trazo.opacidad(t + Duration::from_secs(60)), Some(1.0));
        trazo.soltado = Some(t);
        assert_eq!(trazo.opacidad(t + Duration::from_secs(4)), Some(1.0));
        let medio = trazo.opacidad(t + Duration::from_millis(4300)).unwrap();
        assert!((medio - 0.5).abs() < 0.01);
        assert_eq!(trazo.opacidad(t + Duration::from_millis(4600)), None);
    }

    #[test]
    fn no_guarda_puntos_pegados() {
        let mut trazo = Trazo::nuevo(0.0, 0.0);
        assert!(!trazo.seguir(1.0, 0.0));
        assert!(trazo.seguir(2.0, 0.0));
        assert_eq!(trazo.puntos.len(), 2);
    }
}
