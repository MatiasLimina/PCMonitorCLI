//! Vista Tablero: un panel por Componente, solo con sus datos principales.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::acomodo::{ALTO_DE_FILA, Acomodo, COLUMNAS, Direccion};
use crate::caracteres::Nivel;
use crate::chica;
use crate::colores::{CIEGO, FOSFORO_VIVO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO, familia};
use crate::fuente::{Papel, Sensor};
use crate::guardado::AcomodoGuardado;
use crate::lienzo::{Talla, aclarar_borde, acortar, ancho, cifras, pon, vigas};
use crate::marco::{self, ALTO_COMPLETO, ANCHO_COMPLETO, Ayuda, Marco, titulo};
use crate::menu::Menu;
use crate::principales::{Contexto, Eleccion, Principales, Renglon, con_articulo, primero_vivo};
use crate::tarjetas::{Tarjetas, nombre_corto};
use crate::ventilador::Rotor;

/// Cuántos cambios se pueden deshacer.
const DESHACER_HASTA: usize = 50;
/// Lo que ocupa como mucho el nombre de un Componente en un aviso.
const NOMBRE_EN_AVISO: u16 = 24;

/// El rótulo y la cifra mediana.
const ALTO_MEDIANO: u16 = 6;
/// Los renglones de aire de un panel angosto: antes de la cifra y a los lados de la regla.
const AIRE_DEL_ANGOSTO: u16 = 3;

/// Lo que cambia los paneles, que necesita la ventana completa.
enum Cambio {
    Mover { adelante: bool },
    Ensanchar { mas: bool },
    AbrirMenu,
    Quitar,
    Deshacer,
    VolverAlInicial,
}

impl Cambio {
    fn de(tecla: KeyEvent) -> Option<Self> {
        let alt = tecla.modifiers.contains(KeyModifiers::ALT);
        Some(match tecla.code {
            KeyCode::Char('<') => Self::Mover { adelante: false },
            KeyCode::Char('>') => Self::Mover { adelante: true },
            KeyCode::Left if alt => Self::Mover { adelante: false },
            KeyCode::Right if alt => Self::Mover { adelante: true },
            // En algunos teclados, el `+` va con Mayúsculas sobre el `=`.
            KeyCode::Char('+' | '=') => Self::Ensanchar { mas: true },
            KeyCode::Char('-' | '_') => Self::Ensanchar { mas: false },
            KeyCode::Char('n') => Self::AbrirMenu,
            KeyCode::Char('d') => Self::Quitar,
            KeyCode::Char('u') => Self::Deshacer,
            KeyCode::Char('R') => Self::VolverAlInicial,
            _ => return None,
        })
    }
}

pub struct Tablero {
    acomodo: Acomodo,
    /// Cómo estaba antes de cada cambio, del más viejo al más nuevo.
    anteriores: Vec<Acomodo>,
    /// Abierto, se queda con todas las teclas del tablero.
    menu: Option<Menu>,
    /// La tarjeta que va arriba en una ventana chica, si se la eligió ahí o En grande. Puede
    /// no tener panel. Si no hay, va la del panel enfocado.
    arriba: Option<usize>,
    /// Si la ventana del último dibujo tenía lugar para la disposición completa.
    completo: bool,
    /// El alto que hay para los paneles, sin el borde de abajo. En una ventana chica, el que
    /// habría en la completa más chica.
    alto: u16,
    /// Las columnas que hay para un aviso.
    ancho_del_aviso: u16,
    /// Si la ventana del último dibujo tenía menos de 80x24.
    minima: bool,
    /// Qué pasó con la última tecla, si nadie lo mostró todavía.
    aviso: Option<String>,
    /// Si el usuario cambió algo desde que se abrió la app.
    tocado: bool,
    /// Si el usuario cambió el Acomodo, ahora o antes de guardarlo. Si no, la próxima vez abre
    /// el inicial, con lo que haya entonces.
    acomodado: bool,
    /// Si hay un cambio que nadie guardó todavía.
    por_guardar: bool,
}

impl Default for Tablero {
    fn default() -> Self {
        Self {
            acomodo: Acomodo::default(),
            anteriores: Vec::new(),
            menu: None,
            arriba: None,
            completo: true,
            alto: u16::MAX,
            ancho_del_aviso: ANCHO_COMPLETO,
            minima: false,
            aviso: None,
            tocado: false,
            acomodado: false,
            por_guardar: false,
        }
    }
}

impl From<AcomodoGuardado> for Tablero {
    fn from(guardado: AcomodoGuardado) -> Self {
        if guardado.inicial {
            return Self::default();
        }
        Self {
            acomodo: guardado.into(),
            acomodado: true,
            ..Self::default()
        }
    }
}

impl Tablero {
    /// Ubica lo que faltaba del acomodo inicial o del guardado, si ya apareció.
    pub fn actualizar(&mut self, contexto: &Contexto) {
        let ubico_del_inicial = self.acomodo.completar(contexto, self.alto);
        // Lo que se guardó antes no lo tenía.
        self.por_guardar |= self.tocado && ubico_del_inicial;
    }

    /// Lo que hay que guardar, si algo cambió desde la última vez que se lo pidió.
    pub fn tomar_para_guardar(
        &mut self,
        tarjetas: &Tarjetas,
        nivel: Nivel,
    ) -> Option<AcomodoGuardado> {
        let cambio = std::mem::take(&mut self.por_guardar);
        cambio.then(|| {
            let mut guardado = self.acomodo.para_guardar(tarjetas, nivel);
            guardado.inicial = !self.acomodado;
            guardado
        })
    }

