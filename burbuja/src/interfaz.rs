use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use gtk::prelude::*;
use gtk::{gdk, glib, graphene, gsk};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

use crate::camara::{self, Cuadro, Fuente};
use crate::emitir;
use crate::geometria::{self, Circulo, Lado, Rect, Sitio, Talla};
use crate::lienzo::Lienzo;
use crate::protocolo::{Evento, Orden, Peticion};
use crate::sesion::{Descarte, Fase, Sesion, reloj};
use crate::tema::Tema;
use crate::trazos::Trazo;

const PASO: Duration = Duration::from_millis(100);
const ESPERA_LISTA: Duration = Duration::from_secs(4);
const ESPERA_PISTA: Duration = Duration::from_millis(350);
const ALTO_PISTA: i32 = 48;
const HUECO_PISTA: i32 = 12;
/// Lo que deja libre la barra de Omarchy sobre una ventana.
const ALTO_COMPACTA: i32 = 30;
const GROSOR_ARO: f32 = 3.0;
const GROSOR_TRAZO: f32 = 5.0;
const PASO_RUEDA: f64 = 20.0;

pub struct Opciones {
    pub zona: Rect,
    pub fuente: Option<Fuente>,
}

enum Imagen {
    Ninguna,
    Esperando,
    Viva(gdk::MemoryTexture),
}

enum Arrastre {
    Nada,
    Circulo { dx: f64, dy: f64 },
    Trazo,
}

struct TrazoPintado {
    trazo: Trazo,
    camino: gsk::Path,
}

struct Escena {
    zona: Rect,
    circulo: Circulo,
    imagen: Imagen,
    trazos: Vec<TrazoPintado>,
    dibujando: bool,
    arrastre: Arrastre,
    color_trazo: gdk::RGBA,
}

pub struct Interfaz {
    escena: Rc<RefCell<Escena>>,
    sesion: RefCell<Sesion>,
    lado: Arc<AtomicUsize>,
    ventana: gtk::Window,
    capas: gtk::Overlay,
    capa_camara: Lienzo,
    capa_trazos: Lienzo,
    cuenta: gtk::Label,
    barra: Barra,
    pendiente_lista: Cell<Option<Instant>>,
    desvaneciendo: Cell<bool>,
}

impl Interfaz {
    pub fn abrir(opciones: Opciones) -> Result<Rc<Self>, String> {
        let pantalla = gdk::Display::default().ok_or("no hay pantalla")?;
        if !gtk4_layer_shell::is_supported() {
            return Err("el escritorio no admite capas (layer-shell)".into());
        }
        let (monitor, area) = monitor_de(&pantalla, opciones.zona)?;
        let zona = opciones
            .zona
            .interseccion(area)
            .ok_or("la zona está fuera de la pantalla")?;
        let tema = Tema::actual();
        poner_estilo(&pantalla, &tema, zona);

        let escena = Rc::new(RefCell::new(Escena {
            zona,
            circulo: Circulo::inicial(zona),
            imagen: match opciones.fuente {
                Some(_) => Imagen::Esperando,
                None => Imagen::Ninguna,
            },
            trazos: Vec::new(),
            dibujando: false,
            arrastre: Arrastre::Nada,
            color_trazo: gdk::RGBA::parse(&tema.peligro).unwrap_or(gdk::RGBA::RED),
        }));
        let capa_camara = Lienzo::nuevo({
            let escena = escena.clone();
            move |instantanea| escena.borrow().pintar_camara(instantanea)
        });
        let capa_trazos = Lienzo::nuevo({
            let escena = escena.clone();
            move |instantanea| escena.borrow().pintar_trazos(instantanea)
        });
        let cuenta = gtk::Label::builder()
            .css_classes(["cuenta"])
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .visible(false)
            .build();
        let capas = gtk::Overlay::builder().child(&capa_camara).build();
        capas.add_overlay(&capa_trazos);
        capas.add_overlay(&cuenta);

        let ventana = ventana_en(&monitor, "openloom-burbuja");
        situar(&ventana, area, zona.x, zona.y);
        ventana.set_default_size(zona.ancho, zona.alto);
        ventana.set_child(Some(&capas));

        let interfaz = Rc::new(Interfaz {
            escena,
            sesion: RefCell::new(Sesion::nueva()),
            lado: Arc::new(AtomicUsize::new(0)),
            ventana,
            capas,
            capa_camara,
            capa_trazos,
            cuenta,
            barra: Barra::nueva(&monitor, area, zona),
            pendiente_lista: Cell::new(Some(Instant::now())),
            desvaneciendo: Cell::new(false),
        });
        interfaz.conectar_raton();
        interfaz.conectar_barra();
        interfaz.ventana.connect_map(glib::clone!(
            #[strong]
            interfaz,
            move |_| interfaz.actualizar_entrada()
        ));
        interfaz.actualizar_entrada();
        interfaz.ventana.present();
        interfaz.barra.ventana.present();
        if let Some(fuente) = opciones.fuente {
            interfaz.conectar_camara(fuente);
        }
        glib::timeout_add_local(
            PASO,
            glib::clone!(
                #[strong]
                interfaz,
                move || {
                    interfaz.avanzar();
                    glib::ControlFlow::Continue
                }
            ),
        );
        Ok(interfaz)
    }

