use std::str::FromStr;

pub const DIAMETRO_INICIAL: f64 = 200.0;
const DIAMETRO_MINIMO: f64 = 120.0;
const DIAMETRO_MAXIMO: f64 = 400.0;
const MARGEN_CIRCULO: f64 = 24.0;
pub const HUECO_BARRA: i32 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
}

impl Rect {
    pub fn derecha(self) -> i32 {
        self.x + self.ancho
    }

    pub fn abajo(self) -> i32 {
        self.y + self.alto
    }

    pub fn interseccion(self, otro: Rect) -> Option<Rect> {
        let x = self.x.max(otro.x);
        let y = self.y.max(otro.y);
        let ancho = self.derecha().min(otro.derecha()) - x;
        let alto = self.abajo().min(otro.abajo()) - y;
        (ancho > 0 && alto > 0).then_some(Rect { x, y, ancho, alto })
    }

    pub fn area(self) -> i64 {
        i64::from(self.ancho) * i64::from(self.alto)
    }
}

impl FromStr for Rect {
    type Err = String;

    /// `WxH+X+Y`; en un monitor a la izquierda o encima del principal, `+-X` o `-X`.
    fn from_str(texto: &str) -> Result<Self, String> {
        let error = || format!("zona no válida: «{texto}», se espera WxH+X+Y");
        let (ancho, resto) = texto.split_once('x').ok_or_else(error)?;
        let corte_x = resto.find(['+', '-']).ok_or_else(error)?;
        let (alto, posicion) = resto.split_at(corte_x);
        let corte_y = posicion
            .char_indices()
            .skip(1)
            .find(|&(i, c)| matches!(c, '+' | '-') && posicion.as_bytes()[i - 1].is_ascii_digit())
            .ok_or_else(error)?
            .0;
        let (x, y) = posicion.split_at(corte_y);
        let numero = |parte: &str| -> Result<i32, String> {
            let parte = parte.strip_prefix('+').unwrap_or(parte);
            let valor: i32 = parte.parse().map_err(|_| error())?;
            (valor.abs() <= 65_535).then_some(valor).ok_or_else(error)
        };
        let zona = Rect {
            x: numero(x)?,
            y: numero(y)?,
            ancho: numero(ancho)?,
            alto: numero(alto)?,
        };
        (zona.ancho > 0 && zona.alto > 0)
            .then_some(zona)
            .ok_or_else(error)
    }
}

/// Círculo de la cámara, en coordenadas de la zona y siempre dentro de ella.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circulo {
    pub cx: f64,
    pub cy: f64,
    pub diametro: f64,
}

impl Circulo {
    pub fn inicial(zona: Rect) -> Self {
        let diametro = acotar_diametro(DIAMETRO_INICIAL, zona);
        let separacion = MARGEN_CIRCULO + diametro / 2.0;
        Circulo {
            cx: 0.0,
            cy: 0.0,
            diametro,
        }
        .en(separacion, f64::from(zona.alto) - separacion, zona)
    }

    pub fn en(self, cx: f64, cy: f64, zona: Rect) -> Self {
        let radio = self.radio();
        Circulo {
            cx: cx.clamp(radio, f64::from(zona.ancho) - radio),
            cy: cy.clamp(radio, f64::from(zona.alto) - radio),
            ..self
        }
    }

    pub fn con_diametro(self, diametro: f64, zona: Rect) -> Self {
        Circulo {
            diametro: acotar_diametro(diametro, zona),
            ..self
        }
        .en(self.cx, self.cy, zona)
    }

    pub fn radio(self) -> f64 {
        self.diametro / 2.0
    }

    pub fn contiene(self, x: f64, y: f64) -> bool {
        (x - self.cx).hypot(y - self.cy) <= self.radio()
    }