    /// Lo que hay que avisar de la última tecla. Lo entrega una sola vez.
    pub fn tomar_aviso(&mut self) -> Option<String> {
        self.aviso.take()
    }

    pub fn menu_abierto(&self) -> bool {
        self.menu.is_some()
    }

    fn avisar(&mut self, texto: impl Into<String>) {
        self.aviso = Some(texto.into());
    }

    /// Lo mismo, y cómo volver atrás.
    fn avisar_cambio(&mut self, texto: &str) {
        self.avisar(format!("{texto}. u deshace"));
    }

    /// Si hay alto para todos sus paneles.
    fn entra(&self, acomodo: &Acomodo) -> bool {
        acomodo.alto() <= self.alto
    }

    /// Si deja de entrar lo que entraba. Al correrse, los paneles con muchos fijados pueden
    /// quedar en filas distintas.
    fn se_pasa(&self, nuevo: &Acomodo) -> bool {
        !self.entra(nuevo) && nuevo.alto() > self.acomodo.alto()
    }

    /// Hay algo nuevo para guardar, del tablero o de lo que se guarda con él.
    pub fn anotar_cambio(&mut self) {
        self.tocado = true;
        self.por_guardar = true;
    }

    /// Pasa a `nuevo`, y se puede deshacer.
    fn aplicar(&mut self, nuevo: Acomodo) {
        self.anotar_cambio();
        self.acomodado = true;
        let anterior = std::mem::replace(&mut self.acomodo, nuevo);
        self.anteriores.push(anterior);
        if self.anteriores.len() > DESHACER_HASTA {
            self.anteriores.remove(0);
        }
    }

    pub fn tiene(&self, tarjeta: usize) -> bool {
        self.acomodo.tiene(tarjeta)
    }

    /// Lleva el foco al panel de esa tarjeta, si está. En una ventana chica va arriba, esté
    /// o no.
    pub fn enfocar(&mut self, tarjeta: usize) {
        self.acomodo.enfocar(tarjeta);
        self.arriba = (!self.completo).then_some(tarjeta);
    }

    /// La que va arriba en una ventana chica. `None` si no hay tarjetas.
    fn la_de_arriba(&self, tarjetas: &Tarjetas) -> Option<usize> {
        let enfocada = self.acomodo.enfocado().map(|panel| panel.tarjeta);
        let primera = (tarjetas.cantidad() > 0).then_some(0);
        self.arriba.or(enfocada).or(primera)
    }

    /// Lleva el foco al panel de esa tarjeta. Si no está, lo suma al final.
    fn traer(&mut self, tarjeta: usize, tarjetas: &Tarjetas) {
        if self.acomodo.enfocar(tarjeta) {
            return;
        }
        let nuevo = self.acomodo.con(tarjeta, tarjetas);
        if self.entra(&nuevo) {
            self.aplicar(nuevo);
            let nombre = nombre(tarjetas, tarjeta);
            self.avisar_cambio(&format!("{nombre} entró al tablero"));
        } else {
            self.avisar("No entra otro panel: agrandá la ventana");
        }
    }

    /// Si ese Sensor va en el panel de su Componente, esté o no en el tablero.
    pub fn en_su_panel(&self, principales: &Principales, sensor: &Sensor) -> bool {
        principales.es_principal(sensor) || self.acomodo.esta_fijado(&sensor.id)
    }

    /// Fija un Sensor en el panel de esa tarjeta, o lo suelta si ya estaba. Si el panel no
    /// está en el tablero, lo suma. Los datos principales no se sueltan.
    pub fn fijar(&mut self, tarjeta: usize, eleccion: Eleccion, contexto: &Contexto) {
        let id = eleccion.sensor.id.clone();
        let elegido = eleccion.clone();
        // Lo que se acorta es el nombre del Sensor, no qué pasó con él.
        let columnas = self.ancho_del_aviso;
        let decir = |que_paso: String| {
            let caben = columnas.saturating_sub(ancho(&que_paso) + 4);
            if caben == 0 {
                return que_paso.trim_start().into();
            }
            format!("\"{}\"{que_paso}", elegido.nombre_en(caben))
        };
        let panel = nombre(contexto.tarjetas, tarjeta);
        // En una ventana angosta, el nombre del Sensor dice más que el del panel.
        let angosta = columnas < marco::ANCHO_MINIMO;
        let (en_el_panel, del_panel) = if angosta {
            ("en su panel".to_string(), "de su panel".to_string())
        } else {
            (format!("en el panel {panel}"), format!("del panel {panel}"))
        };
        let principales = contexto.principales(tarjeta);
        let ya_estaba = self.en_su_panel(&principales, &eleccion.sensor);
        // En una ventana chica el panel se ve arriba, aunque no esté en el tablero.
        let con_panel = self.acomodo.tiene(tarjeta) || !self.completo;
        if con_panel && principales.es_principal(&eleccion.sensor) {
            self.avisar(decir(format!(" siempre está {en_el_panel}")));
            return;
        }
        if con_panel && ya_estaba {
            self.aplicar(self.acomodo.sin_fijado(&id));
            self.avisar(decir(format!(" salió {del_panel}")));
            return;
        }
        let mut nuevo = if con_panel {
            self.acomodo.clone()
        } else {
            self.acomodo.con_panel_de(tarjeta, contexto.tarjetas)
        };
        if !ya_estaba {
            nuevo = nuevo.con_fijado(tarjeta, eleccion);
        }
        // Si el panel no está, tiene que poder entrar después.
        if self.entra(&nuevo) && nuevo.alto_del_panel(tarjeta) <= self.alto {
            self.aplicar(nuevo);
            self.avisar(decir(match (con_panel, ya_estaba) {
                (true, _) => format!(" quedó {en_el_panel}"),
                (false, true) => format!(" ya estaba. {panel} entró al tablero"),
                (false, false) => format!(" fijado. {panel} entró al tablero"),
            }));
        } else if self.minima {
            self.avisar("No entran más en su panel");
        } else if con_panel {
            self.avisar("No hay alto para fijarlo: agrandá la ventana");
        } else {
            self.avisar("No entra otro panel: agrandá la ventana");
        }
    }

