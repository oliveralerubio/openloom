use serde::{Deserialize, Serialize};

const CUENTA_MAXIMA: u64 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "orden", rename_all = "lowercase")]
pub enum Orden {
    Contar {
        segundos: u64,
    },
    Pausada {
        si: bool,
    },
    /// Se vuelve atrás: al seguir, el tiempo irá por `ms`.
    Atras {
        ms: u64,
    },
    Dibujar {
        si: bool,
    },
    Salir,
}

impl Orden {
    pub fn leer(linea: &str) -> Result<Self, String> {
        match serde_json::from_str(linea) {
            Ok(Orden::Contar { segundos }) if segundos > CUENTA_MAXIMA => {
                Err(format!("cuenta demasiado larga: {segundos} s"))
            }
            Ok(orden) => Ok(orden),
            Err(_) => Err(format!("orden no reconocida: {}", linea.trim())),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Peticion {
    Parar,
    Pausa,
    Rehacer,
    Cancelar,
    Reiniciar,
    Descartar,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "evento", rename_all = "lowercase")]
pub enum Evento {
    Lista,
    Contada,
    Pedir { que: Peticion },
    Dibujando { si: bool },
    Error { texto: String },
}

impl Evento {
    pub fn linea(&self) -> String {
        serde_json::to_string(self).expect("un evento siempre se puede escribir")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_las_ordenes_del_contrato() {
        let casos = [
            (
                r#"{"orden":"contar","segundos":3}"#,
                Orden::Contar { segundos: 3 },
            ),
            (
                r#"{"orden":"pausada","si":true}"#,
                Orden::Pausada { si: true },
            ),
            (
                r#"{"orden":"atras","ms":23000}"#,
                Orden::Atras { ms: 23_000 },
            ),
            (
                r#"{"orden":"dibujar","si":false}"#,
                Orden::Dibujar { si: false },
            ),
            (r#"{"orden":"salir"}"#, Orden::Salir),
        ];
        for (linea, orden) in casos {
            assert_eq!(Orden::leer(linea), Ok(orden));
        }
    }

    #[test]
    fn lo_que_no_entiende_es_un_error_con_la_linea() {
        for linea in [
            r#"{"orden":"bailar"}"#,
            r#"{"orden":"contar"}"#,
            r#"{"orden":"contar","segundos":-1}"#,
            r#"{"orden":"pausada","si":"quizas"}"#,
            "hola",
        ] {
            assert_eq!(
                Orden::leer(linea),
                Err(format!("orden no reconocida: {linea}"))
            );
        }
        assert!(Orden::leer(r#"{"orden":"contar","segundos":61}"#).is_err());
    }

    #[test]
    fn escribe_los_eventos_del_contrato() {
        let casos = [
            (Evento::Lista, r#"{"evento":"lista"}"#),
            (Evento::Contada, r#"{"evento":"contada"}"#),
            (
                Evento::Pedir {
                    que: Peticion::Descartar,
                },
                r#"{"evento":"pedir","que":"descartar"}"#,
            ),
            (
                Evento::Pedir {
                    que: Peticion::Rehacer,
                },
                r#"{"evento":"pedir","que":"rehacer"}"#,
            ),
            (
                Evento::Dibujando { si: true },
                r#"{"evento":"dibujando","si":true}"#,
            ),
            (
                Evento::Error {
                    texto: "sin \"cámara\"\n".into(),
                },
                r#"{"evento":"error","texto":"sin \"cámara\"\n"}"#,
            ),
        ];
        for (evento, linea) in casos {
            assert_eq!(evento.linea(), linea);
        }
    }
}
