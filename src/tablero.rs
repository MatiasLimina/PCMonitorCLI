//! Vista Tablero: un panel por Componente, solo con sus datos principales.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::widgets::{Paragraph, Widget, Wrap};

use crate::acomodo::{Acomodo, COLUMNAS, Direccion};
use crate::caracteres::Nivel;
use crate::colores::{CHAPA, CIEGO, FOSFORO_VIVO, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO, familia};
use crate::fuente::{Papel, Sensor};
use crate::guardado::AcomodoGuardado;
use crate::lienzo::{
    SIN_VALOR, Talla, aclarar_borde, acortar, ancho, cifras, pon, pon_a_la_derecha, vigas,
};
use crate::marco::{self, ANCHO_COMPLETO, Ayuda, Marco, titulo};
use crate::menu::Menu;
use crate::plano::{ANCHO_APAISADO, Plano, columnas_minimas, redondear};
use crate::principales::{
    Contexto, Eleccion, Elegida, Elegidas, Principales, Renglon, con_articulo, primero_vivo,
};
use crate::tarjetas::{Tarjetas, nombre_corto};
use crate::tiras;
use crate::ventilador::Rotor;

/// Cuántos cambios se pueden deshacer.
const DESHACER_HASTA: usize = 50;
/// Lo que ocupa como mucho el nombre de un Componente en un aviso.
const NOMBRE_EN_AVISO: u16 = 24;
/// Lo que se ofrece si ningún Componente tiene tarjeta.
const VER_TODOS: &str = "/ muestra todos los Sensores";

/// Los renglones de aire de un panel angosto: antes de la cifra y a los lados de la regla.
const AIRE_DEL_ANGOSTO: u16 = 3;
/// Con más alto, un panel ancho tiene lugar para la cifra arriba y las filas abajo.
const ALTO_APAISADO: u16 = 14;
/// El rótulo, la cifra más chica y los bordes.
const ALTO_DE_UN_PANEL: u16 = 6;
/// Lo que ocupa "9 más: Enter" en la viga de abajo de un panel, desde su borde.
const AVISO_DE_LAS_QUE_FALTAN: u16 = 17;