    pub fn obedecer(self: &Rc<Self>, orden: Orden) -> Result<(), String> {
        let ahora = Instant::now();
        match orden {
            Orden::Contar { segundos } => {
                self.sesion.borrow_mut().contar(segundos, ahora);
                self.escena.borrow_mut().trazos.clear();
                self.capa_trazos.queue_draw();
                self.dibujar(false);
            }
            Orden::Pausada { si } => self.sesion.borrow_mut().pausar(si, ahora)?,
            Orden::Atras { ms } => {
                let punto = Duration::from_millis(ms);
                self.sesion.borrow_mut().volver(punto, ahora)?;
                self.dibujar(false);
            }
            Orden::Dibujar { si } => self.dibujar(si),
            Orden::Salir => std::process::exit(0),
        }
        self.refrescar(ahora);
        Ok(())
    }

    fn avanzar(self: &Rc<Self>) {
        let ahora = Instant::now();
        if let Some(desde) = self.pendiente_lista.get() {
            let falta_imagen = matches!(self.escena.borrow().imagen, Imagen::Esperando);
            let a_tiempo = ahora.duration_since(desde) < ESPERA_LISTA;
            if self.ventana.is_mapped() && !(falta_imagen && a_tiempo) {
                self.pendiente_lista.set(None);
                emitir(&Evento::Lista);
            }
        }
        if self.sesion.borrow_mut().avanzar(ahora) {
            emitir(&Evento::Contada);
        }
        self.refrescar(ahora);
        self.envejecer_trazos(ahora);
    }

    fn refrescar(&self, ahora: Instant) {
        let sesion = self.sesion.borrow();
        let numero = sesion.numero(ahora);
        if let Some(numero) = numero {
            self.cuenta.set_label(&numero.to_string());
        }
        self.cuenta.set_visible(numero.is_some());
        self.barra.mostrar(Vista {
            tiempo: reloj(sesion.tiempo(ahora)),
            corre: matches!(sesion.fase(), Fase::Grabando { .. }),
            pausada: matches!(sesion.fase(), Fase::Pausada { .. } | Fase::Atras { .. }),
            atras: matches!(sesion.fase(), Fase::Atras { .. }),
            al_principio: matches!(sesion.fase(), Fase::Atras { punto, .. } if punto.is_zero()),
            dibujando: self.escena.borrow().dibujando,
            por_confirmar: sesion.por_confirmar(),
        });
    }

