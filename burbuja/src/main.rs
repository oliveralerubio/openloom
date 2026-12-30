mod camara;
mod geometria;
mod interfaz;
mod lienzo;
mod protocolo;
mod sesion;
mod tema;
mod trazos;

use std::io::Write;
use std::process::{ExitCode, exit};

use gtk::glib;

use camara::Fuente;
use interfaz::{Interfaz, Opciones};
use protocolo::{Evento, Orden};

const USO: &str =
    "burbuja --zona WxH+X+Y [--camara /dev/videoN | --fuente-de-prueba] [--controles fuera|no]";

/// Si ya nadie lee la salida, quien nos lanzó murió: terminar es lo correcto.
pub fn emitir(evento: &Evento) {
    let mut salida = std::io::stdout().lock();
    if writeln!(salida, "{}", evento.linea())
        .and_then(|()| salida.flush())
        .is_err()
    {
        exit(0);
    }
}

fn main() -> ExitCode {
    let opciones = match leer_argumentos(std::env::args().skip(1)) {
        Ok(opciones) => opciones,
        Err(texto) => {
            eprintln!("{USO}");
            emitir(&Evento::Error { texto });
            return ExitCode::from(2);
        }
    };
    match iniciar(opciones) {
        Ok(()) => ExitCode::SUCCESS,
        Err(texto) => {
            emitir(&Evento::Error { texto });
            ExitCode::FAILURE
        }
    }
}

fn iniciar(opciones: Opciones) -> Result<(), String> {
    // SAFETY: aún no hay más hilos.
    // Con Cairo ocupa 21 MB propios en vez de los 51 de GL, con la misma CPU.
    unsafe { std::env::set_var("GSK_RENDERER", "cairo") };
    gtk::init().map_err(|e| format!("no se pudo abrir la pantalla: {e}"))?;
    let interfaz = Interfaz::abrir(opciones)?;
    let (envio, lineas) = async_channel::unbounded();
    std::thread::spawn(move || {
        for linea in std::io::stdin().lines().map_while(Result::ok) {
            if envio.send_blocking(linea).is_err() {
                break;
            }
        }
    });
    let bucle = glib::MainLoop::new(None, false);
    glib::spawn_future_local(glib::clone!(
        #[strong]
        bucle,
        async move {
            while let Ok(linea) = lineas.recv().await {
                if linea.trim().is_empty() {
                    continue;
                }
                let resultado = Orden::leer(&linea).and_then(|orden| interfaz.obedecer(orden));
                if let Err(texto) = resultado {
                    emitir(&Evento::Error { texto });
                }
            }
            bucle.quit();
        }
    ));
    bucle.run();
    Ok(())
}

fn leer_argumentos(mut argumentos: impl Iterator<Item = String>) -> Result<Opciones, String> {
    let mut zona = None;
    let mut fuente = None;
    let mut controles = true;
    while let Some(argumento) = argumentos.next() {
        let mut valor = || {
            argumentos
                .next()
                .ok_or_else(|| format!("falta el valor de {argumento}"))
        };
        match argumento.as_str() {
            "--zona" => zona = Some(valor()?.parse()?),
            "--camara" => fuente = Some(Fuente::Camara(valor()?.into())),
            "--fuente-de-prueba" => fuente = Some(Fuente::Prueba),
            "--controles" => {
                controles = match valor()?.as_str() {
                    "fuera" => true,
                    "no" => false,
                    otro => return Err(format!("--controles admite fuera o no, no «{otro}»")),
                }
            }
            otro => return Err(format!("opción desconocida: {otro}")),
        }
    }
    Ok(Opciones {
        zona: zona.ok_or("falta --zona WxH+X+Y")?,
        fuente,
        controles,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn leer(texto: &str) -> Result<Opciones, String> {
        leer_argumentos(texto.split_whitespace().map(str::to_owned))
    }

    #[test]
    fn lee_los_argumentos_del_contrato() {
        let o = leer("--zona 900x560+200+200 --camara /dev/video0 --controles no").unwrap();
        assert_eq!(o.zona.ancho, 900);
        assert_eq!(o.fuente, Some(Fuente::Camara("/dev/video0".into())));
        assert!(!o.controles);
        let o = leer("--zona 9x9+0+0").unwrap();
        assert_eq!((o.fuente, o.controles), (None, true));
    }

    #[test]
    fn rechaza_argumentos_rotos() {
        for texto in [
            "",
            "--zona",
            "--zona 9x9",
            "--zona 9x9+0+0 --camara",
            "--zona 9x9+0+0 --controles dentro",
            "--zona 9x9+0+0 --otra",
        ] {
            assert!(leer(texto).is_err(), "{texto}");
        }
    }
}