    /// Devuelve la tarjeta que hay que poner en grande, si la tecla lo pide.
    pub fn tecla(&mut self, tecla: KeyEvent, contexto: &Contexto) -> Option<usize> {
        let tarjetas = contexto.tarjetas;
        if self.completo {
            // Al achicarla va arriba el enfocado, aunque esta tecla lo cambie.
            self.arriba = None;
        }
        if self.menu.is_some() {
            self.tecla_del_menu(tecla.code, tarjetas);
            return None;
        }
        let enfocada = self.acomodo.enfocado().map(|panel| panel.tarjeta);
        if let Some(cambio) = Cambio::de(tecla) {
            if self.completo {
                self.cambiar(cambio, contexto);
            } else {
                let tamano = format!("{ANCHO_COMPLETO}x{ALTO_COMPLETO}");
                let largo = format!("Para acomodar paneles, la ventana necesita {tamano}");
                let entra = ancho(&largo) + 2 <= self.ancho_del_aviso;
                self.avisar(if entra {
                    largo
                } else {
                    format!("Se acomoda desde {tamano}")
                });
            }
            return None;
        }
        if !self.completo {
            return self.tecla_en_ventana_chica(tecla.code, tarjetas);
        }
        match tecla.code {
            KeyCode::Enter => return enfocada,
            KeyCode::Char(numero @ '1'..='9') => {
                let tarjeta = tarjetas.con_numero(numero)?;
                if enfocada == Some(tarjeta) {
                    return enfocada;
                }
                self.traer(tarjeta, tarjetas);
            }
            KeyCode::Tab => self.acomodo.rotar_foco(true),
            KeyCode::BackTab => self.acomodo.rotar_foco(false),
            KeyCode::Left => self.acomodo.mover_foco(Direccion::Izquierda),
            KeyCode::Right => self.acomodo.mover_foco(Direccion::Derecha),
            KeyCode::Up => self.acomodo.mover_foco(Direccion::Arriba),
            KeyCode::Down => self.acomodo.mover_foco(Direccion::Abajo),
            _ => {}
        }
        None
    }

    /// Lo mismo, cuando hay uno arriba y los demás en tiras.
    fn tecla_en_ventana_chica(&mut self, tecla: KeyCode, tarjetas: &Tarjetas) -> Option<usize> {
        let actual = self.la_de_arriba(tarjetas)?;
        let cantidad = tarjetas.cantidad();
        let elegida = match tecla {
            KeyCode::Enter => return Some(actual),
            KeyCode::Char(numero @ '1'..='9') => tarjetas.con_numero(numero)?,
            KeyCode::Tab | KeyCode::Down | KeyCode::Right => (actual + 1) % cantidad,
            KeyCode::BackTab | KeyCode::Up | KeyCode::Left => (actual + cantidad - 1) % cantidad,
            _ => return None,
        };
        if elegida == actual {
            // Solo pasa si se repite el número o si hay uno solo.
            return matches!(tecla, KeyCode::Char(_)).then_some(actual);
        }
        self.enfocar(elegida);
        None
    }

    fn tecla_del_menu(&mut self, tecla: KeyCode, tarjetas: &Tarjetas) {
        let Some(menu) = &mut self.menu else {
            return;
        };
        let elegida = match tecla {
            KeyCode::Up | KeyCode::Down => {
                menu.mover(tecla == KeyCode::Down, tarjetas.cantidad());
                return;
            }
            KeyCode::Esc | KeyCode::Char('n') => {
                self.menu = None;
                return;
            }
            KeyCode::Enter => Some(menu.elegida),
            KeyCode::Char(numero @ '1'..='9') => tarjetas.con_numero(numero),
            _ => None,
        };
        if let Some(tarjeta) = elegida {
            self.menu = None;
            self.traer(tarjeta, tarjetas);
        }
    }

    fn cambiar(&mut self, cambio: Cambio, contexto: &Contexto) {
        let tarjetas = contexto.tarjetas;
        match cambio {
            Cambio::AbrirMenu => {
                let cantidad = tarjetas.cantidad();
                let afuera = (0..cantidad).find(|t| !self.acomodo.tiene(*t));
                if cantidad > 0 {
                    let elegida = afuera.unwrap_or(0);
                    self.menu = Some(Menu { elegida });
                }
            }
            Cambio::Deshacer => self.deshacer(contexto),
            Cambio::VolverAlInicial => self.volver_al_inicial(contexto),
            Cambio::Mover { adelante } => self.mover(adelante, tarjetas),
            Cambio::Ensanchar { mas } => self.ensanchar(mas, tarjetas),
            Cambio::Quitar => self.quitar(tarjetas),
        }
    }

