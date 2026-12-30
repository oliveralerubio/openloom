use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use async_channel::{Receiver, Sender};
use turbojpeg::{Decompressor, Image, PixelFormat, ScalingFactor};
use v4l::buffer::Type;
use v4l::io::traits::CaptureStream;
use v4l::video::Capture;
use v4l::video::capture::Parameters;
use v4l::{Device, Format, FourCC};

const ANCHO: u32 = 1280;
const ALTO: u32 = 720;
const FPS: u32 = 30;
const ESPERA: Duration = Duration::from_secs(3);
const ROTOS_SEGUIDOS: u32 = 30;
const BYTES: usize = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fuente {
    Camara(PathBuf),
    Prueba,
}

/// Cuadrado central de la imagen, ya en espejo, en BGRA opaco.
#[derive(Debug, PartialEq, Eq)]
pub struct Cuadro {
    pub lado: usize,
    pub bgra: Vec<u8>,
}

type Aviso = Result<Cuadro, String>;

/// Captura en su propio hilo. Quien recibe solo ve el último cuadro; un error es el último aviso.
/// `lado` son los píxeles que ocupa el círculo y decide a qué tamaño se descomprime.
pub fn abrir(fuente: Fuente, lado: Arc<AtomicUsize>) -> Receiver<Aviso> {
    let (salida, entrada) = async_channel::bounded(1);
    thread::spawn(move || match fuente {
        Fuente::Prueba => patron(&salida),
        Fuente::Camara(ruta) => {
            if let Err(error) = capturar(&ruta, &lado, &salida) {
                let texto = format!("la cámara {} falló: {error}", ruta.display());
                let _ = salida.force_send(Err(texto));
            }
        }
    });
    entrada
}

fn capturar(ruta: &Path, lado: &AtomicUsize, salida: &Sender<Aviso>) -> Result<(), String> {
    let texto = |e: std::io::Error| e.to_string();
    let camara = Device::with_path(ruta).map_err(texto)?;
    let mjpeg = FourCC::new(b"MJPG");
    let formato = camara
        .set_format(&Format::new(ANCHO, ALTO, mjpeg))
        .map_err(texto)?;
    if formato.fourcc != mjpeg {
        return Err(format!("no da MJPEG sino {}", formato.fourcc));
    }
    camara
        .set_params(&Parameters::with_fps(FPS))
        .map_err(texto)?;
    let mut flujo =
        v4l::io::mmap::Stream::with_buffers(&camara, Type::VideoCapture, 3).map_err(texto)?;
    flujo.set_timeout(ESPERA);
    let mut decodificador = Decodificador::nuevo()?;
    let mut rotos = 0;
    loop {
        let (datos, meta) = flujo.next().map_err(texto)?;
        let jpeg = &datos[..datos.len().min(meta.bytesused as usize)];
        match decodificador.cuadro(jpeg, lado.load(Ordering::Relaxed)) {
            Ok(cuadro) => {
                rotos = 0;
                if salida.force_send(Ok(cuadro)).is_err() {
                    return Ok(());
                }
            }
            Err(error) => {
                rotos += 1;
                if rotos == ROTOS_SEGUIDOS {
                    return Err(format!("imágenes ilegibles: {error}"));
                }
            }
        }
    }
}

struct Decodificador {
    jpeg: Decompressor,
    pixeles: Vec<u8>,
}

impl Decodificador {
    fn nuevo() -> Result<Self, String> {
        let mut jpeg = Decompressor::new().map_err(|e| e.to_string())?;
        jpeg.set_accept_warnings(true);
        Ok(Decodificador {
            jpeg,
            pixeles: Vec::new(),
        })
    }

    fn cuadro(&mut self, datos: &[u8], lado: usize) -> Aviso {
        let texto = |e: turbojpeg::Error| e.to_string();
        let cabecera = self.jpeg.read_header(datos).map_err(texto)?;
        let escala = escala(cabecera.width.min(cabecera.height), lado);
        self.jpeg.set_scaling_factor(escala).map_err(texto)?;
        let (ancho, alto) = (escala.scale(cabecera.width), escala.scale(cabecera.height));
        self.pixeles.resize(ancho * alto * BYTES, 0);
        self.jpeg
            .decompress(
                datos,
                Image {
                    pixels: self.pixeles.as_mut_slice(),
                    width: ancho,
                    pitch: ancho * BYTES,
                    height: alto,
                    format: PixelFormat::BGRA,
                },
            )
            .map_err(texto)?;
        Ok(centro_en_espejo(&self.pixeles, ancho, alto))
    }
}

/// La menor de las escalas con descompresión acelerada que no deja la imagen por debajo de `lado`.
fn escala(corto: usize, lado: usize) -> ScalingFactor {
    [4, 2]
        .map(|divisor| ScalingFactor::new(1, divisor))
        .into_iter()
        .find(|escala| escala.scale(corto) >= lado)
        .unwrap_or(ScalingFactor::ONE)
}