    /// Solo pide cuadros al monitor mientras algún trazo se está borrando.
    fn envejecer_trazos(self: &Rc<Self>, ahora: Instant) {
        let toca = self
            .escena
            .borrow()
            .trazos
            .iter()
            .any(|t| t.trazo.opacidad(ahora) != Some(1.0));
        if !toca || self.desvaneciendo.replace(true) {
            return;
        }
        self.capa_trazos.add_tick_callback(glib::clone!(
            #[strong(rename_to = interfaz)]
            self,
            move |capa, _| {
                let ahora = Instant::now();
                let mut escena = interfaz.escena.borrow_mut();
                escena.trazos.retain(|t| t.trazo.opacidad(ahora).is_some());
                capa.queue_draw();
                if escena
                    .trazos
                    .iter()
                    .any(|t| t.trazo.opacidad(ahora) != Some(1.0))
                {
                    glib::ControlFlow::Continue
                } else {
                    interfaz.desvaneciendo.set(false);
                    glib::ControlFlow::Break
                }
            }
        ));
    }

    fn dibujar(&self, si: bool) {
        {
            let mut escena = self.escena.borrow_mut();
            if escena.dibujando == si {
                return;
            }
            escena.dibujando = si;
            escena.soltar();
        }
        self.ventana.set_keyboard_mode(if si {
            KeyboardMode::Exclusive
        } else {
            KeyboardMode::None
        });
        self.actualizar_entrada();
        emitir(&Evento::Dibujando { si });
    }

    fn actualizar_entrada(&self) {
        let escena = self.escena.borrow();
        self.capas.set_cursor_from_name(Some(if escena.dibujando {
            "crosshair"
        } else {
            "grab"
        }));
        let escala = f64::from(self.ventana.scale_factor());
        self.lado.store(
            (escena.circulo.diametro * escala).ceil() as usize,
            Ordering::Relaxed,
        );
        let Some(superficie) = self.ventana.surface() else {
            return;
        };
        let franjas = match (escena.dibujando, &escena.imagen) {
            (true, _) => vec![Rect {
                x: 0,
                y: 0,
                ..escena.zona
            }],
            (false, Imagen::Ninguna) => Vec::new(),
            (false, _) => escena.circulo.franjas(),
        };
        let franjas: Vec<_> = franjas
            .iter()
            .map(|r| gtk::cairo::RectangleInt::new(r.x, r.y, r.ancho, r.alto))
            .collect();
        superficie.set_input_region(Some(&gtk::cairo::Region::create_rectangles(&franjas)));
        self.capa_camara.queue_draw();
    }

    fn conectar_camara(self: &Rc<Self>, fuente: Fuente) {
        let avisos = camara::abrir(fuente, self.lado.clone());
        glib::spawn_future_local(glib::clone!(
            #[strong(rename_to = interfaz)]
            self,
            async move {
                while let Ok(aviso) = avisos.recv().await {
                    match aviso {
                        Ok(cuadro) => {
                            interfaz.escena.borrow_mut().imagen = Imagen::Viva(textura(cuadro));
                            interfaz.capa_camara.queue_draw();
                        }
                        Err(texto) => {
                            interfaz.escena.borrow_mut().imagen = Imagen::Ninguna;
                            interfaz.actualizar_entrada();
                            emitir(&Evento::Error { texto });
                        }
                    }
                }
            }
        ));
    }