    fn mover(&mut self, adelante: bool, tarjetas: &Tarjetas) {
        let Some(panel) = self.acomodo.enfocado() else {
            return;
        };
        let nombre = nombre(tarjetas, panel.tarjeta);
        match self.acomodo.con_el_enfocado_movido(adelante) {
            None => {
                let punta = if adelante { "último" } else { "primero" };
                self.avisar(format!("{nombre} ya está {punta}"));
            }
            // Un panel ancho puede partir en dos la fila a la que llega.
            Some(nuevo) if !self.entra(&nuevo) => {
                self.avisar("No hay alto para moverlo ahí: agrandá la ventana");
            }
            Some(nuevo) => {
                let (lugar, total) = (nuevo.foco() + 1, nuevo.paneles().len());
                self.aplicar(nuevo);
                self.avisar_cambio(&format!("{nombre}: lugar {lugar} de {total}"));
            }
        }
    }

    fn ensanchar(&mut self, mas: bool, tarjetas: &Tarjetas) {
        let Some(panel) = self.acomodo.enfocado() else {
            return;
        };
        match self.acomodo.con_otro_ancho(mas) {
            None if mas => self.avisar("Ya ocupa todo el ancho"),
            None => self.avisar("Un tercio es el ancho mínimo"),
            Some(nuevo) if self.se_pasa(&nuevo) => {
                let que = if mas { "ensancharlo" } else { "angostarlo" };
                self.avisar(format!("No hay alto para {que}: agrandá la ventana"));
            }
            Some(nuevo) => {
                let ancho = nuevo.enfocado().map_or(0, |panel| panel.columnas);
                self.aplicar(nuevo);
                let nombre = nombre(tarjetas, panel.tarjeta);
                let ancho = decir_ancho(ancho);
                self.avisar_cambio(&format!("{nombre} ocupa {ancho}"));
            }
        }
    }

    fn quitar(&mut self, tarjetas: &Tarjetas) {
        if let Some(panel) = self.acomodo.enfocado() {
            let nuevo = self.acomodo.sin_el_enfocado();
            if self.se_pasa(&nuevo) {
                self.avisar("No hay alto para reacomodar los demás: agrandá la ventana");
                return;
            }
            self.aplicar(nuevo);
            let nombre = nombre(tarjetas, panel.tarjeta);
            self.avisar_cambio(&format!("{nombre} salió del tablero"));
        }
    }

    fn volver_al_inicial(&mut self, contexto: &Contexto) {
        let mut inicial = Acomodo::default();
        inicial.completar(contexto, self.alto);
        if inicial.se_ve_como(&self.acomodo) && !self.acomodo.espera_algo() {
            self.avisar("El tablero ya está en el acomodo inicial");
        } else {
            self.aplicar(inicial);
            self.avisar_cambio("Acomodo inicial");
        }
    }

    fn deshacer(&mut self, contexto: &Contexto) {
        let Some(mut anterior) = self.anteriores.last().cloned() else {
            self.avisar("No queda nada por deshacer");
            return;
        };
        // Puede haber aparecido un Componente que entonces faltaba.
        anterior.completar(contexto, self.alto);
        if !self.entra(&anterior) {
            self.avisar("No hay alto para deshacerlo: agrandá la ventana");
            return;
        }
        self.anteriores.pop();
        self.acomodo = anterior;
        self.anotar_cambio();
        self.avisar("Último cambio deshecho");
    }

    /// Se fija cuánto lugar hay para los paneles. Hace falta también desde las otras vistas,
    /// que pueden fijar un Sensor. `marco` es el de la ventana completa.
    pub fn medir(&mut self, ventana: Rect, marco: &Marco) {
        self.completo = marco::es_completa(ventana);
        self.minima = !marco::entra_todo(ventana);
        self.ancho_del_aviso = ANCHO_COMPLETO;
        if !self.completo {
            self.menu = None;
            self.ancho_del_aviso = ventana.width.min(marco::ANCHO_MINIMO);
        }
        // Una fila sola va siempre, aunque quede corta.
        self.alto = marco.zona.height.saturating_sub(1).max(ALTO_DE_FILA);
    }

    pub fn dibujar(&self, frame: &mut Frame, area: Rect, contexto: Contexto, rotor: &mut Rotor) {
        let tarjetas = contexto.tarjetas;
        let marco = Marco::new(frame.area(), area, tarjetas);
        let buffer = frame.buffer_mut();
        let zona = marco.zona;
        if !marco.completo {
            let arriba = self.la_de_arriba(tarjetas).map(|tarjeta| {
                let interior = Interior {
                    enfocado: true,
                    principales: contexto.principales(tarjeta),
                    fijados: self.acomodo.fijados_en(tarjeta).collect(),
                };
                (tarjeta, interior)
            });
            chica::dibujar(buffer, zona, arriba, contexto, rotor);
            marco.barra(buffer, chica::ayudas(tarjetas.cantidad()));
            return;
        }
        marco.barra(buffer, self.ayudas(tarjetas.cantidad()));
        if let Some(pie) = marco.pie {
            tarjetas.dibujar(
                buffer,
                pie,
                self.acomodo.enfocado().map(|p| p.tarjeta),
                |tarjeta| {
                    if self.acomodo.tiene(tarjeta) {
                        vec!["en el tablero".into()]
                    } else {
                        vec!["fuera del tablero".into(), "fuera".into()]
                    }
                },
                &contexto,
            );
        }
        self.dibujar_paneles(buffer, zona, contexto, rotor);
        if let Some(menu) = &self.menu {
            menu.dibujar(buffer, zona, tarjetas, |t| self.acomodo.tiene(t));
        }
    }

