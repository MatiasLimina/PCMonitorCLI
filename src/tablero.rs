//! Vista Tablero: un panel por Componente, solo con sus datos principales.

use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Style;

use crate::acomodo::{Acomodo, COLUMNAS, Direccion};
use crate::acumulado::Acumulado;
use crate::colores::{
    CHAPA, CIEGO, FOSFORO_VIVO, GRAFITO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO, familia,
};
use crate::fuente::{Instantanea, Papel, Sensor};
use crate::lienzo::{
    SIN_VALOR, Talla, aclarar_borde, acortar, ancho, cifras, pon, pon_a_la_derecha, vigas,
};
use crate::menu::Menu;
use crate::principales::{Dato, Principales, sin_sensor};
use crate::tarjetas::{Tarjeta, Tarjetas, nombre_corto};

/// Desde este tamaño entra la disposición completa, que es la que se acomoda.
const ANCHO_COMPLETO: u16 = 120;
const ALTO_COMPLETO: u16 = 34;
/// Con menos que esto no se distingue ningún panel.
const TABLERO_MINIMO: (u16, u16) = (36, 5);
/// Con más de una fila de paneles, lo que necesita cada una: hasta cinco datos y los
/// bordes.
const ALTO_DE_FILA: u16 = 7;
/// Cuántos cambios se pueden deshacer.
const DESHACER_HASTA: usize = 50;
/// Lo que dura un aviso si no se toca ninguna tecla.
const DURACION_DEL_AVISO: Duration = Duration::from_millis(3500);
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

/// Qué pasó con la última tecla.
struct Aviso {
    texto: String,
    /// `None` hasta que el reloj avanza por primera vez.
    desde: Option<Instant>,
}

pub struct Tablero {
    acomodo: Acomodo,
    /// Cómo estaba antes de cada cambio, del más viejo al más nuevo.
    anteriores: Vec<Acomodo>,
    /// Abierto, se queda con todas las teclas del tablero.
    menu: Option<Menu>,
    /// Si la ventana del último dibujo tenía lugar para la disposición completa.
    completo: bool,
    /// Cuántas filas de paneles entraban en ella.
    filas_que_entran: u16,
    aviso: Option<Aviso>,
}

impl Default for Tablero {
    fn default() -> Self {
        Self {
            acomodo: Acomodo::default(),
            anteriores: Vec::new(),
            menu: None,
            completo: true,
            filas_que_entran: u16::MAX,
            aviso: None,
        }
    }
}

impl Tablero {
    /// Ubica lo que faltaba del acomodo inicial, si ya tiene tarjeta.
    pub fn actualizar(&mut self, tarjetas: &Tarjetas) {
        self.acomodo.completar(tarjetas, self.filas_que_entran);
    }

    /// Para mostrar en la cabecera hasta la próxima tecla o hasta que venza.
    pub fn aviso(&self) -> Option<&str> {
        self.aviso.as_ref().map(|aviso| aviso.texto.as_str())
    }

    /// Saca el aviso si ya estuvo a la vista lo suficiente.
    pub fn vencer_aviso(&mut self, ahora: Instant) {
        if let Some(aviso) = &mut self.aviso {
            let desde = *aviso.desde.get_or_insert(ahora);
            if ahora.saturating_duration_since(desde) >= DURACION_DEL_AVISO {
                self.aviso = None;
            }
        }
    }

    pub fn menu_abierto(&self) -> bool {
        self.menu.is_some()
    }

    fn avisar(&mut self, texto: impl Into<String>) {
        self.aviso = Some(Aviso {
            texto: texto.into(),
            desde: None,
        });
    }

    /// Lo mismo, y cómo volver atrás si la ventana lo permite.
    fn avisar_cambio(&mut self, texto: &str) {
        let deshacer = if self.completo { ". u deshace" } else { "" };
        self.avisar(format!("{texto}{deshacer}"));
    }

    /// Si hay alto para todos sus paneles.
    fn entra(&self, acomodo: &Acomodo) -> bool {
        acomodo.filas() <= self.filas_que_entran
    }