    fn conectar_raton(self: &Rc<Self>) {
        let arrastre = gtk::GestureDrag::new();
        arrastre.connect_drag_begin(glib::clone!(
            #[strong(rename_to = interfaz)]
            self,
            move |_, x, y| {
                interfaz.escena.borrow_mut().agarrar(x, y);
                interfaz.capa_trazos.queue_draw();
            }
        ));
        arrastre.connect_drag_update(glib::clone!(
            #[strong(rename_to = interfaz)]
            self,
            move |gesto, dx, dy| {
                if let Some((x, y)) = gesto.start_point() {
                    interfaz.arrastrar(x + dx, y + dy);
                }
            }
        ));
        arrastre.connect_end(glib::clone!(
            #[strong(rename_to = interfaz)]
            self,
            move |_, _| interfaz.escena.borrow_mut().soltar()
        ));
        self.capas.add_controller(arrastre);

        let rueda = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
        rueda.connect_scroll(glib::clone!(
            #[strong(rename_to = interfaz)]
            self,
            move |rueda, _, dy| {
                let paso = match rueda.unit() {
                    gdk::ScrollUnit::Surface => 1.0,
                    _ => PASO_RUEDA,
                };
                {
                    let mut escena = interfaz.escena.borrow_mut();
                    let diametro = escena.circulo.diametro - dy * paso;
                    escena.circulo = escena.circulo.con_diametro(diametro, escena.zona);
                }
                interfaz.actualizar_entrada();
                glib::Propagation::Stop
            }
        ));
        self.capas.add_controller(rueda);

        let teclas = gtk::EventControllerKey::new();
        teclas.connect_key_pressed(glib::clone!(
            #[strong(rename_to = interfaz)]
            self,
            move |_, tecla, _, _| {
                if tecla != gdk::Key::Escape {
                    return glib::Propagation::Proceed;
                }
                interfaz.dibujar(false);
                interfaz.refrescar(Instant::now());
                glib::Propagation::Stop
            }
        ));
        self.ventana.add_controller(teclas);
    }

    fn arrastrar(&self, x: f64, y: f64) {
        let mut escena = self.escena.borrow_mut();
        match escena.arrastre {
            Arrastre::Nada => {}
            Arrastre::Circulo { dx, dy } => {
                escena.circulo = escena.circulo.en(x + dx, y + dy, escena.zona);
                drop(escena);
                self.actualizar_entrada();
            }
            Arrastre::Trazo => {
                if let Some(actual) = escena.trazos.last_mut()
                    && actual.trazo.seguir(x, y)
                {
                    actual.camino = camino(&actual.trazo.puntos);
                    self.capa_trazos.queue_draw();
                }
            }
        }
    }

    fn conectar_barra(self: &Rc<Self>) {
        let barra = &self.barra;
        for (boton, que) in [
            (&barra.parar, Peticion::Parar),
            (&barra.pausa, Peticion::Pausa),
            (&barra.rehacer, Peticion::Rehacer),
            (&barra.cancelar, Peticion::Cancelar),
            (&barra.reiniciar, Peticion::Reiniciar),
        ] {
            boton.connect_clicked(move |_| emitir(&Evento::Pedir { que }));
        }
        barra.dibujar.connect_clicked(glib::clone!(
            #[strong(rename_to = interfaz)]
            self,
            move |_| {
                let si = !interfaz.escena.borrow().dibujando;
                interfaz.dibujar(si);
                interfaz.refrescar(Instant::now());
            }
        ));
        barra.descartar.connect_clicked(glib::clone!(
            #[strong(rename_to = interfaz)]
            self,
            move |_| {
                let ahora = Instant::now();
                let descarte = interfaz.sesion.borrow_mut().descartar(ahora);
                if descarte == Descarte::Confirmado {
                    emitir(&Evento::Pedir {
                        que: Peticion::Descartar,
                    });
                }
                interfaz.refrescar(ahora);
            }
        ));
    }
}

impl Escena {
    fn agarrar(&mut self, x: f64, y: f64) {
        self.arrastre = if self.dibujando {
            let trazo = Trazo::nuevo(x, y);
            let camino = camino(&trazo.puntos);
            self.trazos.push(TrazoPintado { trazo, camino });
            Arrastre::Trazo
        } else if self.circulo.contiene(x, y) {
            Arrastre::Circulo {
                dx: self.circulo.cx - x,
                dy: self.circulo.cy - y,
            }
        } else {
            Arrastre::Nada
        };
    }

    fn soltar(&mut self) {
        if let (Arrastre::Trazo, Some(ultimo)) = (&self.arrastre, self.trazos.last_mut()) {
            ultimo.trazo.soltado = Some(Instant::now());
        }
        self.arrastre = Arrastre::Nada;
    }