fn centro_en_espejo(pixeles: &[u8], ancho: usize, alto: usize) -> Cuadro {
    let lado = ancho.min(alto);
    let (izquierda, arriba) = ((ancho - lado) / 2, (alto - lado) / 2);
    let mut bgra = Vec::with_capacity(lado * lado * BYTES);
    for fila in pixeles.chunks_exact(ancho * BYTES).skip(arriba).take(lado) {
        let (fila, _) = fila[izquierda * BYTES..][..lado * BYTES].as_chunks::<BYTES>();
        bgra.extend(fila.iter().rev().flatten());
    }
    Cuadro { lado, bgra }
}

/// Imagen inventada para probar sin cámara: la mitad izquierda azul, la derecha naranja y un
/// disco claro que da vueltas. En el círculo se ven al revés, como en un espejo.
fn patron(salida: &Sender<Aviso>) {
    const ANCHO: usize = 640;
    const ALTO: usize = 360;
    let inicio = Instant::now();
    let mut pixeles = vec![0; ANCHO * ALTO * BYTES];
    loop {
        let giro = inicio.elapsed().as_secs_f32() * 2.0;
        let disco_x = ANCHO as f32 / 2.0 + 100.0 * giro.cos();
        let disco_y = ALTO as f32 / 2.0 + 100.0 * giro.sin();
        let (celdas, _) = pixeles.as_chunks_mut::<BYTES>();
        for (i, celda) in celdas.iter_mut().enumerate() {
            let (x, y) = (i % ANCHO, i / ANCHO);
            let (dx, dy) = (x as f32 - disco_x, y as f32 - disco_y);
            *celda = if dx * dx + dy * dy < 900.0 {
                [235, 245, 250, 255]
            } else if x < ANCHO / 2 {
                [170, 110, 50, 255]
            } else {
                [60, 140, 225, 255]
            };
        }
        if salida
            .force_send(Ok(centro_en_espejo(&pixeles, ANCHO, ALTO)))
            .is_err()
        {
            return;
        }
        thread::sleep(Duration::from_secs(1) / FPS);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn recorta_el_centro_y_lo_refleja() {
        let pixel = |n: u8| [n; BYTES];
        let ancha: Vec<u8> = (0..8).flat_map(pixel).collect();
        let esperado: Vec<u8> = [2, 1, 6, 5].into_iter().flat_map(pixel).collect();
        assert_eq!(
            centro_en_espejo(&ancha, 4, 2),
            Cuadro {
                lado: 2,
                bgra: esperado
            }
        );
        let alta: Vec<u8> = (0..8).flat_map(pixel).collect();
        let esperado: Vec<u8> = [3, 2, 5, 4].into_iter().flat_map(pixel).collect();
        assert_eq!(centro_en_espejo(&alta, 2, 4).bgra, esperado);
    }

    #[test]
    fn descomprime_al_menor_tamano_que_basta() {
        let divisor = |lado| escala(720, lado).denom();
        assert_eq!(
            [divisor(120), divisor(180), divisor(200), divisor(400)],
            [4, 4, 2, 1]
        );
    }

    fn jpeg_de_dos_mitades() -> Vec<u8> {
        let (ancho, alto) = (ANCHO as usize, ALTO as usize);
        let pixeles: Vec<u8> = (0..ancho * alto)
            .flat_map(|i| {
                if i % ancho < ancho / 2 {
                    [200, 0, 0, 255]
                } else {
                    [0, 0, 200, 255]
                }
            })
            .collect();
        let imagen = Image {
            pixels: pixeles.as_slice(),
            width: ancho,
            pitch: ancho * BYTES,
            height: alto,
            format: PixelFormat::BGRA,
        };
        turbojpeg::compress(imagen, 80, turbojpeg::Subsamp::Sub2x1)
            .unwrap()
            .to_vec()
    }

    #[test]
    fn un_jpeg_de_camara_sale_cuadrado_y_en_espejo() {
        let cuadro = Decodificador::nuevo()
            .unwrap()
            .cuadro(&jpeg_de_dos_mitades(), 200)
            .unwrap();
        assert_eq!(cuadro.lado, 360);
        let fila = &cuadro.bgra[..360 * BYTES];
        assert!(
            fila[2] > 150 && fila[0] < 50,
            "la izquierda es la mitad roja"
        );
        assert!(fila[359 * BYTES] > 150 && fila[359 * BYTES + 2] < 50);
        assert!(cuadro.bgra.iter().skip(3).step_by(BYTES).all(|&a| a == 255));
    }

    #[test]
    fn un_jpeg_roto_es_un_error_y_el_siguiente_se_lee() {
        let mut decodificador = Decodificador::nuevo().unwrap();
        assert!(decodificador.cuadro(b"no soy una imagen", 200).is_err());
        assert!(decodificador.cuadro(&[], 200).is_err());
        assert!(decodificador.cuadro(&jpeg_de_dos_mitades(), 200).is_ok());
    }

    #[test]
    fn una_camara_que_no_existe_da_un_aviso() {
        let avisos = abrir(
            Fuente::Camara("/dev/no-existe".into()),
            Arc::new(AtomicUsize::new(200)),
        );
        let error = avisos.recv_blocking().unwrap().unwrap_err();
        assert!(error.contains("/dev/no-existe"), "{error}");
        assert!(avisos.recv_blocking().is_err());
    }
}
