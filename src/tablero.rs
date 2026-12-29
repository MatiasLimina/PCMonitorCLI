//! Vista Tablero: un panel por Componente, solo con sus datos principales.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::acomodo::{ALTO_DE_FILA, Acomodo, COLUMNAS, Direccion};
use crate::colores::{CIEGO, FOSFORO_VIVO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO, familia};
use crate::fuente::Sensor;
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

/// Lo que cambia los paneles, que necesita la disposición completa.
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
    /// Si la ventana del último dibujo tenía lugar para la disposición completa.
    completo: bool,
    /// El alto que había en ella para los paneles, sin el borde de abajo.
    alto: u16,
    /// Qué pasó con la última tecla, si nadie lo mostró todavía.
    aviso: Option<String>,
    /// Si el usuario cambió algo desde que se abrió la app.
    tocado: bool,
    /// Si hay un cambio que nadie guardó todavía.
    por_guardar: bool,
}

impl Default for Tablero {
    fn default() -> Self {
        Self {
            acomodo: Acomodo::default(),
            anteriores: Vec::new(),
            menu: None,
            completo: true,
            alto: u16::MAX,
            aviso: None,
            tocado: false,
            por_guardar: false,
        }
    }
}

impl From<AcomodoGuardado> for Tablero {
    fn from(guardado: AcomodoGuardado) -> Self {
        Self {
            acomodo: guardado.into(),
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

    /// El acomodo, si cambió desde la última vez que se lo pidió.
    pub fn tomar_para_guardar(&mut self, tarjetas: &Tarjetas) -> Option<AcomodoGuardado> {
        let cambio = std::mem::take(&mut self.por_guardar);
        cambio.then(|| self.acomodo.para_guardar(tarjetas))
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

    /// Lo mismo, y cómo volver atrás si la ventana lo permite.
    fn avisar_cambio(&mut self, texto: &str) {
        let deshacer = if self.completo { ". u deshace" } else { "" };
        self.avisar(format!("{texto}{deshacer}"));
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

    fn anotar_cambio(&mut self) {
        self.tocado = true;
        self.por_guardar = true;
    }

    /// Pasa a `nuevo`, y se puede deshacer.
    fn aplicar(&mut self, nuevo: Acomodo) {
        self.anotar_cambio();
        let anterior = std::mem::replace(&mut self.acomodo, nuevo);
        self.anteriores.push(anterior);
        if self.anteriores.len() > DESHACER_HASTA {
            self.anteriores.remove(0);
        }
    }

    pub fn tiene(&self, tarjeta: usize) -> bool {
        self.acomodo.tiene(tarjeta)
    }

    /// Lleva el foco al panel de esa tarjeta, si está.
    pub fn enfocar(&mut self, tarjeta: usize) {
        self.acomodo.enfocar(tarjeta);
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
        let sensor = eleccion.nombre();
        let panel = nombre(contexto.tarjetas, tarjeta);
        let principales = contexto.principales(tarjeta);
        let ya_estaba = self.en_su_panel(&principales, &eleccion.sensor);
        let con_panel = self.acomodo.tiene(tarjeta);
        if con_panel && principales.es_principal(&eleccion.sensor) {
            self.avisar(format!("\"{sensor}\" siempre está en el panel {panel}"));
            return;
        }
        if con_panel && ya_estaba {
            self.aplicar(self.acomodo.sin_fijado(&id));
            self.avisar(format!("\"{sensor}\" salió del panel {panel}"));
            return;
        }
        let mut nuevo = self.acomodo.con_panel_de(tarjeta, contexto.tarjetas);
        if !ya_estaba {
            nuevo = nuevo.con_fijado(tarjeta, eleccion);
        }
        if self.entra(&nuevo) {
            self.aplicar(nuevo);
            self.avisar(match (con_panel, ya_estaba) {
                (true, _) => format!("\"{sensor}\" quedó en el panel {panel}"),
                (false, true) => format!("\"{sensor}\" ya estaba. {panel} entró al tablero"),
                (false, false) => format!("\"{sensor}\" fijado. {panel} entró al tablero"),
            });
        } else if con_panel {
            self.avisar("No hay alto para fijarlo: agrandá la ventana");
        } else {
            self.avisar("No entra otro panel: agrandá la ventana");
        }
    }

    /// Devuelve la tarjeta que hay que poner en grande, si la tecla lo pide.
    pub fn tecla(&mut self, tecla: KeyEvent, contexto: &Contexto) -> Option<usize> {
        let tarjetas = contexto.tarjetas;
        if self.menu.is_some() {
            self.tecla_del_menu(tecla.code, tarjetas);
            return None;
        }
        let enfocada = self.acomodo.enfocado().map(|panel| panel.tarjeta);
        if let Some(cambio) = Cambio::de(tecla) {
            if self.completo {
                self.cambiar(cambio, contexto);
            } else {
                self.avisar(format!(
                    "Para acomodar paneles, la ventana necesita {ANCHO_COMPLETO}x{ALTO_COMPLETO}"
                ));
            }
            return None;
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
    /// que pueden fijar un Sensor.
    pub fn medir(&mut self, marco: &Marco) {
        self.completo = marco.completo;
        if !self.completo {
            self.menu = None;
        }
        // Una fila sola va siempre, aunque quede corta.
        self.alto = marco.zona.height.saturating_sub(1).max(ALTO_DE_FILA);
    }

    pub fn dibujar(&self, frame: &mut Frame, area: Rect, contexto: Contexto, rotor: &mut Rotor) {
        let tarjetas = contexto.tarjetas;
        let marco = Marco::new(frame.area(), area, tarjetas);
        let buffer = frame.buffer_mut();
        marco.barra(buffer, self.ayudas(tarjetas.cantidad()));
        let zona = marco.zona;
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
                contexto.instantanea,
                contexto.acumulado,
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
            let aviso = if self.completo && !entran {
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
                [unica] if self.completo => n * redondear(alto * 3, 5).max(*unica),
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
        let inicial = (vacio && self.completo && tarjetas > 0)
            .then(|| "R vuelve al acomodo inicial".to_string());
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
        if self.completo && !afuera.is_empty() {
            ayudas.push("n suma un Componente".into());
            ayudas.push("n suma otro".into());
        } else if self.completo && cantidad > 0 {
            ayudas.push("+ ensancha el panel elegido".into());
        }
        ayudas
    }

    /// Las teclas que ahora hacen algo.
    fn ayudas(&self, tarjetas: usize) -> Vec<Ayuda> {
        let numeros = marco::numeros(tarjetas);
        let hay_tarjetas = tarjetas > 0;
        let paneles = self.acomodo.paneles().len();
        let (acomoda, hay, varios) = (self.completo, paneles > 0, paneles > 1);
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
                (acomoda && varios, "< >", "mover", 0),
                (acomoda && hay, "+ -", "ancho", 0),
                (acomoda && hay_tarjetas, "n", "sumar", 0),
                (acomoda && hay, "d", "quitar", 0),
                (acomoda, "u", "deshacer", 3),
                (acomoda, "R", "inicial", 4),
                (true, "/", "Sensores", 0),
                (true, "r", "Mín/Máx", 2),
                (true, "q", "salir", 1),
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

/// Un panel por dentro, con lo que hace falta para dibujarlo.
struct Interior<'a> {
    enfocado: bool,
    principales: Principales<'a>,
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
        let margen = if lugar.width >= 46 { 2 } else { 1 };
        let area = Rect {
            x: lugar.x + 1 + margen,
            y: lugar.y + 1,
            width: lugar.width.saturating_sub(2 + 2 * margen),
            height: lugar.height.saturating_sub(2),
        };
        let datos = self.principales.datos();
        let mut renglones = self.renglones();
        let Some((en_la_cifra, sensor, lectura)) = primero_vivo(&datos) else {
            let ausente = !self.principales.tarjeta.presente;
            // Sin alto para el aviso, igual lo dice cada fila.
            if ausente && area.height > renglones.len() as u16 + 1 {
                let aviso = acortar("Este Componente no está", area.width);
                pon(buffer, area.x, area.y, &aviso, Style::new().fg(TINTA_MANDO));
                let abajo = Rect {
                    y: area.y + 2,
                    height: area.height - 2,
                    ..area
                };
                self.filas(buffer, abajo, &renglones, None);
            } else {
                self.filas(buffer, area, &renglones, None);
            }
            return;
        };
        let falta = (en_la_cifra > 0).then(|| datos[0]);
        let cifra = renglones.remove(en_la_cifra);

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
                renglones.insert(0, cifra);
                self.filas(buffer, area, &renglones, Some(sensor));
                return;
            };

        let y = area.y + aire;
        let mut rotulo = cifra.rotulo;
        if let Some(falta) = falta {
            rotulo = format!("{rotulo}, falta {}", con_articulo(falta.papel));
        }
        let tinta = if self.enfocado {
            TINTA_FRIA
        } else {
            TINTA_APOYO
        };
        let rotulo = acortar(&rotulo, area.width);
        pon(buffer, area.x, y, &rotulo, Style::new().fg(tinta));
        let tonos = familia(sensor.tipo);
        let (color, encendido) = if self.enfocado {
            (FOSFORO_VIVO, FOSFORO_VIVO)
        } else {
            (tonos.apagado, tonos.vivo)
        };
        let numero = sensor.tipo.numero(lectura);
        let x = cifras(buffer, area.x, y + 1, &numero, talla, color) + 1;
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
            rotor.dibujar(buffer, (x, y), diametro, medido);
        }

        let y = area.y + alto - 1;
        self.principales.regla_larga(
            buffer,
            Rect {
                y,
                height: 1,
                ..area
            },
            sensor,
            Some(lectura),
            encendido,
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