/// Lo que cambia los paneles.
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
    /// Las columnas que hay para un aviso.
    ancho_del_aviso: u16,
    /// Las menos que ocupaba un panel en el último dibujo.
    columnas_minimas: u16,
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
            ancho_del_aviso: ANCHO_COMPLETO,
            columnas_minimas: columnas_minimas(ANCHO_COMPLETO),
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
        let ubico_del_inicial = self.acomodo.completar(contexto);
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

    /// Avisa un cambio de ese Componente y cómo volver atrás. En una ventana angosta, qué pasó
    /// manda sobre a quién.
    fn avisar_cambio(&mut self, nombre: &str, que_paso: &str) {
        // "NVMe ocupa la mitad", "NVMe: lugar 2 de 3".
        let solo = que_paso.trim_start_matches([':', ' ']);
        let mut letras = solo.chars();
        let inicial = letras.next().map(|letra| letra.to_uppercase().to_string());
        let solo = inicial.unwrap_or_default() + letras.as_str();
        let formas = [
            format!("{nombre}{que_paso}. u deshace"),
            format!("{solo}. u deshace"),
            solo,
        ];
        self.avisar_lo_que_entra(formas);
    }

    /// `formas` va de la más larga a la más corta. Si no entra ninguna, la última.
    fn avisar_lo_que_entra<const N: usize>(&mut self, formas: [String; N]) {
        let entra = |forma: &&String| ancho(forma) + 2 <= self.ancho_del_aviso;
        let forma = formas.iter().find(entra).or(formas.last()).cloned();
        self.aviso = forma;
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

    /// Lleva el foco al panel de esa tarjeta, si está.
    pub fn enfocar(&mut self, tarjeta: usize) {
        self.acomodo.enfocar(tarjeta);
    }

    /// Lleva el foco al panel de esa tarjeta. Si no está, lo suma al final.
    fn traer(&mut self, tarjeta: usize, tarjetas: &Tarjetas) {
        if self.acomodo.enfocar(tarjeta) {
            return;
        }
        self.aplicar(self.acomodo.con(tarjeta));
        self.avisar_cambio(&nombre(tarjetas, tarjeta), " entró al tablero");
    }

    /// Si ese Sensor va en el panel de su Componente, esté o no en el tablero.
    pub fn en_su_panel(&self, principales: &Principales, sensor: &Sensor) -> bool {
        principales.es_principal(sensor)
            || principales.es_la_elegida(sensor)
            || self.acomodo.esta_fijado(&sensor.id)
    }

    /// Los Sensores que el usuario dejó en las cifras.
    pub fn elegidas(&self) -> &Elegidas {
        self.acomodo.elegidas()
    }

    /// Deja ese Sensor en la cifra de esa tarjeta, en todas las vistas. Con `None`, vuelve a
    /// la de por defecto. No trae su panel.
    pub fn elegir_cifra(&mut self, tarjeta: usize, elegida: Option<Elegida>, tarjetas: &Tarjetas) {
        let antes = self.elegidas().de(tarjeta).map(|elegida| &elegida.id);
        if antes == elegida.as_ref().map(|elegida| &elegida.id) {
            return;
        }
        let panel = nombre(tarjetas, tarjeta);
        let vista = elegida.as_ref().and_then(|elegida| elegida.vista.as_ref());
        let formas = match vista {
            Some(eleccion) => {
                let sensor = eleccion.nombre_en(NOMBRE_EN_AVISO);
                [
                    format!("\"{sensor}\" queda en la cifra de {panel}"),
                    format!("\"{sensor}\" queda en la cifra"),
                    "Queda en la cifra".into(),
                ]
            }
            None => [
                format!("{panel} vuelve a los datos por defecto"),
                "Vuelve a los datos por defecto".into(),
                "Datos por defecto".into(),
            ],
        };
        self.aplicar(self.acomodo.con_cifra(tarjeta, elegida));
        self.avisar_lo_que_entra(formas);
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
        let con_panel = self.acomodo.tiene(tarjeta);
        if con_panel && principales.es_principal(&eleccion.sensor) {
            self.avisar(decir(format!(" siempre está {en_el_panel}")));
            return;
        }
        if con_panel && principales.es_la_elegida(&eleccion.sensor) {
            self.avisar(decir(format!(" ya es la cifra {en_el_panel}")));
            return;
        }
        if con_panel && ya_estaba {
            self.aplicar(self.acomodo.sin_fijado(&id));
            self.avisar(decir(format!(" salió {del_panel}")));
            return;
        }
        let mut nuevo = self.acomodo.con_panel_de(tarjeta);
        if !ya_estaba {
            nuevo = nuevo.con_fijado(tarjeta, eleccion);
        }
        self.aplicar(nuevo);
        let entro = if angosta {
            "Entró su panel".to_string()
        } else {
            format!("{panel} entró al tablero")
        };
        self.avisar(decir(match (con_panel, ya_estaba) {
            (true, _) => format!(" quedó {en_el_panel}"),
            (false, true) => format!(" ya estaba. {entro}"),
            (false, false) => format!(" fijado. {entro}"),
        }));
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
            self.cambiar(cambio, contexto);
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
            KeyCode::Left => self.mover_foco(Direccion::Izquierda),
            KeyCode::Right => self.mover_foco(Direccion::Derecha),
            KeyCode::Up => self.mover_foco(Direccion::Arriba),
            KeyCode::Down => self.mover_foco(Direccion::Abajo),
            _ => {}
        }
        None
    }

    /// Hacia el que está ahí en la pantalla, que puede no ser el mismo en otro tamaño.
    fn mover_foco(&mut self, direccion: Direccion) {
        self.acomodo.mover_foco(direccion, self.columnas_minimas);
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
            Some(nuevo) => {
                let (lugar, total) = (nuevo.foco() + 1, nuevo.paneles().len());
                self.aplicar(nuevo);
                self.avisar_cambio(&nombre, &format!(": lugar {lugar} de {total}"));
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
            Some(nuevo) => {
                let columnas = nuevo.enfocado().map_or(0, |panel| panel.columnas);
                self.aplicar(nuevo);
                let nombre = nombre(tarjetas, panel.tarjeta);
                let ancho = decir_ancho(columnas);
                if columnas >= self.columnas_minimas {
                    self.avisar_cambio(&nombre, &format!(" ocupa {ancho}"));
                    return;
                }
                let queda = format!("queda en {ancho}, pero acá se ve más ancho. u deshace");
                self.avisar_lo_que_entra([
                    format!("{nombre} {queda}"),
                    queda.replacen("queda", "Queda", 1),
                    format!("Queda en {ancho}. u deshace"),
                    format!("Queda en {ancho}"),
                ]);
            }
        }
    }

    fn quitar(&mut self, tarjetas: &Tarjetas) {
        if let Some(panel) = self.acomodo.enfocado() {
            self.aplicar(self.acomodo.sin_el_enfocado());
            self.avisar_cambio(&nombre(tarjetas, panel.tarjeta), " salió del tablero");
        }
    }

    fn volver_al_inicial(&mut self, contexto: &Contexto) {
        let mut inicial = Acomodo::default();
        inicial.completar(contexto);
        if inicial.se_ve_como(&self.acomodo) && !self.acomodo.espera_algo() {
            self.avisar("El tablero ya está en el acomodo inicial");
        } else {
            self.aplicar(inicial);
            self.avisar_cambio("", "Acomodo inicial");
        }
    }

    fn deshacer(&mut self, contexto: &Contexto) {
        let Some(mut anterior) = self.anteriores.pop() else {
            self.avisar("No queda nada por deshacer");
            return;
        };
        // Puede haber aparecido un Componente que entonces faltaba.
        anterior.completar(contexto);
        self.acomodo = anterior;
        self.anotar_cambio();
        self.avisar("Último cambio deshecho");
    }

    /// Se fija cómo es la ventana. Hace falta también desde las otras vistas, que pueden fijar
    /// un Sensor.
    pub fn medir(&mut self, ventana: Rect, area: Rect, tarjetas: &Tarjetas) {
        let zona = Marco::new(ventana, area, tarjetas).con_tarjetas().zona;
        self.columnas_minimas = if con_recuadros(zona) {
            columnas_minimas(zona.width)
        } else {
            // Cada uno en su renglón.
            COLUMNAS
        };
        self.ancho_del_aviso = if marco::es_completa(ventana) {
            ANCHO_COMPLETO
        } else {
            ventana.width.min(marco::ANCHO_MINIMO)
        };
    }

    pub fn dibujar(&self, frame: &mut Frame, area: Rect, contexto: Contexto, rotor: &mut Rotor) {
        let tarjetas = contexto.tarjetas;
        let marco = Marco::new(frame.area(), area, tarjetas).con_tarjetas();
        let buffer = frame.buffer_mut();
        let zona = marco.zona;
        marco.barra(buffer, self.ayudas(tarjetas.cantidad(), marco.completo));
        let enfocada = self.acomodo.enfocado().map(|panel| panel.tarjeta);
        if let Some(pie) = marco.pie.filter(|_| !marco.completo) {
            tarjetas.dibujar_en_un_renglon(buffer, pie, enfocada, true, &contexto);
        } else if let Some(pie) = marco.pie {
            let estado = |tarjeta| {
                if self.acomodo.tiene(tarjeta) {
                    vec!["en el tablero".into()]
                } else {
                    vec!["fuera del tablero".into(), "fuera".into()]
                }
            };
            tarjetas.dibujar(buffer, pie, enfocada, estado, &contexto);
        }
        if con_recuadros(zona) {
            self.dibujar_paneles(buffer, zona, marco.completo, contexto, rotor);
        } else if self.acomodo.paneles().is_empty() {
            let [titulo, ayuda] = self.vacio(tarjetas.cantidad());
            let aviso = Paragraph::new(format!("{titulo}. {ayuda}"));
            let aviso = aviso.style(Style::new().fg(TINTA_FRIA));
            aviso.wrap(Wrap { trim: true }).render(zona, buffer);
        } else {
            let paneles = self.acomodo.paneles().iter().map(|panel| panel.tarjeta);
            let paneles: Vec<_> = paneles.collect();
            tiras::dibujar(buffer, zona, &paneles, self.acomodo.foco(), contexto);
        }
        if let Some(menu) = &self.menu {
            menu.dibujar(buffer, zona, tarjetas, |t| self.acomodo.tiene(t));
        }
    }

    fn dibujar_paneles(
        &self,
        buffer: &mut Buffer,
        zona: Rect,
        completo: bool,
        contexto: Contexto,
        rotor: &mut Rotor,
    ) {
        let plano = Plano::new(&self.acomodo, zona, !completo);
        let bordes: Vec<_> = std::iter::once(zona)
            .chain(plano.lugares.iter().copied())
            .collect();
        vigas(buffer, &bordes);
        let foco = self.acomodo.foco();
        let paneles = self.acomodo.paneles().iter().enumerate().skip(plano.desde);
        let paneles: Vec<_> = paneles.zip(&plano.lugares).collect();
        if let Some((_, lugar)) = paneles.iter().find(|((i, _), _)| *i == foco) {
            aclarar_borde(buffer, **lugar, TINTA_APOYO);
        }
        for ((i, panel), lugar) in paneles {
            let interior = Interior {
                enfocado: i == foco,
                principales: contexto.principales(panel.tarjeta),
                fijados: self.acomodo.fijados_en(panel.tarjeta).collect(),
            };
            let tarjeta = interior.principales.tarjeta;
            let numero = (panel.tarjeta + 1).to_string();
            let entra = lugar.width - 7 - ancho(&numero);
            let texto = format!("{numero} {}", nombre_corto(&tarjeta.nombre, entra));
            let clase = tarjeta.clase.nombre();
            titulo(buffer, *lugar, &texto, &[clase], interior.enfocado);
            if completo {
                interior.dibujar(buffer, *lugar, rotor);
            } else if lugar.width >= ANCHO_APAISADO && lugar.height <= ALTO_APAISADO {
                interior.dibujar_apaisado(buffer, *lugar, rotor);
            } else {
                interior.dibujar_angosto(buffer, *lugar, rotor);
            }
        }
        if let Some(libre) = plano.libre {
            self.espacio_libre(buffer, libre, contexto.tarjetas.cantidad());
        }
        cuantos_quedan(buffer, zona, &plano);
    }

    /// Un cartel en el hueco, que dice con qué teclas se llena.
    fn espacio_libre(&self, buffer: &mut Buffer, hueco: Rect, tarjetas: usize) {
        if hueco.height < 5 {
            return;
        }
        let vacio = self.acomodo.paneles().is_empty();
        let titulo = if vacio {
            let [titulo, _] = self.vacio(tarjetas);
            titulo
        } else {
            "Espacio libre".into()
        };
        let entra = |texto: &String| ancho(texto) + 2 <= hueco.width;
        let ayuda = self.como_llenarlo(tarjetas).into_iter().find(entra);
        let inicial = (vacio && tarjetas > 0).then(|| "R vuelve al acomodo inicial".to_string());
        let renglones = [
            (Some(titulo), TINTA_APOYO),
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

    /// Qué pasa y qué se puede hacer cuando no hay paneles.
    fn vacio(&self, tarjetas: usize) -> [String; 2] {
        if tarjetas == 0 {
            let que_pasa = "No hay Componentes para el tablero";
            return [que_pasa.into(), VER_TODOS.into()];
        }
        let que_pasa = "El tablero está vacío";
        [que_pasa.into(), "n suma un Componente".into()]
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
        } else {
            ayudas.push(VER_TODOS.into());
        }
        ayudas
    }

    /// Las teclas que ahora hacen algo.
    fn ayudas(&self, tarjetas: usize, completo: bool) -> Vec<Ayuda> {
        let numeros = marco::numeros(tarjetas);
        let hay_tarjetas = tarjetas > 0;
        let paneles = self.acomodo.paneles().len();
        let (hay, varios) = (paneles > 0, paneles > 1);
        // En una ventana chica, `g` le gana a las que tienen otra forma: es la que necesita quien
        // ve cuadraditos, y la consola de Windows 10 abre en 120x30.
        let (caracteres, salir) = if completo { (9, 5) } else { (2, 2) };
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
                (varios, "Tab", "panel", 4),
                (hay, "Enter", "agrandar", 0),
                (varios, "< >", "mover", 0),
                (hay, "+ -", "ancho", 0),
                (hay_tarjetas, "n", "sumar", 0),
                (hay, "d", "quitar", 1),
                (true, "u", "deshacer", 7),
                (true, "R", "inicial", 8),
                (true, "/", "Sensores", 3),
                (true, "r", "Mín/Máx", 6),
                (true, "g", "caracteres", caracteres),
                (true, "q", "salir", salir),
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

/// Si entra el recuadro de un panel con su cifra. Si no, los paneles van en Tiras.
fn con_recuadros(zona: Rect) -> bool {
    zona.width >= marco::ANCHO_DE_UN_PANEL && zona.height >= ALTO_DE_UN_PANEL
}

/// En la viga de abajo, cuántos paneles no se ven a cada lado.
fn cuantos_quedan(buffer: &mut Buffer, zona: Rect, plano: &Plano) {
    let lados = [("↑", plano.desde), ("↓", plano.abajo)];
    let lados = lados.iter().filter(|(_, cuantos)| *cuantos > 0);
    let lados: Vec<_> = lados.collect();
    let Some(ultimo) = plano.lugares.last().filter(|_| !lados.is_empty()) else {
        return;
    };
    let decir = |despues: &str, separacion: &str| {
        let lados = lados.iter();
        let lados = lados.map(|(marca, cuantos)| format!("{marca} {cuantos}{despues}"));
        format!(" {} ", lados.collect::<Vec<_>>().join(separacion))
    };
    // A la izquierda, el panel puede decir cuántos datos le faltan.
    let fin = zona.right() - 2;
    let entra = |texto: &String| ultimo.x + AVISO_DE_LAS_QUE_FALTAN + ancho(texto) <= fin;
    let largo = Some(decir(" más", "   ")).filter(entra);
    let texto = largo.unwrap_or_else(|| decir("", " "));
    let estilo = Style::new().fg(TINTA_FRIA).bg(CHAPA).bold();
    pon_a_la_derecha(buffer, fin, zona.bottom() - 1, &texto, estilo);
}

/// El dato que va en la cifra de un panel.
struct Cifra<'a> {
    renglon: Renglon<'a>,
    /// El dato principal que tendría que ir ahí, si es otro.
    falta: Option<Papel>,
    /// `None` si es la elegida y no tiene Lectura: en su lugar va la causa.
    vivo: Option<(&'a Sensor, f64)>,
}

/// Un panel por dentro, con lo que hace falta para dibujarlo.
struct Interior<'a> {
    enfocado: bool,
    principales: Principales<'a>,
    fijados: Vec<&'a Eleccion>,
}

impl<'a> Interior<'a> {
    /// La cifra elegida, si hay; un renglón por dato principal y, después, por fijado. Ningún
    /// Sensor va dos veces.
    fn renglones(&self) -> Vec<Renglon<'a>> {
        let principales = &self.principales;
        let elegida = principales.cifra_elegida();
        let elegida = elegida.map(|cifra| principales.renglon_de(cifra));
        let datos = principales.datos_sin_la_elegida().into_iter();
        let datos = datos.map(|dato| {
            let rotulo = dato.rotulo(principales.tarjeta.clase);
            dato.renglon(principales, rotulo)
        });
        // En la placa, un fijado puede pasar a principal si se va el que lo era.
        let fijados = self.fijados.iter();
        let fijados = fijados.filter(|fijado| {
            let sensor = &fijado.sensor;
            !principales.es_principal(sensor) && !principales.es_la_elegida(sensor)
        });
        let fijados = fijados.map(|fijado| Renglon {
            rotulo: fijado.nombre(),
            sensor: principales.sensor(&fijado.sensor.id),
            motivo: principales.motivo_de(&fijado.sensor),
        });
        elegida.into_iter().chain(datos).chain(fijados).collect()
    }

    /// El diseño depende del tamaño, nunca del foco: al enfocar cambia solo la luz.
    fn dibujar(&self, buffer: &mut Buffer, lugar: Rect, rotor: &mut Rotor) {
        let area = Self::adentro(lugar);
        let Some((cifra, mut renglones)) = self.separar_la_cifra() else {
            self.sin_cifra(buffer, area);
            return;
        };
        let aire = u16::from(area.height >= 14);
        let reservado = |talla: Talla| self.reservado(&cifra, talla);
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
                let encendido = cifra.renglon.sensor;
                renglones.insert(0, cifra.renglon);
                self.filas_o_cuantas_faltan(buffer, area, &renglones, encendido);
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

    /// Las columnas que ocupan la cifra, su unidad y el cambio.
    fn reservado(&self, cifra: &Cifra, talla: Talla) -> u16 {
        let numero = cifra.vivo.map_or(0, |(sensor, lectura)| {
            self.principales.ancho_reservado(sensor, lectura, talla)
        });
        numero + 8
    }

    /// Lo que va en la cifra y las demás filas. `None` si no hay ninguna Lectura ni una cifra
    /// elegida, o si el Componente no está.
    fn separar_la_cifra(&self) -> Option<(Cifra<'a>, Vec<Renglon<'a>>)> {
        if let Some(elegida) = self.principales.cifra_elegida() {
            let mut renglones = self.renglones();
            let cifra = Cifra {
                renglon: renglones.remove(0),
                falta: None,
                vivo: elegida.sensor.and_then(|s| Some((s, s.lectura?))),
            };
            let presente = self.principales.tarjeta.presente;
            return presente.then_some((cifra, renglones));
        }
        let datos = self.principales.datos();
        let (lugar, sensor, lectura) = primero_vivo(&datos)?;
        let mut renglones = self.renglones();
        let cifra = Cifra {
            renglon: renglones.remove(lugar),
            falta: (lugar > 0).then(|| datos[0].papel),
            vivo: Some((sensor, lectura)),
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

    /// Para un panel angosto: la cifra, la regla y las filas, una debajo de la otra. Si falta
    /// alto, primero se va la regla y después las filas. `lugar` incluye los bordes.
    fn dibujar_angosto(&self, buffer: &mut Buffer, lugar: Rect, rotor: &mut Rotor) {
        let mut area = Self::adentro(lugar);
        let Some((cifra, renglones)) = self.separar_la_cifra() else {
            self.sin_cifra(buffer, area);
            return;
        };
        let filas = renglones.len() as u16;
        let entra = |talla: Talla, abajo: u16| {
            self.reservado(&cifra, talla) <= area.width && talla.alto() + 1 + abajo <= area.height
        };
        let talla = if entra(Talla::MEDIANA, filas + 1) {
            Talla::MEDIANA
        } else if entra(Talla::CHICA, 0) {
            Talla::CHICA
        } else {
            let encendido = cifra.renglon.sensor;
            let mut todas = vec![cifra.renglon];
            todas.extend(renglones);
            self.filas_o_cuantas_faltan(buffer, area, &todas, encendido);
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
    /// regla abajo, de lado a lado. `lugar` incluye los bordes.
    fn dibujar_apaisado(&self, buffer: &mut Buffer, lugar: Rect, rotor: &mut Rotor) {
        let area = Self::adentro(lugar);
        let Some((cifra, renglones)) = self.separar_la_cifra() else {
            self.sin_cifra(buffer, area);
            return;
        };
        let columna = redondear(area.width * 21, 50).max(36);
        let reservado = |talla| self.reservado(&cifra, talla);
        let talla = if area.height >= 7 && reservado(Talla::MEDIANA) <= columna {
            Talla::MEDIANA
        } else if area.height >= 4 && reservado(Talla::CHICA) <= columna {
            Talla::CHICA
        } else {
            let encendido = cifra.renglon.sensor;
            let mut todas = vec![cifra.renglon];
            todas.extend(renglones);
            self.filas_o_cuantas_faltan(buffer, area, &todas, encendido);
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
        let filas = renglones.len() as u16;
        let sube = filas >= talla.alto();
        let mut derecha = Rect {
            x: area.x + columna,
            y: y + u16::from(!sube),
            width: area.width - columna,
            height: alto - u16::from(!sube),
        };
        if filas > alto {
            // Con muchos fijados, las filas mandan sobre la regla.
            derecha.y = area.y;
            derecha.height = area.height;
        } else if regla.y < area.bottom() {
            self.regla(buffer, regla, &cifra);
        }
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
        let Some((sensor, lectura)) = cifra.vivo else {
            let texto = format!("{SIN_VALOR}  {}", cifra.renglon.motivo);
            let texto = acortar(&texto, area.width);
            pon(buffer, area.x, y + 1, &texto, Style::new().fg(TINTA_FRIA));
            return;
        };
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
        let Some(sensor) = cifra.renglon.sensor else {
            return;
        };
        let color = if self.enfocado {
            FOSFORO_VIVO
        } else {
            familia(sensor.tipo).vivo
        };
        self.principales
            .regla_larga(buffer, area, sensor, sensor.lectura, color);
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