    fn pintar_camara(&self, instantanea: &gtk::Snapshot) {
        let (radio, lado) = (self.circulo.radio(), self.circulo.diametro as f32);
        let marco = graphene::Rect::new(
            (self.circulo.cx - radio) as f32,
            (self.circulo.cy - radio) as f32,
            lado,
            lado,
        );
        let redondo = gsk::RoundedRect::from_rect(marco, lado / 2.0);
        match &self.imagen {
            Imagen::Ninguna => return,
            Imagen::Esperando => {
                instantanea.push_rounded_clip(&redondo);
                instantanea.append_color(&gdk::RGBA::new(0.1, 0.1, 0.1, 1.0), &marco);
                instantanea.pop();
            }
            Imagen::Viva(textura) => {
                instantanea.push_rounded_clip(&redondo);
                instantanea.append_scaled_texture(textura, gsk::ScalingFilter::Linear, &marco);
                instantanea.pop();
            }
        }
        let aro = gdk::RGBA::new(1.0, 1.0, 1.0, 0.92);
        instantanea.append_border(&redondo, &[GROSOR_ARO; 4], &[aro; 4]);
    }

    fn pintar_trazos(&self, instantanea: &gtk::Snapshot) {
        let ahora = Instant::now();
        let pluma = gsk::Stroke::builder(GROSOR_TRAZO)
            .line_cap(gsk::LineCap::Round)
            .line_join(gsk::LineJoin::Round)
            .build();
        for pintado in &self.trazos {
            let Some(opacidad) = pintado.trazo.opacidad(ahora) else {
                continue;
            };
            let color = self.color_trazo.with_alpha(opacidad as f32);
            instantanea.append_stroke(&pintado.camino, &pluma, &color);
        }
    }
}

/// Une los puntos con curvas que pasan por la mitad de cada par, para que no se vean esquinas.
fn camino(puntos: &[(f64, f64)]) -> gsk::Path {
    let trazador = gsk::PathBuilder::new();
    let puntos: Vec<_> = puntos.iter().map(|&(x, y)| (x as f32, y as f32)).collect();
    if let [(x, y), resto @ ..] = puntos.as_slice() {
        trazador.move_to(*x, *y);
        for par in resto.windows(2) {
            let [(ax, ay), (bx, by)] = [par[0], par[1]];
            trazador.quad_to(ax, ay, (ax + bx) / 2.0, (ay + by) / 2.0);
        }
        let (fx, fy) = resto.last().copied().unwrap_or((x + 0.1, *y));
        trazador.line_to(fx, fy);
    }
    trazador.to_path()
}

fn textura(cuadro: Cuadro) -> gdk::MemoryTexture {
    let lado = cuadro.lado as i32;
    gdk::MemoryTexture::new(
        lado,
        lado,
        gdk::MemoryFormat::B8g8r8a8Premultiplied,
        &glib::Bytes::from_owned(cuadro.bgra),
        cuadro.lado * 4,
    )
}

fn monitor_de(pantalla: &gdk::Display, zona: Rect) -> Result<(gdk::Monitor, Rect), String> {
    pantalla
        .monitors()
        .iter::<gdk::Monitor>()
        .flatten()
        .filter_map(|monitor| {
            let g = monitor.geometry();
            let area = Rect {
                x: g.x(),
                y: g.y(),
                ancho: g.width(),
                alto: g.height(),
            };
            Some((zona.interseccion(area)?.area(), monitor, area))
        })
        .max_by_key(|(comun, _, _)| *comun)
        .map(|(_, monitor, area)| (monitor, area))
        .ok_or_else(|| "la zona está fuera de la pantalla".into())
}

fn ventana_en(monitor: &gdk::Monitor, nombre: &str) -> gtk::Window {
    let ventana = gtk::Window::builder()
        .css_classes(["burbuja"])
        .decorated(false)
        .resizable(false)
        .build();
    ventana.init_layer_shell();
    ventana.set_namespace(Some(nombre));
    ventana.set_layer(Layer::Overlay);
    ventana.set_monitor(Some(monitor));
    ventana.set_exclusive_zone(-1);
    ventana.set_keyboard_mode(KeyboardMode::None);
    ventana.set_anchor(Edge::Top, true);
    ventana.set_anchor(Edge::Left, true);
    ventana
}

