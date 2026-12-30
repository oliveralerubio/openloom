use gtk::glib;
use gtk::subclass::prelude::*;

type Pintor = Box<dyn Fn(&gtk::Snapshot)>;

mod interno {
    use super::*;
    use std::cell::OnceCell;

    #[derive(Default)]
    pub struct Lienzo {
        pub pintor: OnceCell<Pintor>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Lienzo {
        const NAME: &'static str = "BurbujaLienzo";
        type Type = super::Lienzo;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Lienzo {}

    impl WidgetImpl for Lienzo {
        fn snapshot(&self, instantanea: &gtk::Snapshot) {
            if let Some(pintor) = self.pintor.get() {
                pintor(instantanea);
            }
        }
    }
}

glib::wrapper! {
    /// Capa que se pinta con una función. GTK guarda el resultado de cada una por separado, así
    /// que un cuadro nuevo de la cámara no repinta los trazos.
    pub struct Lienzo(ObjectSubclass<interno::Lienzo>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Lienzo {
    pub fn nuevo(pintor: impl Fn(&gtk::Snapshot) + 'static) -> Self {
        let lienzo: Self = glib::Object::new();
        let _ = lienzo.imp().pintor.set(Box::new(pintor));
        lienzo
    }
}