    fn dibujar_paneles(
        &self,
        buffer: &mut Buffer,
        zona: Rect,
        contexto: Contexto,
        rotor: &mut Rotor,
    ) {
        let entran = self.entra(&self.acomodo);
        if !marco::se_distingue(zona) || !entran {
            let aviso = if !entran {
                "Falta lugar: agrandá la ventana, o quitá un panel con d"
            } else {
                "Falta lugar: agrandá la ventana"
            };
            pon(buffer, zona.x, zona.y, aviso, Style::new().fg(TINTA_FRIA));
            return;
        }

        let (lugares, libre) = self.ubicar(zona);
        let bordes: Vec<_> = std::iter::once(zona).chain(lugares.clone()).collect();
        vigas(buffer, &bordes);
        let foco = self.acomodo.foco();
        if let Some(lugar) = lugares.get(foco) {
            aclarar_borde(buffer, *lugar, TINTA_APOYO);
        }
        for (i, (panel, lugar)) in self.acomodo.paneles().iter().zip(&lugares).enumerate() {
            let interior = Interior {
                enfocado: i == foco,
                principales: contexto.principales(panel.tarjeta),
                fijados: self.acomodo.fijados_en(panel.tarjeta).collect(),
            };
            let tarjeta = interior.principales.tarjeta;
            let texto = format!("{} {}", panel.tarjeta + 1, tarjeta.nombre);
            let clase = tarjeta.clase.nombre();
            titulo(buffer, *lugar, &texto, &[clase], interior.enfocado);
            interior.dibujar(buffer, *lugar, rotor);
        }
        if let Some(libre) = libre {
            self.espacio_libre(buffer, libre, contexto.tarjetas.cantidad());
        }
    }

    /// El rectángulo de cada panel y el hueco más grande que queda. Los vecinos comparten
    /// el borde.
    fn ubicar(&self, zona: Rect) -> (Vec<Rect>, Option<Rect>) {
        let filas = self.acomodo.filas();
        let columna = |n: u16| zona.x + redondear(n * (zona.width - 1), COLUMNAS);
        let altos = self.acomodo.altos();
        let alto = zona.height - 1;
        let sobra = alto.saturating_sub(altos.iter().sum());
        // Dónde empieza cada fila: lo que sobra se reparte. Una sola no estira sus paneles
        // hasta abajo si no hace falta.
        let fila = |n: u16| {
            let hasta = match altos.as_slice() {
                [] => 0,
                [unica] => n * redondear(alto * 3, 5).max(*unica),
                _ => altos[..n.into()].iter().sum::<u16>() + redondear(n * sobra, filas),
            };
            zona.y + hasta.min(alto)
        };
        let tramo = |f: u16, desde: u16, hasta: u16| {
            let (x, y) = (columna(desde), fila(f));
            Rect::new(x, y, columna(hasta) - x + 1, fila(f + 1) - y + 1)
        };
        let reparto = self.acomodo.lugares();
        let lugares = reparto.iter().map(|l| tramo(l.fila, l.desde, l.hasta));

        let mut huecos = vec![Rect {
            y: fila(filas),
            height: zona.bottom() - fila(filas),
            ..zona
        }];
        for f in 0..filas {
            let de_la_fila = reparto.iter().filter(|lugar| lugar.fila == f);
            let ocupadas = de_la_fila.map(|lugar| lugar.hasta).max().unwrap_or(0);
            if ocupadas < COLUMNAS {
                huecos.push(tramo(f, ocupadas, COLUMNAS));
            }
        }
        let libre = huecos.into_iter().max_by_key(|hueco| hueco.area());
        (lugares.collect(), libre)
    }

    /// Un cartel en el hueco, que dice con qué teclas se llena.
    fn espacio_libre(&self, buffer: &mut Buffer, hueco: Rect, tarjetas: usize) {
        if hueco.height < 5 {
            return;
        }
        let vacio = self.acomodo.paneles().is_empty();
        let titulo = if vacio {
            "El tablero está vacío"
        } else {
            "Espacio libre"
        };
        let entra = |texto: &String| ancho(texto) + 2 <= hueco.width;
        let ayuda = self.como_llenarlo(tarjetas).into_iter().find(entra);
        let inicial = (vacio && tarjetas > 0).then(|| "R vuelve al acomodo inicial".to_string());
        let renglones = [
            (Some(titulo.to_string()), TINTA_APOYO),
            (ayuda, CIEGO),
            (inicial, CIEGO),
        ];
        let y = hueco.y + hueco.height / 2 - 1;
        for ((texto, color), y) in renglones.iter().zip(y..) {
            if let Some(texto) = texto.as_ref().filter(|texto| entra(texto)) {
                let x = hueco.x + (hueco.width - ancho(texto)) / 2;
                pon(buffer, x, y, texto, Style::new().fg(*color));
            }
        }
    }

    /// De lo más completo a lo más corto.
    fn como_llenarlo(&self, cantidad: usize) -> Vec<String> {
        let afuera: Vec<_> = (0..cantidad).filter(|t| !self.acomodo.tiene(*t)).collect();
        let mut ayudas = Vec::new();
        // Desde la décima no tienen tecla.
        let con_tecla = afuera.iter().filter(|t| **t < 9);
        let mut teclas: Vec<_> = con_tecla.map(|t| (t + 1).to_string()).collect();
        if let Some(ultima) = teclas.pop() {
            let otras = teclas.join(", ");
            let teclas = if otras.is_empty() {
                ultima
            } else {
                format!("{otras} o {ultima}")
            };
            ayudas.push(format!("{teclas} trae un Componente"));
        }
        if !afuera.is_empty() {
            ayudas.push("n suma un Componente".into());
            ayudas.push("n suma otro".into());
        } else if cantidad > 0 {
            ayudas.push("+ ensancha el panel elegido".into());
        }
        ayudas
    }