fn situar(ventana: &gtk::Window, area: Rect, x: i32, y: i32) {
    ventana.set_margin(Edge::Left, x - area.x);
    ventana.set_margin(Edge::Top, y - area.y);
}

fn poner_estilo(pantalla: &gdk::Display, tema: &Tema, zona: Rect) {
    let lado = (zona.ancho.min(zona.alto) * 2 / 5).clamp(48, 180);
    let css = include_str!("estilo.css")
        .replace("@LADO@", &lado.to_string())
        .replace("@LETRA@", &(lado * 3 / 5).to_string())
        .replace("@FONDO@", &tema.fondo)
        .replace("@TEXTO@", &tema.texto)
        .replace("@BORDE@", &tema.borde)
        .replace("@ACENTO@", &tema.acento)
        .replace("@PELIGRO@", &tema.peligro);
    let proveedor = gtk::CssProvider::new();
    proveedor.load_from_string(&css);
    gtk::style_context_add_provider_for_display(
        pantalla,
        &proveedor,
        gtk::STYLE_PROVIDER_PRIORITY_USER,
    );
}

#[derive(Clone, Default, PartialEq, Eq)]
struct Vista {
    tiempo: String,
    corre: bool,
    pausada: bool,
    /// Se volvió atrás y falta seguir.
    atras: bool,
    al_principio: bool,
    dibujando: bool,
    por_confirmar: bool,
}

/// Los controles. Descartar va el último: al pedir confirmación crece hacia la
/// derecha y ningún otro botón se mueve bajo el ratón. Por lo mismo, al volver atrás solo
/// cambia lo que hay a la derecha de rehacer, que se pulsa varias veces.
struct Barra {
    ventana: gtk::Window,
    tiempo: gtk::Label,
    parar: gtk::Button,
    pausa: gtk::Button,
    rehacer: gtk::Button,
    destino: gtk::Label,
    cancelar: gtk::Button,
    reiniciar: gtk::Button,
    dibujar: gtk::Button,
    descartar: gtk::Button,
    confirmar: gtk::Label,
    vista: RefCell<Option<Vista>>,
}