    /// Franjas horizontales que cubren el círculo, para la región que recibe el ratón.
    pub fn franjas(self) -> Vec<Rect> {
        const ALTO: i32 = 4;
        let radio = self.radio();
        let arriba = (self.cy - radio).floor() as i32;
        let abajo = (self.cy + radio).ceil() as i32;
        (arriba..abajo)
            .step_by(ALTO as usize)
            .filter_map(|y| {
                let alto = ALTO.min(abajo - y);
                let distancia = f64::from(y) + f64::from(alto) / 2.0 - self.cy;
                let medio = (radio * radio - distancia * distancia).max(0.0).sqrt();
                let x = (self.cx - medio).floor() as i32;
                let ancho = (self.cx + medio).ceil() as i32 - x;
                (ancho > 0).then_some(Rect { x, y, ancho, alto })
            })
            .collect()
    }
}

fn acotar_diametro(diametro: f64, zona: Rect) -> f64 {
    let cabe = f64::from(zona.ancho.min(zona.alto));
    diametro.clamp(DIAMETRO_MINIMO, DIAMETRO_MAXIMO).min(cabe)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lado {
    Debajo,
    Encima,
    Costado,
    /// Se graba con la zona: no hay sitio fuera.
    Dentro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Talla {
    pub ancho: i32,
    pub alto: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sitio {
    pub lado: Lado,
    pub compacta: bool,
    pub x: i32,
    pub y: i32,
}

/// Siempre hay sitio para la barra: fuera de la zona si cabe, aunque sea compacta y pegada a ella,
/// y si no, dentro.
pub fn colocar_barra(zona: Rect, monitor: Rect, normal: Talla, compacta: Talla) -> Sitio {
    let abajo = (zona.abajo() - HUECO_BARRA).min(monitor.abajo()) - normal.alto;
    let abajo = abajo.max(monitor.y);
    let fuera = |talla: Talla, hueco: i32, compacta: bool| {
        let debajo = zona.abajo() + hueco;
        let encima = zona.y - hueco - talla.alto;
        let (lado, y) = if debajo + talla.alto <= monitor.abajo() {
            (Lado::Debajo, debajo)
        } else if encima >= monitor.y {
            (Lado::Encima, encima)
        } else {
            return None;
        };
        let x = centrar(zona, monitor, talla.ancho);
        Some(Sitio {
            lado,
            compacta,
            x,
            y,
        })
    };
    let al_lado = || {
        let derecha = zona.derecha() + HUECO_BARRA;
        let izquierda = zona.x - HUECO_BARRA - normal.ancho;
        let x = if derecha + normal.ancho <= monitor.derecha() {
            derecha
        } else if izquierda >= monitor.x {
            izquierda
        } else {
            return None;
        };
        Some(Sitio {
            lado: Lado::Costado,
            compacta: false,
            x,
            y: abajo,
        })
    };
    fuera(normal, HUECO_BARRA, false)
        .or_else(|| fuera(compacta, 0, true))
        .or_else(al_lado)
        .unwrap_or_else(|| Sitio {
            lado: Lado::Dentro,
            compacta: false,
            x: centrar(zona, monitor, normal.ancho),
            y: abajo,
        })
}

fn centrar(zona: Rect, monitor: Rect, ancho: i32) -> i32 {
    (zona.x + (zona.ancho - ancho) / 2)
        .min(monitor.derecha() - ancho)
        .max(monitor.x)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const MONITOR: Rect = Rect {
        x: 0,
        y: 0,
        ancho: 2560,
        alto: 1440,
    };

    fn zona(texto: &str) -> Rect {
        texto.parse().unwrap()
    }

    #[test]
    fn lee_zonas() {
        assert_eq!(
            zona("900x560+200+300"),
            Rect {
                x: 200,
                y: 300,
                ancho: 900,
                alto: 560
            }
        );
        assert_eq!(zona("10x20+-1920+0").x, -1920);
        assert_eq!(zona("10x20-1920-30").y, -30);
    }

    #[test]
    fn rechaza_zonas_rotas() {
        for texto in [
            "",
            "900x560",
            "900x560+1",
            "x+1+1",
            "0x10+0+0",
            "-5x10+0+0",
            "9x9+a+1",
            "9x9+1+1+1",
            "9x9+1+",
            "99999999x9+0+0",
            "ñx9+1+1",
            "9x9+ñ+1",
        ] {
            assert!(texto.parse::<Rect>().is_err(), "{texto}");
        }
    }

    #[test]
    fn el_circulo_empieza_abajo_a_la_izquierda() {
        let c = Circulo::inicial(zona("900x560+200+200"));
        assert_eq!((c.cx, c.cy, c.diametro), (124.0, 436.0, 200.0));
    }

    #[test]
    fn el_circulo_no_sale_de_la_zona() {
        let z = zona("900x560+200+200");
        let c = Circulo::inicial(z);
        assert_eq!(
            c.en(-500.0, 9000.0, z),
            Circulo {
                cx: 100.0,
                cy: 460.0,
                ..c
            }
        );
        let grande = c.con_diametro(9000.0, z);
        assert_eq!(
            (grande.cx, grande.cy, grande.diametro),
            (200.0, 360.0, 400.0)
        );
        assert_eq!(c.con_diametro(1.0, z).diametro, 120.0);
    }

    #[test]
    fn en_una_zona_pequena_el_circulo_cabe() {
        let z = zona("300x90+0+0");
        let c = Circulo::inicial(z);
        assert_eq!((c.diametro, c.cy), (90.0, 45.0));
        assert_eq!(c.con_diametro(400.0, z).diametro, 90.0);
    }

    #[test]
    fn las_franjas_cubren_el_circulo_y_no_las_esquinas() {
        let c = Circulo {
            cx: 100.0,
            cy: 100.0,
            diametro: 200.0,
        };
        let dentro = |x: i32, y: i32| {
            c.franjas()
                .iter()
                .any(|f| x >= f.x && x < f.derecha() && y >= f.y && y < f.abajo())
        };
        assert!(dentro(100, 100) && dentro(2, 100) && dentro(197, 100) && dentro(100, 2));
        assert!(!dentro(10, 10) && !dentro(190, 190));
    }

    const NORMAL: Talla = Talla {
        ancho: 300,
        alto: 48,
    };
    const COMPACTA: Talla = Talla {
        ancho: 240,
        alto: 30,
    };

    #[test]
    fn la_barra_siempre_tiene_sitio() {
        let coloca = |z: &str| {
            let s = colocar_barra(zona(z), MONITOR, NORMAL, COMPACTA);
            (s.lado, s.compacta, s.x, s.y)
        };
        assert_eq!(coloca("900x560+200+200"), (Lado::Debajo, false, 500, 772));
        assert_eq!(coloca("900x560+200+880"), (Lado::Encima, false, 500, 820));
        assert_eq!(coloca("100x100+0+0"), (Lado::Debajo, false, 0, 112));
        assert_eq!(coloca("100x100+2460+0"), (Lado::Debajo, false, 2260, 112));
        // Una ventana a todo lo que deja la barra de Omarchy.
        assert_eq!(coloca("2540x1400+10+30"), (Lado::Encima, true, 1160, 0));
        assert_eq!(coloca("1280x1440+0+0"), (Lado::Costado, false, 1292, 1380));
        assert_eq!(
            coloca("1280x1440+1280+0"),
            (Lado::Costado, false, 968, 1380)
        );
        assert_eq!(coloca("2560x1440+0+0"), (Lado::Dentro, false, 1130, 1380));
    }

    #[test]
    fn la_barra_solo_pisa_la_zona_si_va_dentro() {
        for y in (0..1440).step_by(7) {
            for alto in [50, 400, 900, 1300, 1400, 1440] {
                let z = Rect {
                    x: 40,
                    y,
                    ancho: 700,
                    alto,
                };
                let s = colocar_barra(z, MONITOR, NORMAL, COMPACTA);
                let talla = if s.compacta { COMPACTA } else { NORMAL };
                let barra = Rect {
                    x: s.x,
                    y: s.y,
                    ancho: talla.ancho,
                    alto: talla.alto,
                };
                assert_eq!(barra.interseccion(z).is_some(), s.lado == Lado::Dentro);
                if s.lado != Lado::Dentro {
                    assert_eq!(barra.interseccion(MONITOR), Some(barra));
                }
            }
        }
    }
}