    /// Las teclas que ahora hacen algo.
    fn ayudas(&self, tarjetas: usize) -> Vec<Ayuda> {
        let numeros = marco::numeros(tarjetas);
        let hay_tarjetas = tarjetas > 0;
        let paneles = self.acomodo.paneles().len();
        let (hay, varios) = (paneles > 0, paneles > 1);
        // Si va, la tecla, qué hace y qué tan prescindible es.
        let todas: &[(bool, &str, &'static str, u8)] = if self.menu.is_some() {
            &[
                (true, "↑↓", "elegir", 0),
                (true, &numeros, "sumar directo", 1),
                (true, "Enter", "sumar", 0),
                (true, "Esc", "cerrar", 0),
            ]
        } else {
            &[
                (hay_tarjetas, &numeros, "traer", 0),
                (varios, "Tab", "panel", 0),
                (hay, "Enter", "agrandar", 0),
                (varios, "< >", "mover", 0),
                (hay, "+ -", "ancho", 0),
                (hay_tarjetas, "n", "sumar", 0),
                (hay, "d", "quitar", 0),
                (true, "u", "deshacer", 3),
                (true, "R", "inicial", 4),
                (true, "/", "Sensores", 0),
                (true, "r", "Mín/Máx", 2),
                (true, "g", "caracteres", 5),
                (true, "q", "salir", 1),
                marco::AYUDA,
            ]
        };
        marco::ayudas(todas)
    }
}

/// El nombre de un Componente para un aviso.
fn nombre(tarjetas: &Tarjetas, tarjeta: usize) -> String {
    nombre_corto(&tarjetas.tarjeta(tarjeta).nombre, NOMBRE_EN_AVISO)
}

fn decir_ancho(columnas: u16) -> &'static str {
    match columnas {
        4 => "un tercio",
        6 => "la mitad",
        8 => "dos tercios",
        _ => "todo el ancho",
    }
}

/// `a / b` al entero más cercano.
fn redondear(a: u16, b: u16) -> u16 {
    (a + b / 2) / b
}

/// El dato que va en la cifra de un panel.
struct Cifra<'a> {
    renglon: Renglon<'a>,
    /// El dato principal que tendría que ir ahí, si es otro.
    falta: Option<Papel>,
    sensor: &'a Sensor,
    lectura: f64,
}

/// Un panel por dentro, con lo que hace falta para dibujarlo.
pub struct Interior<'a> {
    enfocado: bool,
    pub principales: Principales<'a>,
    fijados: Vec<&'a Eleccion>,
}