impl Barra {
    fn nueva(monitor: &gdk::Monitor, area: Rect, zona: Rect) -> Self {
        let boton = |icono: &str, texto: &str| {
            let boton = gtk::Button::builder()
                .icon_name(icono)
                .focusable(false)
                .build();
            nombrar(&boton, texto);
            boton
        };
        let parar = boton("media-playback-stop-symbolic", "Parar");
        parar.add_css_class("parar");
        let pausa = boton("media-playback-pause-symbolic", "Pausar");
        let rehacer = boton("media-seek-backward-symbolic", "Rehacer los últimos 5 s");
        let destino = gtk::Label::builder()
            .css_classes(["destino"])
            .label("Seguirás desde 0:00")
            .visible(false)
            .build();
        let cancelar = gtk::Button::builder()
            .label("Cancelar")
            .css_classes(["cancelar"])
            .focusable(false)
            .visible(false)
            .build();
        let reiniciar = boton("view-refresh-symbolic", "Reiniciar");
        let dibujar = boton("document-edit-symbolic", "Dibujar");
        let descartar = boton("user-trash-symbolic", "Descartar");
        let confirmar = gtk::Label::new(Some("¿Descartar?"));
        let contenido = gtk::Box::builder()
            .spacing(6)
            .halign(gtk::Align::Center)
            .build();
        contenido.append(&gtk::Image::from_icon_name("user-trash-symbolic"));
        contenido.append(&confirmar);
        descartar.set_child(Some(&contenido));
        let tiempo = gtk::Label::builder()
            .css_classes(["tiempo"])
            .label("0:00")
            .width_chars(5)
            .xalign(0.0)
            .build();

        let caja = gtk::Box::builder()
            .css_classes(["barra"])
            .spacing(2)
            .build();
        caja.append(&parar);
        caja.append(&tiempo);
        for boton in [&pausa, &rehacer] {
            caja.append(boton);
        }
        caja.append(&destino);
        for boton in [&cancelar, &reiniciar, &dibujar, &descartar] {
            caja.append(boton);
        }
        let ventana = ventana_en(monitor, "openloom-controles");
        ventana.set_child(Some(&caja));

        descartar.add_css_class("confirmar");
        let por_confirmar = medir(&caja).ancho;
        descartar.remove_css_class("confirmar");
        confirmar.set_visible(false);
        let al_volver = |si: bool| {
            destino.set_visible(si);
            cancelar.set_visible(si);
            for boton in [&reiniciar, &dibujar, &descartar] {
                boton.set_visible(!si);
            }
        };
        al_volver(true);
        let ancho_maximo = medir(&caja).ancho.max(por_confirmar);
        al_volver(false);
        let normal = medir(&caja);
        // GTK no vuelve a medir por un cambio de clase: el alto compacto es el que fija el estilo.
        let compacta = Talla {
            alto: ALTO_COMPACTA,
            ..normal
        };
        let Sitio {
            lado,
            compacta,
            x,
            y,
        } = geometria::colocar_barra(zona, area, normal, compacta);
        let alto = if compacta {
            caja.add_css_class("compacta");
            ALTO_COMPACTA
        } else {
            normal.alto
        };
        let x = x.min(area.derecha() - ancho_maximo).max(area.x);
        situar(&ventana, area, x, y);

        let cabe_pista = match lado {
            Lado::Debajo => area.abajo() - (y + alto) >= ALTO_PISTA,
            Lado::Encima => y - area.y >= ALTO_PISTA,
            Lado::Costado | Lado::Dentro => false,
        };
        if cabe_pista {
            poner_pistas(
                &caja,
                lado,
                [&parar, &pausa, &rehacer, &reiniciar, &dibujar, &descartar],
            );
        }
        Barra {
            ventana,
            tiempo,
            parar,
            pausa,
            rehacer,
            destino,
            cancelar,
            reiniciar,
            dibujar,
            descartar,
            confirmar,
            vista: RefCell::new(None),
        }
    }

    fn mostrar(&self, vista: Vista) {
        let mut anterior = self.vista.borrow_mut();
        if anterior.as_ref() == Some(&vista) {
            return;
        }
        self.tiempo.set_label(&vista.tiempo);
        self.destino
            .set_label(&format!("Seguirás desde {}", vista.tiempo));
        let solo_tiempo = anterior.as_ref().is_some_and(|anterior| {
            Vista {
                tiempo: vista.tiempo.clone(),
                ..anterior.clone()
            } == vista
        });
        if !solo_tiempo {
            poner_clase(&self.tiempo, "quieto", !vista.corre);
            for boton in [&self.parar, &self.pausa, &self.reiniciar] {
                boton.set_sensitive(vista.corre || vista.pausada);
            }
            self.rehacer
                .set_sensitive((vista.corre || vista.pausada) && !vista.al_principio);
            nombrar(
                &self.rehacer,
                if vista.atras {
                    "Otros 5 s atrás"
                } else {
                    "Rehacer los últimos 5 s"
                },
            );
            self.destino.set_visible(vista.atras);
            self.cancelar.set_visible(vista.atras);
            for boton in [&self.reiniciar, &self.dibujar, &self.descartar] {
                boton.set_visible(!vista.atras);
            }
            let (icono, texto) = if vista.pausada {
                ("media-playback-start-symbolic", "Seguir")
            } else {
                ("media-playback-pause-symbolic", "Pausar")
            };
            self.pausa.set_icon_name(icono);
            nombrar(&self.pausa, texto);
            poner_clase(&self.dibujar, "activo", vista.dibujando);
            nombrar(
                &self.dibujar,
                if vista.dibujando {
                    "Dejar de dibujar (Esc)"
                } else {
                    "Dibujar"
                },
            );
            self.confirmar.set_visible(vista.por_confirmar);
            poner_clase(&self.descartar, "confirmar", vista.por_confirmar);
            nombrar(
                &self.descartar,
                if vista.por_confirmar {
                    "Pulsa otra vez para borrar la grabación"
                } else {
                    "Descartar"
                },
            );
        }
        *anterior = Some(vista);
    }
}

