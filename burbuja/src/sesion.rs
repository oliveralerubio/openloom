use std::time::{Duration, Instant};

/// Tiempo entre quitar el número y avisar, para que no salga en el primer fotograma.
const DESPEJE: Duration = Duration::from_millis(60);
const PLAZO_CONFIRMAR: Duration = Duration::from_secs(4);
const DOBLE_CLIC: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fase {
    Esperando,
    /// `antes` es lo que ya marcaba el tiempo: cero, salvo al rehacer.
    Contando {
        fin: Instant,
        antes: Duration,
    },
    Despejando {
        desde: Instant,
        antes: Duration,
    },
    Grabando {
        desde: Instant,
        antes: Duration,
    },
    Pausada {
        total: Duration,
    },
    /// En pausa y con intención de seguir desde `punto`, antes de `total`.
    Atras {
        punto: Duration,
        total: Duration,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Descarte {
    Confirmar,
    Confirmado,
    Repetido,
}

#[derive(Debug)]
pub struct Sesion {
    fase: Fase,
    armado: Option<Instant>,
}

impl Sesion {
    pub fn nueva() -> Self {
        Sesion {
            fase: Fase::Esperando,
            armado: None,
        }
    }

    pub fn fase(&self) -> Fase {
        self.fase
    }

    pub fn contar(&mut self, segundos: u64, ahora: Instant) {
        self.armado = None;
        self.fase = Fase::Contando {
            fin: ahora + Duration::from_secs(segundos),
            antes: match self.fase {
                Fase::Atras { punto, .. } => punto,
                _ => Duration::ZERO,
            },
        };
    }

    pub fn volver(&mut self, punto: Duration, ahora: Instant) -> Result<(), String> {
        let total = match self.fase {
            Fase::Grabando { .. } | Fase::Pausada { .. } => self.tiempo(ahora),
            Fase::Atras { total, .. } => total,
            _ => return Err("no hay grabación que rehacer".into()),
        };
        self.fase = Fase::Atras { punto, total };
        Ok(())
    }

    pub fn pausar(&mut self, si: bool, ahora: Instant) -> Result<(), String> {
        self.fase = match (self.fase, si) {
            (Fase::Grabando { .. }, true) => Fase::Pausada {
                total: self.tiempo(ahora),
            },
            (Fase::Atras { total, .. }, true) => Fase::Pausada { total },
            (Fase::Pausada { total }, false) => Fase::Grabando {
                desde: ahora,
                antes: total,
            },
            (igual @ Fase::Grabando { .. }, false) | (igual @ Fase::Pausada { .. }, true) => igual,
            _ => return Err("no hay grabación que pausar".into()),
        };
        Ok(())
    }

    /// Avanza lo que depende del reloj. Devuelve `true` una vez, cuando acaba la cuenta.
    pub fn avanzar(&mut self, ahora: Instant) -> bool {
        if self
            .armado
            .is_some_and(|desde| ahora.duration_since(desde) >= PLAZO_CONFIRMAR)
        {
            self.armado = None;
        }
        match self.fase {
            Fase::Contando { fin, antes } if ahora >= fin => {
                self.fase = Fase::Despejando {
                    desde: ahora,
                    antes,
                };
                false
            }
            Fase::Despejando { desde, antes } if ahora.duration_since(desde) >= DESPEJE => {
                self.fase = Fase::Grabando {
                    desde: ahora,
                    antes,
                };
                true
            }
            _ => false,
        }
    }

    pub fn numero(&self, ahora: Instant) -> Option<u64> {
        match self.fase {
            Fase::Contando { fin, .. } if fin > ahora => {
                Some((fin - ahora).as_millis().div_ceil(1000) as u64)
            }
            _ => None,
        }
    }

    pub fn tiempo(&self, ahora: Instant) -> Duration {
        match self.fase {
            Fase::Grabando { desde, antes } => antes + ahora.duration_since(desde),
            Fase::Pausada { total } => total,
            Fase::Atras { punto, .. } => punto,
            Fase::Contando { antes, .. } | Fase::Despejando { antes, .. } => antes,
            Fase::Esperando => Duration::ZERO,
        }
    }

    pub fn descartar(&mut self, ahora: Instant) -> Descarte {
        match self.armado {
            None => {
                self.armado = Some(ahora);
                Descarte::Confirmar
            }
            Some(desde) if ahora.duration_since(desde) < DOBLE_CLIC => Descarte::Repetido,
            Some(_) => {
                self.armado = None;
                Descarte::Confirmado
            }
        }
    }

    pub fn por_confirmar(&self) -> bool {
        self.armado.is_some()
    }
}

pub fn reloj(tiempo: Duration) -> String {
    let segundos = tiempo.as_secs();
    let (h, m, s) = (segundos / 3600, segundos / 60 % 60, segundos % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn grabando(inicio: Instant) -> Sesion {
        let mut s = Sesion::nueva();
        s.contar(0, inicio);
        assert!(!s.avanzar(inicio));
        assert!(s.avanzar(inicio + DESPEJE));
        s
    }

    #[test]
    fn la_cuenta_baja_se_quita_y_avisa_una_vez() {
        let t = Instant::now();
        let mut s = Sesion::nueva();
        s.contar(3, t);
        assert_eq!(s.numero(t), Some(3));
        assert_eq!(s.numero(t + ms(1000)), Some(2));
        assert_eq!(s.numero(t + ms(2999)), Some(1));
        assert!(!s.avanzar(t + ms(3000)));
        assert_eq!(s.numero(t + ms(3000)), None);
        assert!(!s.avanzar(t + ms(3030)));
        assert!(s.avanzar(t + ms(3100)));
        assert!(!s.avanzar(t + ms(3200)));
        assert_eq!(s.tiempo(t + ms(4100)), ms(1000));
    }

    #[test]
    fn el_tiempo_no_cuenta_las_pausas() {
        let t = Instant::now();
        let mut s = grabando(t);
        let t = t + DESPEJE;
        s.pausar(true, t + ms(5000)).unwrap();
        s.pausar(true, t + ms(6000)).unwrap();
        assert_eq!(s.tiempo(t + ms(60_000)), ms(5000));
        s.pausar(false, t + ms(60_000)).unwrap();
        s.pausar(false, t + ms(61_000)).unwrap();
        assert_eq!(s.tiempo(t + ms(62_000)), ms(7000));
    }

    #[test]
    fn contar_otra_vez_reinicia_el_tiempo() {
        let t = Instant::now();
        let mut s = grabando(t);
        s.pausar(true, t + ms(9000)).unwrap();
        s.contar(3, t + ms(9000));
        assert_eq!(s.tiempo(t + ms(9500)), Duration::ZERO);
        assert_eq!(s.numero(t + ms(9500)), Some(3));
    }

    #[test]
    fn al_rehacer_se_cuenta_y_el_tiempo_sigue_desde_el_punto() {
        let t = Instant::now();
        let mut s = grabando(t);
        s.volver(ms(4000), t + ms(9000)).unwrap();
        s.volver(ms(0), t + ms(9500)).unwrap();
        s.volver(ms(2000), t + ms(9900)).unwrap();
        assert_eq!(s.tiempo(t + ms(20_000)), ms(2000));
        s.contar(3, t + ms(20_000));
        assert_eq!(s.numero(t + ms(20_000)), Some(3));
        assert_eq!(s.tiempo(t + ms(21_000)), ms(2000));
        assert!(!s.avanzar(t + ms(23_000)));
        assert!(s.avanzar(t + ms(23_100)));
        assert_eq!(s.tiempo(t + ms(24_100)), ms(3000));
    }

    #[test]
    fn cancelar_la_vuelta_deja_la_pausa_donde_estaba() {
        let t = Instant::now();
        let mut s = grabando(t);
        let t = t + DESPEJE;
        s.volver(ms(4000), t + ms(9000)).unwrap();
        s.volver(ms(0), t + ms(12_000)).unwrap();
        s.pausar(true, t + ms(15_000)).unwrap();
        assert_eq!(s.fase(), Fase::Pausada { total: ms(9000) });
    }

    #[test]
    fn no_se_rehace_lo_que_no_graba() {
        let t = Instant::now();
        let mut s = Sesion::nueva();
        assert!(s.volver(ms(0), t).is_err());
        s.contar(3, t);
        assert!(s.volver(ms(0), t).is_err());
    }

    #[test]
    fn no_se_pausa_lo_que_no_graba() {
        let t = Instant::now();
        let mut s = Sesion::nueva();
        assert!(s.pausar(true, t).is_err());
        s.contar(3, t);
        assert!(s.pausar(true, t).is_err());
        assert_eq!(s.numero(t), Some(3));
    }

    #[test]
    fn descartar_pide_confirmacion_y_caduca() {
        let t = Instant::now();
        let mut s = grabando(t);
        assert_eq!(s.descartar(t), Descarte::Confirmar);
        assert_eq!(s.descartar(t + ms(150)), Descarte::Repetido);
        assert_eq!(s.descartar(t + ms(900)), Descarte::Confirmado);
        assert_eq!(s.descartar(t + ms(1000)), Descarte::Confirmar);
        s.avanzar(t + ms(5000));
        assert!(!s.por_confirmar());
        assert_eq!(s.descartar(t + ms(6000)), Descarte::Confirmar);
    }

    #[test]
    fn escribe_el_tiempo() {
        assert_eq!(reloj(ms(999)), "0:00");
        assert_eq!(reloj(ms(65_000)), "1:05");
        assert_eq!(reloj(ms(3_725_000)), "1:02:05");
    }
}