impl<'a> Interior<'a> {
    /// Un renglón por dato principal y, después, por fijado.
    fn renglones(&self) -> Vec<Renglon<'a>> {
        let principales = &self.principales;
        let datos = principales.datos().into_iter();
        let datos = datos.map(|dato| {
            let rotulo = dato.rotulo(principales.tarjeta.clase);
            dato.renglon(principales, rotulo)
        });
        // En la placa, un fijado puede pasar a principal si se va el que lo era.
        let fijados = self.fijados.iter();
        let fijados = fijados.filter(|fijado| !principales.es_principal(&fijado.sensor));
        let fijados = fijados.map(|fijado| Renglon {
            rotulo: fijado.nombre(),
            sensor: principales.sensor(&fijado.sensor.id),
            motivo: principales.motivo_de(&fijado.sensor),
        });
        datos.chain(fijados).collect()
    }

    /// El diseño depende del tamaño, nunca del foco: al enfocar cambia solo la luz.
    fn dibujar(&self, buffer: &mut Buffer, lugar: Rect, rotor: &mut Rotor) {
        let area = Self::adentro(lugar);
        let Some((cifra, mut renglones)) = self.separar_la_cifra() else {
            self.sin_cifra(buffer, area);
            return;
        };
        let Cifra {
            sensor, lectura, ..
        } = cifra;
        let aire = u16::from(area.height >= 14);
        let reservado = |talla: Talla| self.principales.ancho_reservado(sensor, lectura, talla) + 8;
        let filas = renglones.len() as u16;
        // Hasta la regla inclusive.
        let alto_mediano = aire + 1 + Talla::MEDIANA.alto() + aire + 1;
        let alto_chico = aire + 1 + Talla::CHICA.alto() + 1;
        let (talla, alto) =
            if reservado(Talla::MEDIANA) <= area.width && alto_mediano + filas < area.height {
                (Talla::MEDIANA, alto_mediano)
            } else if reservado(Talla::CHICA) <= area.width && alto_chico + filas <= area.height {
                (Talla::CHICA, alto_chico)
            } else {
                renglones.insert(0, cifra.renglon);
                self.filas(buffer, area, &renglones, Some(sensor));
                return;
            };

        self.bloque(
            buffer,
            Rect {
                y: area.y + aire,
                ..area
            },
            &cifra,
            talla,
            rotor,
        );
        self.regla(
            buffer,
            Rect {
                y: area.y + alto - 1,
                height: 1,
                ..area
            },
            &cifra,
        );
        // Un renglón de aire, si sobra.
        let desde = alto + u16::from(alto + 1 + filas <= area.height);
        let resto = Rect {
            y: area.y + desde,
            height: area.height - desde,
            ..area
        };
        self.filas(buffer, resto, &renglones, None);
    }

    /// Lo que va en la cifra y las demás filas. `None` si no hay ninguna Lectura.
    fn separar_la_cifra(&self) -> Option<(Cifra<'a>, Vec<Renglon<'a>>)> {
        let datos = self.principales.datos();
        let (lugar, sensor, lectura) = primero_vivo(&datos)?;
        let mut renglones = self.renglones();
        let cifra = Cifra {
            renglon: renglones.remove(lugar),
            falta: (lugar > 0).then(|| datos[0].papel),
            sensor,
            lectura,
        };
        Some((cifra, renglones))
    }

    /// Solo filas, cuando no hay nada para la cifra.
    fn sin_cifra(&self, buffer: &mut Buffer, mut area: Rect) {
        let renglones = self.renglones();
        let ausente = !self.principales.tarjeta.presente;
        // Sin alto para el aviso, igual lo dice cada fila.
        if ausente && area.height > renglones.len() as u16 + 1 {
            let aviso = acortar("Este Componente no está", area.width);
            pon(buffer, area.x, area.y, &aviso, Style::new().fg(TINTA_MANDO));
            area.y += 2;
            area.height -= 2;
        }
        self.filas_o_cuantas_faltan(buffer, area, &renglones, None);
    }

    /// El alto en el que un panel angosto muestra todo, con aire y los bordes.
    pub fn alto_angosto(&self) -> u16 {
        let filas = self.renglones().len().saturating_sub(1) as u16;
        2 + ALTO_MEDIANO + 1 + AIRE_DEL_ANGOSTO + filas
    }

    /// Para un panel angosto: la cifra, la regla y las filas, una debajo de la otra. Si falta
    /// alto, primero se va la regla y después las filas. `lugar` incluye los bordes.
    pub fn dibujar_angosto(&self, buffer: &mut Buffer, lugar: Rect, rotor: &mut Rotor) {
        let mut area = Self::adentro(lugar);
        let Some((cifra, renglones)) = self.separar_la_cifra() else {
            self.sin_cifra(buffer, area);
            return;
        };
        let filas = renglones.len() as u16;
        let entra = |talla: Talla, abajo: u16| {
            let principales = &self.principales;
            principales.ancho_reservado(cifra.sensor, cifra.lectura, talla) + 8 <= area.width
                && talla.alto() + 1 + abajo <= area.height
        };
        let talla = if entra(Talla::MEDIANA, filas + 1) {
            Talla::MEDIANA
        } else if entra(Talla::CHICA, 0) {
            Talla::CHICA
        } else {
            let mut todas = vec![cifra.renglon];
            todas.extend(renglones);
            self.filas_o_cuantas_faltan(buffer, area, &todas, Some(cifra.sensor));
            return;
        };
        // El rótulo va arriba de la cifra.
        let alto = talla.alto() + 1;
        let sobra = (area.height - alto).checked_sub(filas + 1);
        let aire = sobra.unwrap_or(0).min(AIRE_DEL_ANGOSTO);
        let bajar = |area: &mut Rect, cuanto: u16| {
            area.y += cuanto;
            area.height -= cuanto;
        };
        bajar(&mut area, u16::from(aire == AIRE_DEL_ANGOSTO));
        self.bloque(buffer, area, &cifra, talla, rotor);
        bajar(&mut area, alto);
        if sobra.is_some() {
            bajar(&mut area, u16::from(aire >= 2));
            self.regla(buffer, Rect { height: 1, ..area }, &cifra);
            bajar(&mut area, 1 + u16::from(aire >= 1));
        }
        if area.height > 0 {
            self.filas_o_cuantas_faltan(buffer, area, &renglones, None);
        } else if filas > 0 {
            let viga = Rect {
                y: lugar.bottom() - 1,
                height: 1,
                ..lugar
            };
            marco::titulo_simple(buffer, viga, &format!("{filas} más: Enter"));
        }
    }

    /// Un panel sin los bordes ni el margen.
    fn adentro(lugar: Rect) -> Rect {
        let margen = if lugar.width >= 46 { 2 } else { 1 };
        Rect {
            x: lugar.x + 1 + margen,
            y: lugar.y + 1,
            width: lugar.width.saturating_sub(2 + 2 * margen),
            height: lugar.height.saturating_sub(2),
        }
    }

    /// Para un panel ancho y bajo: la cifra a la izquierda, las filas a la derecha y la
    /// regla abajo, de lado a lado. `area` no incluye los bordes.
    pub fn dibujar_apaisado(&self, buffer: &mut Buffer, area: Rect, rotor: &mut Rotor) {
        let Some((cifra, renglones)) = self.separar_la_cifra() else {
            self.sin_cifra(buffer, area);
            return;
        };
        let columna = redondear(area.width * 21, 50).max(36);
        let reservado = |talla| {
            let principales = &self.principales;
            principales.ancho_reservado(cifra.sensor, cifra.lectura, talla) + 8
        };
        let talla = if area.height >= 7 && reservado(Talla::MEDIANA) <= columna {
            Talla::MEDIANA
        } else if area.height >= 4 && reservado(Talla::CHICA) <= columna {
            Talla::CHICA
        } else {
            let mut todas = vec![cifra.renglon];
            todas.extend(renglones);
            self.filas_o_cuantas_faltan(buffer, area, &todas, Some(cifra.sensor));
            return;
        };
        let y = area.y + u16::from(area.height >= 9);
        let izquierda = Rect {
            y,
            width: columna - 2,
            ..area
        };
        self.bloque(buffer, izquierda, &cifra, talla, rotor);
        // El rótulo va arriba de la cifra.
        let alto = talla.alto() + 1;
        let regla = Rect {
            y: y + alto + u16::from(area.height >= 8),
            height: 1,
            ..area
        };
        if regla.y < area.bottom() {
            self.regla(buffer, regla, &cifra);
        }
        let sube = renglones.len() >= usize::from(talla.alto());
        let derecha = Rect {
            x: area.x + columna,
            y: y + u16::from(!sube),
            width: area.width - columna,
            height: alto - u16::from(!sube),
        };
        self.filas_o_cuantas_faltan(buffer, derecha, &renglones, None);
    }

    /// Las que entran. Si no son todas, la última dice cuántas faltan y con qué tecla se
    /// llega a ellas.
    fn filas_o_cuantas_faltan(
        &self,
        buffer: &mut Buffer,
        area: Rect,
        renglones: &[Renglon],
        encendido: Option<&Sensor>,
    ) {
        let alto = usize::from(area.height);
        if renglones.len() <= alto || alto == 0 {
            self.filas(buffer, area, renglones, encendido);
            return;
        }
        let (visibles, faltan) = renglones.split_at(alto - 1);
        self.filas(buffer, area, visibles, encendido);
        let texto = format!("{} más: Enter", faltan.len());
        let ciego = Style::new().fg(CIEGO);
        pon(buffer, area.x, area.bottom() - 1, &texto, ciego);
    }

    /// El rótulo, la cifra, la unidad y el cambio. Si sobra lugar, el enfocado muestra su
    /// ventilador.
    fn bloque(
        &self,
        buffer: &mut Buffer,
        area: Rect,
        cifra: &Cifra,
        talla: Talla,
        rotor: &mut Rotor,
    ) {
        let y = area.y;
        let Cifra {
            sensor, lectura, ..
        } = *cifra;
        let mut rotulo = cifra.renglon.rotulo.clone();
        if let Some(falta) = cifra.falta {
            let completo = format!("{rotulo}, falta {}", con_articulo(falta));
            // Si no entra, igual lo dice la fila del que falta.
            if ancho(&completo) <= area.width {
                rotulo = completo;
            }
        }
        let tinta = if self.enfocado {
            TINTA_FRIA
        } else {
            TINTA_APOYO
        };
        let rotulo = acortar(&rotulo, area.width);
        pon(buffer, area.x, y, &rotulo, Style::new().fg(tinta));
        let tonos = familia(sensor.tipo);
        let color = if self.enfocado {
            FOSFORO_VIVO
        } else {
            tonos.apagado
        };
        let numero = sensor.tipo.numero(lectura);
        let x = cifras(
            buffer,
            area.x,
            y + 1,
            &numero,
            talla,
            color,
            self.principales.nivel,
        ) + 1;
        let abajo = y + talla.alto();
        let apoyo = Style::new().fg(TINTA_APOYO);
        pon(buffer, x, abajo - 1, sensor.tipo.unidad(), apoyo);
        let cambio = self.principales.acumulado.cambio(sensor);
        let texto = match &cambio {
            Some((marca, cuanto)) if x + 2 + ancho(cuanto) <= area.right() => {
                format!("{marca} {cuanto}")
            }
            Some((marca, _)) => (*marca).into(),
            None => String::new(),
        };
        pon(buffer, x, abajo, &texto, apoyo.bold());
        let ocupado = x + ancho(&texto).max(ancho(sensor.tipo.unidad()));
        let ocupado = ocupado.max(area.x + ancho(&rotulo));
        // Al lado de la cifra mediana, y sin pisar la regla.
        let diametro = 2 * (talla.alto() + 1);
        if self.enfocado
            && talla.alto() == Talla::MEDIANA.alto()
            && ocupado + 2 + diametro <= area.right()
            && let Some(medido) = self.principales.ventilador()
        {
            let x = area.right() - diametro;
            rotor.dibujar(buffer, (x, y), diametro, medido, self.principales.nivel);
        }
    }

    /// La de la cifra, con su Mín y su Máx.
    fn regla(&self, buffer: &mut Buffer, area: Rect, cifra: &Cifra) {
        let Cifra {
            sensor, lectura, ..
        } = *cifra;
        let color = if self.enfocado {
            FOSFORO_VIVO
        } else {
            familia(sensor.tipo).vivo
        };
        self.principales
            .regla_larga(buffer, area, sensor, Some(lectura), color);
    }

    /// Una fila por renglón. `encendido` es el Sensor que ocupa el lugar de la cifra
    /// cuando no hay espacio para dibujarla.
    fn filas(
        &self,
        buffer: &mut Buffer,
        area: Rect,
        renglones: &[Renglon],
        encendido: Option<&Sensor>,
    ) {
        let rotulos = renglones.iter().map(|r| ancho(&r.rotulo));
        let columna = rotulos.max().unwrap_or(0) + 1;
        for (renglon, y) in renglones.iter().zip(area.y..area.bottom()) {
            let lugar = Rect {
                y,
                height: 1,
                ..area
            };
            let es_la_cifra =
                encendido.is_some_and(|s| Some(&s.id) == renglon.sensor.map(|s| &s.id));
            let color = match renglon.sensor {
                _ if es_la_cifra && self.enfocado => FOSFORO_VIVO,
                Some(sensor) => familia(sensor.tipo).vivo,
                None => CIEGO,
            };
            self.principales
                .fila(buffer, lugar, renglon, columna, color);
        }
    }
}