fn medir(caja: &gtk::Box) -> Talla {
    let (_, ancho, _, _) = caja.measure(gtk::Orientation::Horizontal, -1);
    let (_, alto, _, _) = caja.measure(gtk::Orientation::Vertical, -1);
    Talla { ancho, alto }
}

fn poner_clase(objeto: &impl IsA<gtk::Widget>, clase: &str, si: bool) {
    if si {
        objeto.add_css_class(clase);
    } else {
        objeto.remove_css_class(clase);
    }
}

/// El nombre del botón sirve para lectores de pantalla y para la pista al pasar el ratón.
fn nombrar(boton: &gtk::Button, texto: &str) {
    boton.set_widget_name(texto);
    boton.update_property(&[gtk::accessible::Property::Label(texto)]);
}

/// Pistas propias en vez de las de GTK: aquellas pueden abrirse encima de la zona y saldrían en
/// el video. Estas siempre van hacia el lado contrario.
fn poner_pistas(caja: &gtk::Box, lado: Lado, botones: [&gtk::Button; 6]) {
    let texto = gtk::Label::new(None);
    let pista = gtk::Popover::builder()
        .css_classes(["pista"])
        .autohide(false)
        .has_arrow(false)
        .can_target(false)
        .position(match lado {
            Lado::Debajo => gtk::PositionType::Bottom,
            _ => gtk::PositionType::Top,
        })
        .child(&texto)
        .build();
    pista.set_offset(
        0,
        match lado {
            Lado::Debajo => HUECO_PISTA,
            _ => -HUECO_PISTA,
        },
    );
    pista.set_parent(caja);
    let espera: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    let cancelar = {
        let espera = espera.clone();
        move || {
            if let Some(id) = espera.take() {
                id.remove();
            }
        }
    };
    for boton in botones {
        let raton = gtk::EventControllerMotion::new();
        raton.connect_enter(glib::clone!(
            #[strong]
            pista,
            #[strong]
            texto,
            #[strong]
            espera,
            #[strong]
            cancelar,
            #[strong]
            caja,
            #[strong]
            boton,
            move |_, _, _| {
                cancelar();
                let mostrar = glib::clone!(
                    #[strong]
                    pista,
                    #[strong]
                    texto,
                    #[strong]
                    espera,
                    #[strong]
                    caja,
                    #[strong]
                    boton,
                    move || {
                        espera.take();
                        let Some(marco) = boton.compute_bounds(&caja) else {
                            return;
                        };
                        texto.set_label(&boton.widget_name());
                        pista.set_pointing_to(Some(&gdk::Rectangle::new(
                            marco.x() as i32,
                            0,
                            marco.width() as i32,
                            caja.height(),
                        )));
                        pista.popup();
                    }
                );
                espera.replace(Some(glib::timeout_add_local_once(ESPERA_PISTA, mostrar)));
            }
        ));
        raton.connect_leave(glib::clone!(
            #[strong]
            pista,
            #[strong]
            cancelar,
            move |_| {
                cancelar();
                pista.popdown();
            }
        ));
        boton.add_controller(raton);
        boton.connect_name_notify(glib::clone!(
            #[strong]
            texto,
            #[strong]
            pista,
            move |boton| {
                let encima = boton.state_flags().contains(gtk::StateFlags::PRELIGHT);
                if pista.is_visible() && encima {
                    texto.set_label(&boton.widget_name());
                }
            }
        ));
    }
}