    /// Pasa a `nuevo`, y se puede deshacer.
    fn aplicar(&mut self, nuevo: Acomodo) {
        let anterior = std::mem::replace(&mut self.acomodo, nuevo);
        self.anteriores.push(anterior);
        if self.anteriores.len() > DESHACER_HASTA {
            self.anteriores.remove(0);
        }
    }

    /// Lleva el foco al panel de esa tarjeta. Si no está, lo suma al final.
    fn traer(&mut self, tarjeta: usize, tarjetas: &Tarjetas) {
        if self.acomodo.enfocar(tarjeta) {
            return;
        }
        let nuevo = self.acomodo.con(tarjeta);
        if self.entra(&nuevo) {
            self.aplicar(nuevo);
            let nombre = nombre(tarjetas, tarjeta);
            self.avisar_cambio(&format!("{nombre} entró al tablero"));
        } else {
            self.avisar("No entra otro panel: agrandá la ventana");
        }
    }

    pub fn tecla(&mut self, tecla: KeyEvent, tarjetas: &Tarjetas) {
        self.aviso = None;
        if self.menu.is_some() {
            self.tecla_del_menu(tecla.code, tarjetas);
            return;
        }
        if let Some(cambio) = Cambio::de(tecla) {
            if self.completo {
                self.cambiar(cambio, tarjetas);
            } else {
                self.avisar(format!(
                    "Para acomodar paneles, la ventana necesita {ANCHO_COMPLETO}x{ALTO_COMPLETO}"
                ));
            }
            return;
        }
        match tecla.code {
            KeyCode::Char(numero @ '1'..='9') => {
                if let Some(tarjeta) = con_numero(numero, tarjetas) {
                    self.traer(tarjeta, tarjetas);
                }
            }
            KeyCode::Tab => self.acomodo.rotar_foco(true),
            KeyCode::BackTab => self.acomodo.rotar_foco(false),
            KeyCode::Left => self.acomodo.mover_foco(Direccion::Izquierda),
            KeyCode::Right => self.acomodo.mover_foco(Direccion::Derecha),
            KeyCode::Up => self.acomodo.mover_foco(Direccion::Arriba),
            KeyCode::Down => self.acomodo.mover_foco(Direccion::Abajo),
            _ => {}
        }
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
            KeyCode::Char(numero @ '1'..='9') => con_numero(numero, tarjetas),
            _ => None,
        };
        if let Some(tarjeta) = elegida {
            self.menu = None;
            self.traer(tarjeta, tarjetas);
        }
    }

    fn cambiar(&mut self, cambio: Cambio, tarjetas: &Tarjetas) {
        match cambio {
            Cambio::AbrirMenu => {
                let cantidad = tarjetas.cantidad();
                let afuera = (0..cantidad).find(|t| !self.acomodo.tiene(*t));
                if cantidad > 0 {
                    let elegida = afuera.unwrap_or(0);
                    self.menu = Some(Menu { elegida });
                }
            }
            Cambio::Deshacer => self.deshacer(tarjetas),
            Cambio::VolverAlInicial => self.volver_al_inicial(tarjetas),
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
            // Angostar nunca suma filas: sirve para salir de un tablero que no entra.
            Some(nuevo) if mas && !self.entra(&nuevo) => {
                self.avisar("No hay alto para ensancharlo: agrandá la ventana");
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
            self.aplicar(self.acomodo.sin_el_enfocado());
            let nombre = nombre(tarjetas, panel.tarjeta);
            self.avisar_cambio(&format!("{nombre} salió del tablero"));
        }
    }

    fn volver_al_inicial(&mut self, tarjetas: &Tarjetas) {
        let mut inicial = Acomodo::default();
        inicial.completar(tarjetas, self.filas_que_entran);
        if inicial.paneles() == self.acomodo.paneles() {
            self.avisar("El tablero ya está en el acomodo inicial");
        } else {
            self.aplicar(inicial);
            self.avisar_cambio("Acomodo inicial");
        }
    }

    fn deshacer(&mut self, tarjetas: &Tarjetas) {
        let Some(mut anterior) = self.anteriores.last().cloned() else {
            self.avisar("No queda nada por deshacer");
            return;
        };
        // Puede haber aparecido un Componente que entonces faltaba.
        anterior.completar(tarjetas, self.filas_que_entran);
        if !self.entra(&anterior) {
            self.avisar("No hay alto para deshacerlo: agrandá la ventana");
            return;
        }
        self.anteriores.pop();
        self.acomodo = anterior;
        self.avisar("Último cambio deshecho");
    }

    pub fn dibujar(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        tarjetas: &Tarjetas,
        instantanea: &Instantanea,
        acumulado: &Acumulado,
    ) {
        let ventana = frame.area();
        self.completo = ventana.width >= ANCHO_COMPLETO && ventana.height >= ALTO_COMPLETO;
        if !self.completo {
            self.menu = None;
        }
        let buffer = frame.buffer_mut();
        if area.height > 1 {
            self.teclas(buffer, area, tarjetas.cantidad());
        }
        let alto_de_tarjetas = if self.completo { tarjetas.alto() } else { 0 };
        let zona = Rect {
            height: area.height.saturating_sub(1 + alto_de_tarjetas),
            ..area
        };
        // Las filas vecinas comparten el borde.
        self.filas_que_entran = (zona.height.saturating_sub(1) / (ALTO_DE_FILA - 1)).max(1);
        // Con muchas Limitaciones puede no quedar lugar ni para las tarjetas.
        if self.completo && area.height > alto_de_tarjetas {
            let pie = Rect {
                y: zona.bottom(),
                height: alto_de_tarjetas,
                ..area
            };
            tarjetas.dibujar(
                buffer,
                pie,
                self.acomodo.enfocado().map(|p| p.tarjeta),
                |tarjeta| self.acomodo.tiene(tarjeta),
                instantanea,
                acumulado,
            );
        }
        self.dibujar_paneles(buffer, zona, tarjetas, instantanea, acumulado);
        if let Some(menu) = &self.menu {
            menu.dibujar(buffer, zona, tarjetas, |t| self.acomodo.tiene(t));
        }
    }

    fn dibujar_paneles(
        &self,
        buffer: &mut Buffer,
        zona: Rect,
        tarjetas: &Tarjetas,
        instantanea: &Instantanea,
        acumulado: &Acumulado,
    ) {
        let entran = self.entra(&self.acomodo);
        if zona.width < TABLERO_MINIMO.0 || zona.height < TABLERO_MINIMO.1 || !entran {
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
                principales: Principales {
                    tarjeta: tarjetas.tarjeta(panel.tarjeta),
                    instantanea,
                    acumulado,
                },
            };
            let numero = panel.tarjeta + 1;
            titulo(
                buffer,
                *lugar,
                numero,
                interior.principales.tarjeta,
                interior.enfocado,
            );
            interior.dibujar(buffer, *lugar);
        }
        if let Some(libre) = libre {
            self.espacio_libre(buffer, libre, tarjetas.cantidad());
        }
    }

    /// El rectángulo de cada panel y el hueco más grande que queda. Los vecinos comparten
    /// el borde.
    fn ubicar(&self, zona: Rect) -> (Vec<Rect>, Option<Rect>) {
        let filas = self.acomodo.filas();
        let columna = |n: u16| zona.x + redondear(n * (zona.width - 1), COLUMNAS);
        // Dónde empieza cada fila. Una sola no estira sus paneles hasta abajo.
        let fila = |n: u16| {
            zona.y
                + match filas {
                    0 => 0,
                    1 if self.completo => n * redondear((zona.height - 1) * 3, 5),
                    _ => redondear(n * (zona.height - 1), filas),
                }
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

    fn teclas(&self, buffer: &mut Buffer, area: Rect, tarjetas: usize) {
        let mut ayudas = self.ayudas(tarjetas);
        // Si no entran todas, salen primero las más prescindibles.
        while ayudas.iter().map(Ayuda::ancho).sum::<u16>() > area.width
            && let Some(sale) = ayudas.iter().map(|a| a.prescindible).max()
            && sale > 0
        {
            ayudas.retain(|ayuda| ayuda.prescindible != sale);
        }

        let y = area.bottom() - 1;
        let mut x = area.x + 1;
        for ayuda in ayudas {
            // Después de la última no hace falta la separación.
            if x + ayuda.ancho() - 2 > area.right() {
                return;
            }
            let placa = Style::new().fg(TINTA_MANDO).bg(CHAPA).bold();
            x = pon(buffer, x, y, &format!(" {} ", ayuda.tecla), placa);
            let apoyo = Style::new().fg(TINTA_APOYO);
            x = pon(buffer, x + 1, y, ayuda.hace, apoyo) + 2;
        }
    }

    /// Las teclas que ahora hacen algo.
    fn ayudas(&self, tarjetas: usize) -> Vec<Ayuda> {
        let numeros = match tarjetas {
            0 | 1 => tarjetas.to_string(),
            _ => format!("1-{}", tarjetas.min(9)),
        };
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
        let visibles = todas.iter().filter(|(va, ..)| *va);
        let ayudas = visibles.map(|&(_, tecla, hace, prescindible)| Ayuda {
            tecla: tecla.into(),
            hace,
            prescindible,
        });
        ayudas.collect()
    }
}

/// Una tecla de la barra de abajo.
struct Ayuda {
    tecla: String,
    hace: &'static str,
    /// Con 0 no se saca nunca. El número más alto sale primero.
    prescindible: u8,
}

impl Ayuda {
    /// Con los bordes de la placa y la separación que le sigue.
    fn ancho(&self) -> u16 {
        ancho(&self.tecla) + ancho(self.hace) + 5
    }
}

/// La posición de la tarjeta con ese número, si hay una.
fn con_numero(numero: char, tarjetas: &Tarjetas) -> Option<usize> {
    let posicion = numero as usize - '1' as usize;
    (posicion < tarjetas.cantidad()).then_some(posicion)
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

/// Va grabado en la viga. El del foco lleva `►` y los colores invertidos.
fn titulo(buffer: &mut Buffer, lugar: Rect, numero: usize, tarjeta: &Tarjeta, enfocado: bool) {
    let nombre = acortar(
        &format!("{numero} {}", tarjeta.nombre),
        lugar.width.saturating_sub(6),
    );
    let (marca, estilo) = if enfocado {
        ("►", Style::new().fg(GRAFITO).bg(TINTA_APOYO))
    } else {
        (" ", Style::new().fg(TINTA_FRIA).bg(CHAPA))
    };
    let texto = format!("{marca}{nombre} ");
    let fin = pon(buffer, lugar.x + 2, lugar.y, &texto, estilo.bold());
    let clase = format!(" {} ", tarjeta.clase.nombre());
    if fin + ancho(&clase) + 3 < lugar.right() {
        let estilo = Style::new().fg(TINTA_APOYO).bg(CHAPA);
        pon_a_la_derecha(buffer, lugar.right() - 2, lugar.y, &clase, estilo);
    }
}

/// Un panel por dentro, con lo que hace falta para dibujarlo.
struct Interior<'a> {
    enfocado: bool,
    principales: Principales<'a>,
}

impl Interior<'_> {
    /// El diseño depende del tamaño, nunca del foco: al enfocar cambia solo la luz.
    fn dibujar(&self, buffer: &mut Buffer, lugar: Rect) {
        let margen = if lugar.width >= 46 { 2 } else { 1 };
        let area = Rect {
            x: lugar.x + 1 + margen,
            y: lugar.y + 1,
            width: lugar.width.saturating_sub(2 + 2 * margen),
            height: lugar.height.saturating_sub(2),
        };
        let mut datos = self.principales.datos();
        let mut vivos = datos.iter().enumerate();
        let primero = vivos.find_map(|(i, dato)| Some((i, dato.vivo()?)));
        let Some((en_la_cifra, (sensor, lectura))) = primero else {
            let ausente = !self.principales.tarjeta.presente;
            // Sin alto para el aviso, igual lo dice cada fila.
            if ausente && area.height > datos.len() as u16 + 1 {
                let aviso = acortar("Este Componente no está", area.width);
                pon(buffer, area.x, area.y, &aviso, Style::new().fg(TINTA_MANDO));
                let abajo = Rect {
                    y: area.y + 2,
                    height: area.height - 2,
                    ..area
                };
                self.filas(buffer, abajo, &datos, None);
            } else {
                self.filas(buffer, area, &datos, None);
            }
            return;
        };
        let falta = (en_la_cifra > 0).then(|| datos[0]);
        let cifra = datos.remove(en_la_cifra);

        let aire = u16::from(area.height >= 14);
        let reservado = |talla: Talla| self.ancho_reservado(sensor, lectura, talla) + 8;
        let filas = datos.len() as u16;
        // Hasta la regla inclusive.
        let alto_mediano = aire + 1 + Talla::MEDIANA.alto() + aire + 1;
        let alto_chico = aire + 1 + Talla::CHICA.alto() + 1;
        let (talla, alto) =
            if reservado(Talla::MEDIANA) <= area.width && alto_mediano + filas < area.height {
                (Talla::MEDIANA, alto_mediano)
            } else if reservado(Talla::CHICA) <= area.width && alto_chico + filas <= area.height {
                (Talla::CHICA, alto_chico)
            } else {
                datos.insert(0, cifra);
                self.filas(buffer, area, &datos, Some(sensor));
                return;
            };

        let y = area.y + aire;
        let clase = self.principales.tarjeta.clase;
        let mut rotulo = cifra.rotulo(clase);
        if let Some(falta) = falta {
            let falta = match falta.papel {
                Papel::VentiladorDeCpu => "el ventilador del CPU".into(),
                papel => format!("la {}", sin_sensor(papel).to_lowercase()),
            };
            rotulo = format!("{rotulo}, falta {falta}");
        }
        let tinta = if self.enfocado {
            TINTA_FRIA
        } else {
            TINTA_APOYO
        };
        let rotulo = acortar(&rotulo, area.width);
        pon(buffer, area.x, y, &rotulo, Style::new().fg(tinta));
        let color = if self.enfocado {
            FOSFORO_VIVO
        } else {
            familia(sensor.tipo).apagado
        };
        let numero = sensor.tipo.numero(lectura);
        let x = cifras(buffer, area.x, y + 1, &numero, talla, color) + 1;
        let abajo = y + talla.alto();
        let apoyo = Style::new().fg(TINTA_APOYO);
        pon(buffer, x, abajo - 1, sensor.tipo.unidad(), apoyo);
        let cambio = self.principales.cambio(sensor);
        let texto = match &cambio {
            Some((marca, cuanto)) if x + 2 + ancho(cuanto) <= area.right() => {
                format!("{marca} {cuanto}")
            }
            Some((marca, _)) => (*marca).into(),
            None => String::new(),
        };
        pon(buffer, x, abajo, &texto, apoyo.bold());

        let y = area.y + alto - 1;
        self.regla_larga(
            buffer,
            Rect {
                y,
                height: 1,
                ..area
            },
            sensor,
            lectura,
        );
        // Un renglón de aire, si sobra.
        let desde = alto + u16::from(alto + 1 + filas <= area.height);
        let resto = Rect {
            y: area.y + desde,
            height: area.height - desde,
            ..area
        };
        self.filas(buffer, resto, &datos, None);
    }

    /// El ancho no cambia porque la Lectura gane o pierda un dígito dentro de lo visto.
    fn ancho_reservado(&self, sensor: &Sensor, lectura: f64, talla: Talla) -> u16 {
        let extremos = self.principales.acumulado.min_max(&sensor.id);
        let (min, max) = extremos.map_or((lectura, lectura), |e| (e.min, e.max));
        let anchos = [min, max, lectura].map(|v| talla.ancho_de(&sensor.tipo.numero(v)));
        anchos.into_iter().max().unwrap_or(0)
    }

    /// Una fila por dato. `encendido` es el Sensor que ocupa el lugar de la cifra
    /// cuando no hay espacio para dibujarla.
    fn filas(&self, buffer: &mut Buffer, area: Rect, datos: &[Dato], encendido: Option<&Sensor>) {
        let clase = self.principales.tarjeta.clase;
        let rotulos: Vec<_> = datos.iter().map(|dato| dato.rotulo(clase)).collect();
        let columna = rotulos.iter().map(|r| ancho(r)).max().unwrap_or(0) + 1;
        for ((dato, rotulo), y) in datos.iter().zip(&rotulos).zip(area.y..area.bottom()) {
            let renglon = Rect {
                y,
                height: 1,
                ..area
            };
            let es_la_cifra = encendido.is_some_and(|s| Some(&s.id) == dato.sensor.map(|s| &s.id));
            self.fila(
                buffer,
                renglon,
                *dato,
                rotulo,
                columna,
                es_la_cifra && self.enfocado,
            );
        }
    }

    fn fila(
        &self,
        buffer: &mut Buffer,
        area: Rect,
        dato: Dato,
        rotulo: &str,
        columna: u16,
        encendida: bool,
    ) {
        let (y, fin) = (area.y, area.right());
        let apoyo = Style::new().fg(TINTA_APOYO);
        let ciego = Style::new().fg(CIEGO);
        // Rótulo, Lectura, unidad, cambio y una regla de al menos ocho columnas.
        let entera = area.width >= columna + 23;
        let Some((sensor, lectura)) = dato.vivo() else {
            let motivo = self.principales.motivo(dato.papel);
            if entera {
                pon(buffer, area.x, y, rotulo, apoyo);
                pon_a_la_derecha(buffer, area.x + columna + 7, y, SIN_VALOR, ciego.bold());
                let lugar = area.width - columna - 8;
                pon(
                    buffer,
                    area.x + columna + 8,
                    y,
                    &acortar(motivo, lugar),
                    ciego,
                );
            } else {
                // La raya y el motivo mandan sobre el nombre.
                let texto = acortar(&format!("{SIN_VALOR} {motivo}"), area.width);
                let lugar = area.width.saturating_sub(ancho(&texto) + 1);
                pon(buffer, area.x, y, &acortar(rotulo, lugar), apoyo);
                pon_a_la_derecha(buffer, fin, y, &texto, ciego);
            }
            return;
        };

        let color = if encendida {
            FOSFORO_VIVO
        } else {
            familia(sensor.tipo).vivo
        };
        let valor = Style::new().fg(color).bold();
        let numero = sensor.tipo.numero(lectura);
        let unidad = sensor.tipo.unidad();
        let cambio = self
            .principales
            .cambio(sensor)
            .map_or(" ", |(marca, _)| marca);
        if entera {
            let x = area.x + columna;
            pon(buffer, area.x, y, rotulo, apoyo);
            pon_a_la_derecha(buffer, x + 7, y, &numero, valor);
            pon(buffer, x + 8, y, unidad, ciego);
            pon(buffer, x + 13, y, cambio, apoyo.bold());
            let regla = Rect {
                x: x + 15,
                width: area.width - columna - 15,
                ..area
            };
            self.principales
                .regla(buffer, regla, sensor, lectura, color);
        } else {
            let ocupa = ancho(&numero) + ancho(unidad) + 3;
            let lugar = area.width.saturating_sub(ocupa + 1);
            pon(buffer, area.x, y, &acortar(rotulo, lugar), apoyo);
            let x = pon(buffer, fin.saturating_sub(ocupa), y, &numero, valor);
            pon(buffer, x + 1, y, unidad, ciego);
            pon_a_la_derecha(buffer, fin, y, cambio, apoyo.bold());
        }
    }

    /// La regla con el Mín y el Máx escritos a los costados.
    fn regla_larga(&self, buffer: &mut Buffer, area: Rect, sensor: &Sensor, lectura: f64) {
        let Some(extremos) = self.principales.acumulado.min_max(&sensor.id) else {
            return;
        };
        let con_nombre = area.width >= 40;
        let texto = |nombre: &str, valor| {
            let numero = sensor.tipo.numero(valor);
            if con_nombre {
                format!("{nombre} {numero}")
            } else {
                numero
            }
        };
        let (min, max) = (texto("Mín", extremos.min), texto("Máx", extremos.max));
        let ciego = Style::new().fg(CIEGO);
        let x = pon(buffer, area.x, area.y, &min, ciego) + 1;
        pon_a_la_derecha(buffer, area.right(), area.y, &max, ciego);
        let fin = area.right().saturating_sub(ancho(&max) + 1);
        let color = if self.enfocado {
            FOSFORO_VIVO
        } else {
            familia(sensor.tipo).vivo
        };
        let regla = Rect {
            x,
            width: fin.saturating_sub(x),
            ..area
        };
        self.principales
            .regla(buffer, regla, sensor, lectura, color);
    }
}
