use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::widgets::{Paragraph, Widget, Wrap};

use crate::acumulado::Acumulado;
use crate::ayuda;
use crate::caracteres::Nivel;
use crate::colores::{
    CHAPA, FOSFORO_VIVO, GRAFITO, PISTA_CALOR, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO,
};
use crate::explorador::{Explorador, Pedido, Raiz};
use crate::fuente::{Componente, ErrorFatal, FuenteDeSensores, Instantanea, Limitacion};
use crate::grande::{self, Grande, Sujeto};
use crate::guardado::{Encontrado, Guardado, Recuerdo};
use crate::lienzo::{acortar, ancho, pon, pon_a_la_derecha};
use crate::marco::{ANCHO_COMPLETO, ANCHO_MINIMO, Marco, entra_todo};
use crate::principales::{Contexto, Eleccion};
use crate::tablero::Tablero;
use crate::tarjetas::{Tarjeta, Tarjetas};
use crate::ventilador::Rotor;

/// Cada cuánto se pide una Instantánea.
const REFRESCO: Duration = Duration::from_secs(1);
/// Cada cuánto se fija si llegó la Instantánea que pidió.
const SONDEO: Duration = Duration::from_millis(50);

/// Lo que dura un aviso si no se toca ninguna tecla.
const DURACION_DEL_AVISO: Duration = Duration::from_millis(3500);

/// Con menos alto, el renglón de la cabecera es para una Lectura.
const ALTO_CON_CABECERA: u16 = 3;
/// Lo que las Limitaciones completas le tienen que dejar al resto. Si no, se resumen.
const ALTO_DEL_CUERPO: u16 = 14;
/// Lo mismo desde 80x24: un panel, las teclas y las tarjetas.
const ALTO_MINIMO_DEL_CUERPO: u16 = 7;
/// Con menos ancho, la marca de las Limitaciones no va al lado de la Lectura.
const ANCHO_CON_MARCA: u16 = 12;

/// Qué tiene que hacer la app después de una tecla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orden {
    Seguir,
    Salir,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Vista {
    Tablero,
    EnGrande,
    Explorador,
}

/// Qué pasó con la última tecla.
struct Aviso {
    texto: String,
    /// `None` hasta que el reloj avanza por primera vez.
    desde: Option<Instant>,
}

pub struct Dashboard {
    fuente: Box<dyn FuenteDeSensores>,
    escenario: Option<String>,
    instantanea: Instantanea,
    acumulado: Acumulado,
    /// La hora del reloj de la PC, para mostrar.
    hora: fn() -> String,
    /// Cuándo llegó la última Instantánea.
    leida_a_las: String,
    /// Desde cuándo valen el Mín y el Máx.
    medida_desde: String,
    vista: Vista,
    /// Un Componente conserva la suya, y su número, hasta cerrar la app.
    tarjetas: Tarjetas,
    tablero: Tablero,
    grande: Grande,
    /// Desde dónde se abrió la vista en grande: ahí vuelve `Esc`.
    vista_anterior: Vista,
    explorador: Explorador,
    /// La ayuda, si está abierta. Tapa la vista.
    ayuda: Option<ayuda::Abierta>,
    /// En la cabecera, hasta la próxima tecla o hasta que venza.
    aviso: Option<Aviso>,
    rotor: Rotor,
    nivel: Nivel,
    recuerdo: Recuerdo,
    /// Qué pasó con lo guardado. Espera a la primera Instantánea, que puede tardar más de
    /// lo que dura un aviso.
    aviso_al_abrir: Option<&'static str>,
    /// Cuándo se hizo el pedido que la Fuente todavía no respondió.
    pedido_en_curso: Option<Instant>,
    /// `None` hasta la primera respuesta.
    proximo_pedido: Option<Instant>,
}

impl Dashboard {
    /// `escenario` es el nombre de los datos falsos, o `None` si son reales. `hora` da
    /// la del reloj de la PC, que solo se muestra: el ritmo lo marca `avanzar`.
    /// `con_animaciones` es la preferencia de Windows. En `guardado` se recuerdan el
    /// acomodo y el nivel de caracteres; con datos falsos no se usa.
    pub fn new(
        fuente: Box<dyn FuenteDeSensores>,
        escenario: Option<String>,
        hora: fn() -> String,
        con_animaciones: bool,
        guardado: Option<Box<dyn Guardado>>,
    ) -> Self {
        let Encontrado {
            recuerdo,
            acomodo,
            aviso,
        } = Recuerdo::abrir(guardado.filter(|_| escenario.is_none()));
        let nivel = acomodo.as_ref().map(|a| a.nivel).unwrap_or_default();
        Self {
            fuente,
            escenario,
            instantanea: Instantanea::default(),
            acumulado: Acumulado::default(),
            hora,
            leida_a_las: String::new(),
            medida_desde: String::new(),
            vista: Vista::Tablero,
            tarjetas: Tarjetas::default(),
            tablero: acomodo.map_or_else(Tablero::default, Tablero::from),
            grande: Grande::new(Sujeto::Tarjeta(0)),
            vista_anterior: Vista::Tablero,
            explorador: Explorador::default(),
            ayuda: None,
            aviso: None,
            rotor: Rotor::new(con_animaciones),
            nivel,
            recuerdo,
            aviso_al_abrir: aviso,
            pedido_en_curso: None,
            proximo_pedido: None,
        }
    }

    /// Pide una Instantánea si ya le toca, o se fija si llegó la que pidió. No
    /// espera a la Fuente, así el teclado anda siempre.
    pub fn avanzar(&mut self, ahora: Instant) -> Result<(), ErrorFatal> {
        self.vencer_aviso(ahora);
        self.rotor.avanzar(ahora);
        if self.pedido_en_curso.is_none() && !self.falta_para_el_pedido(ahora).is_zero() {
            return Ok(());
        }
        let pedido = *self.pedido_en_curso.get_or_insert(ahora);
        let Some(respuesta) = self.fuente.instantanea() else {
            return Ok(());
        };
        let nueva = respuesta?;
        self.tarjetas.actualizar(&nueva.componentes);
        self.acumulado.actualizar(&nueva.componentes, pedido);
        self.leida_a_las = (self.hora)();
        if self.proximo_pedido.is_none() {
            self.medida_desde = self.leida_a_las.clone();
        }
        self.instantanea = nueva;
        let elegidas = self.tablero.elegidas().clone();
        let contexto = Contexto {
            tarjetas: &self.tarjetas,
            instantanea: &self.instantanea,
            acumulado: &self.acumulado,
            elegidas: &elegidas,
            nivel: self.nivel,
        };
        self.grande.actualizar(contexto);
        self.explorador.actualizar(&contexto);
        self.tablero.actualizar(&contexto);
        if let Some(aviso) = self.aviso_al_abrir.take() {
            self.avisar(aviso);
        }
        self.recordar();
        self.pedido_en_curso = None;
        self.proximo_pedido = Some(pedido + REFRESCO);
        Ok(())
    }

    /// Saca el aviso si ya estuvo a la vista lo suficiente.
    fn vencer_aviso(&mut self, ahora: Instant) {
        if let Some(aviso) = &mut self.aviso {
            let desde = *aviso.desde.get_or_insert(ahora);
            if ahora.saturating_duration_since(desde) >= DURACION_DEL_AVISO {
                self.aviso = None;
            }
        }
    }

    fn avisar(&mut self, texto: impl Into<String>) {
        self.aviso = Some(Aviso {
            texto: texto.into(),
            desde: None,
        });
    }

    /// Guarda el acomodo y el nivel de caracteres, si algo cambió.
    fn recordar(&mut self) {
        if let Some(acomodo) = self.tablero.tomar_para_guardar(&self.tarjetas, self.nivel)
            && self.recuerdo.guardar(&acomodo).is_err()
        {
            self.avisar("No se pudo guardar el acomodo: se pierde al cerrar");
        }
    }

    /// Cuánto falta para que haya que volver a llamar a `avanzar` y a dibujar.
    pub fn espera(&self, ahora: Instant) -> Duration {
        let pedido = self.falta_para_el_pedido(ahora);
        let cuadro = self.rotor.espera(ahora);
        cuadro.map_or(pedido, |cuadro| cuadro.min(pedido))
    }

    /// Cuánto falta para pedir una Instantánea, o para fijarse si llegó.
    fn falta_para_el_pedido(&self, ahora: Instant) -> Duration {
        if self.pedido_en_curso.is_some() {
            return SONDEO;
        }
        self.proximo_pedido.map_or(Duration::ZERO, |pedido| {
            pedido.saturating_duration_since(ahora)
        })
    }

    pub fn tecla(&mut self, tecla: KeyEvent) -> Orden {
        // Windows también avisa cuando se suelta una tecla.
        if tecla.is_release() {
            return Orden::Seguir;
        }
        self.aviso = None;
        let elegidas = self.tablero.elegidas().clone();
        let contexto = Contexto {
            tarjetas: &self.tarjetas,
            instantanea: &self.instantanea,
            acumulado: &self.acumulado,
            elegidas: &elegidas,
            nivel: self.nivel,
        };
        let escribiendo = self.vista == Vista::Explorador && self.explorador.escribiendo();
        match tecla.code {
            KeyCode::Char('c' | 'C') if tecla.modifiers.contains(KeyModifiers::CONTROL) => {
                return Orden::Salir;
            }
            _ if escribiendo => self.explorar(tecla),
            KeyCode::Char('q') => return Orden::Salir,
            _ if self.vista == Vista::Tablero && self.tablero.menu_abierto() => {
                self.tablero.tecla(tecla, &contexto);
            }
            // Lo que hay detrás no cambia. `g` sí: acá la descubre quien ve cuadraditos.
            otra if self.ayuda.is_some() && otra != KeyCode::Char('g') => {
                if matches!(otra, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('?')) {
                    self.ayuda = None;
                } else if let Some(ayuda) = &mut self.ayuda {
                    ayuda.tecla(otra);
                }
            }
            KeyCode::Char('?') => self.ayuda = Some(ayuda::Abierta::default()),
            KeyCode::Char('r') => {
                self.acumulado.reiniciar();
                self.medida_desde = (self.hora)();
            }
            KeyCode::Char('g') => {
                self.nivel = self.nivel.siguiente();
                self.avisar(self.nivel.aviso());
                self.tablero.anotar_cambio();
            }
            _ if self.vista == Vista::Explorador => self.explorar(tecla),
            KeyCode::Char('/') => {
                if let (Vista::EnGrande, Some(tarjeta)) =
                    (self.vista, self.grande.sujeto.posicion())
                {
                    self.tablero.enfocar(tarjeta);
                }
                self.vista = Vista::Explorador;
                self.explorador.abrir(&contexto);
            }
            KeyCode::Char('v') => {
                let aviso = self.rotor.alternar();
                self.avisar(aviso);
            }
            // Con la lista abierta, la cierra.
            KeyCode::Esc if self.vista == Vista::EnGrande && !self.grande.eligiendo() => {
                self.vista = self.vista_anterior;
                if let Some(tarjeta) = self.grande.sujeto.posicion() {
                    self.tablero.enfocar(tarjeta);
                }
            }
            // Todavía no se ve qué se estaría cambiando.
            _ if self.proximo_pedido.is_none() => {}
            _ if self.vista == Vista::Tablero => {
                if let Some(tarjeta) = self.tablero.tecla(tecla, &contexto) {
                    self.agrandar(Grande::new(Sujeto::Tarjeta(tarjeta)));
                }
            }
            otra => {
                let pedido = self.grande.tecla(otra, contexto);
                match (pedido, &self.grande.sujeto) {
                    (None, _) => {}
                    (Some(grande::Pedido::Fijar(eleccion)), Sujeto::Tarjeta(tarjeta)) => {
                        self.tablero.fijar(*tarjeta, eleccion, &contexto);
                    }
                    (Some(grande::Pedido::Cifra(elegida)), Sujeto::Tarjeta(tarjeta)) => {
                        let tarjetas = contexto.tarjetas;
                        self.tablero.elegir_cifra(*tarjeta, elegida, tarjetas);
                    }
                    (Some(_), Sujeto::SinTarjeta(tarjeta)) => {
                        let aviso = sin_panel(&tarjeta.nombre);
                        self.avisar(aviso);
                    }
                }
            }
        }
        if let Some(aviso) = self.tablero.tomar_aviso() {
            self.avisar(aviso);
        }
        // Antes de la primera Instantánea falta ubicar los paneles.
        if self.proximo_pedido.is_some() {
            self.recordar();
        }
        Orden::Seguir
    }

    fn agrandar(&mut self, grande: Grande) {
        self.grande = grande;
        self.vista_anterior = self.vista;
        self.vista = Vista::EnGrande;
    }

    fn explorar(&mut self, tecla: KeyEvent) {
        let elegidas = self.tablero.elegidas().clone();
        let contexto = Contexto {
            tarjetas: &self.tarjetas,
            instantanea: &self.instantanea,
            acumulado: &self.acumulado,
            elegidas: &elegidas,
            nivel: self.nivel,
        };
        let componente = |id| {
            let mut todos = contexto.instantanea.componentes.iter();
            todos.find(|componente| componente.id == id)
        };
        match self.explorador.tecla(tecla, &contexto) {
            None => {}
            Some(Pedido::Volver) => self.vista = Vista::Tablero,
            Some(Pedido::Agrandar(de, sensor)) => {
                let sujeto = match de {
                    Raiz::Tarjeta(tarjeta) => Some(Sujeto::Tarjeta(tarjeta)),
                    Raiz::SinTarjeta(id) => {
                        componente(id).map(Tarjeta::new).map(Sujeto::SinTarjeta)
                    }
                };
                if let Some(sujeto) = sujeto {
                    self.agrandar(Grande::con_sensor(sujeto, sensor, contexto));
                }
            }
            Some(Pedido::Fijar(Raiz::Tarjeta(tarjeta), sensor)) => {
                let eleccion = Eleccion::new(&contexto.principales(tarjeta), sensor);
                self.tablero.fijar(tarjeta, eleccion, &contexto);
            }
            Some(Pedido::Fijar(Raiz::SinTarjeta(id), _)) => {
                if let Some(componente) = componente(id) {
                    self.avisar(sin_panel(componente.nombre.trim()));
                }
            }
        }
    }

    pub fn dibujar(&mut self, frame: &mut Frame) {
        self.dibujar_todo(frame);
        self.nivel.adaptar(frame.buffer_mut());
    }

    fn dibujar_todo(&mut self, frame: &mut Frame) {
        self.rotor.olvidar();
        let ventana = frame.area();
        let fondo = Style::new().fg(TINTA_FRIA).bg(GRAFITO);
        frame.buffer_mut().set_style(ventana, fondo);
        // Que los datos son falsos se dice siempre.
        let con_cabecera = ventana.height >= ALTO_CON_CABECERA || self.escenario.is_some();
        let alto_de_la_cabecera = u16::from(con_cabecera);
        let libre = ventana.height.saturating_sub(alto_de_la_cabecera);
        let limitaciones = &self.instantanea.limitaciones;
        let mut banda = Banda::new(limitaciones, ventana.width);
        let del_cuerpo = if entra_todo(ventana) {
            ALTO_MINIMO_DEL_CUERPO
        } else {
            ALTO_DEL_CUERPO
        };
        if libre < banda.alto().saturating_add(del_cuerpo) {
            banda = Banda::resumida(limitaciones, ventana.width);
        }
        // Si queda un solo renglón, es para la Lectura.
        let alto_de_la_banda = if libre > 1 { banda.alto() } else { 0 };
        let [cabecera, area_de_la_banda, mut cuerpo] =
            repartir(ventana, alto_de_la_cabecera, alto_de_la_banda);
        self.cabecera(frame.buffer_mut(), cabecera);
        let sin_banda = !limitaciones.is_empty() && alto_de_la_banda == 0;
        banda.dibujar(frame.buffer_mut(), area_de_la_banda);
        if sin_banda && cuerpo.height > 0 && cuerpo.width >= ANCHO_CON_MARCA {
            pon(frame.buffer_mut(), cuerpo.x, cuerpo.y, "!", Banda::marca());
            cuerpo.x += 2;
            cuerpo.width -= 2;
        }
        if self.proximo_pedido.is_none() {
            frame.render_widget("Leyendo los Sensores...", cuerpo);
        } else {
            self.dibujar_vista(frame, cuerpo);
        }
        if let Some(ayuda) = &mut self.ayuda {
            // El ventilador puede quedar tapado, así que no se anima.
            self.rotor.olvidar();
            let marco = Marco::new(ventana, cuerpo, &self.tarjetas);
            ayuda.dibujar(frame.buffer_mut(), cabecera.bottom(), cuerpo, &marco);
        }
    }

    fn dibujar_vista(&mut self, frame: &mut Frame, cuerpo: Rect) {
        let ventana = frame.area();
        let elegidas = self.tablero.elegidas().clone();
        let contexto = Contexto {
            tarjetas: &self.tarjetas,
            instantanea: &self.instantanea,
            acumulado: &self.acumulado,
            elegidas: &elegidas,
            nivel: self.nivel,
        };
        self.tablero.medir(ventana, cuerpo, &self.tarjetas);
        match self.vista {
            Vista::Tablero => {
                self.tablero
                    .dibujar(frame, cuerpo, contexto, &mut self.rotor);
            }
            Vista::EnGrande => {
                self.grande.dibujar(
                    frame,
                    cuerpo,
                    contexto,
                    &self.tablero,
                    self.vista_anterior == Vista::Explorador,
                    &mut self.rotor,
                );
            }
            Vista::Explorador => {
                self.explorador
                    .dibujar(frame, cuerpo, &contexto, &self.tablero);
            }
        }
    }

    /// El escenario va primero para que se lea aunque la terminal sea angosta.
    fn cabecera(&self, buffer: &mut Buffer, area: Rect) {
        if area.is_empty() {
            return;
        }
        let y = area.y;
        let chapa = Style::new().bg(CHAPA);
        let nombre = chapa.fg(TINTA_MANDO).bold();
        buffer.set_style(area, chapa);
        let mut x = area.x + 1;
        if let Some(escenario) = &self.escenario {
            let texto = format!(" DATOS FALSOS: {escenario} ");
            let estilo = Style::new().fg(GRAFITO).bg(TINTA_MANDO).bold();
            x = pon(buffer, x, y, &texto, estilo) + 1;
        }
        let mut vistas = vec![
            (Vista::Tablero, "Tablero"),
            (Vista::EnGrande, "En grande"),
            (Vista::Explorador, "Explorador"),
        ];
        let pestanas: u16 = vistas.iter().map(|(_, texto)| ancho(texto) + 2).sum();
        let titulo = ancho("PCMonitor") + 2;
        if area.width >= ANCHO_MINIMO || x + titulo + pestanas <= area.right() {
            x = pon(buffer, x, y, "PCMonitor", nombre) + 2;
        } else {
            // Queda la de la vista en la que se está, si entra.
            let entra = |texto: &str| x + ancho(texto) + 2 <= area.right();
            vistas.retain(|(vista, texto)| *vista == self.vista && entra(texto));
        }
        for (vista, texto) in vistas {
            x = if vista == self.vista {
                let estilo = Style::new().fg(TINTA_FRIA).bg(GRAFITO).bold();
                pon(buffer, x, y, &format!("►{texto} "), estilo)
            } else {
                pon(buffer, x, y, &format!(" {texto} "), chapa.fg(TINTA_APOYO))
            } + u16::from(area.width >= ANCHO_COMPLETO);
        }
        if let Some(Aviso { texto: aviso, .. }) = &self.aviso {
            let aviso = &acortar(aviso, area.width.saturating_sub(2));
            // Manda sobre las pestañas si la ventana es angosta.
            if x + ancho(aviso) + 2 > area.right() {
                pon(buffer, area.x, y, &" ".repeat(area.width.into()), chapa);
            }
            pon_a_la_derecha(buffer, area.right() - 1, y, aviso, nombre);
            return;
        }
        // Lo más completo que entre.
        let entra = |texto: &String| x + ancho(texto) + 2 <= area.right();
        if let Some(texto) = self.estado().into_iter().find(entra) {
            pon_a_la_derecha(buffer, area.right() - 1, y, &texto, chapa.fg(TINTA_APOYO));
        }
    }

    /// Lo que dice la cabecera a la derecha, de lo más largo a lo más corto.
    fn estado(&self) -> Vec<String> {
        if self.proximo_pedido.is_none() {
            return vec![];
        }
        let sensores = format!("{} Sensores", contar(&self.instantanea.componentes));
        let leida = format!("Instantánea {}", self.leida_a_las);
        let desde = format!("Mín/Máx desde {}", self.medida_desde);
        vec![
            format!("{sensores}    {desde}    {leida}"),
            format!("{sensores}  {leida}"),
            leida,
        ]
    }
}

/// La cabecera, las Limitaciones y el resto.
fn repartir(ventana: Rect, alto_de_la_cabecera: u16, alto_de_la_banda: u16) -> [Rect; 3] {
    let partes = [
        Constraint::Length(alto_de_la_cabecera),
        Constraint::Length(alto_de_la_banda),
        Constraint::Fill(1),
    ];
    Layout::vertical(partes).areas(ventana)
}

/// Por qué no se fija un Sensor de un Componente de clase "Otro".
fn sin_panel(componente: &str) -> String {
    format!("{componente} no tiene panel donde fijarlo")
}

/// Los Sensores de esos Componentes y de sus subcomponentes.
fn contar(componentes: &[Componente]) -> usize {
    let cantidad = |c: &Componente| c.sensores.len() + contar(&c.subcomponentes);
    componentes.iter().map(cantidad).sum()
}

/// Las Limitaciones vigentes, fijas arriba.
struct Banda {
    /// El texto de cada una y cuántas filas ocupa.
    textos: Vec<(Paragraph<'static>, u16)>,
    /// Muestra dónde empieza cada una.
    marca: &'static str,
    /// Dónde empieza el texto.
    sangria: u16,
}

impl Banda {
    /// Una por Limitación, con `sin_admin` primero.
    fn new(limitaciones: &[Limitacion], columnas: u16) -> Self {
        let (marca, sangria) = if columnas >= 60 {
            (" Limitación ", 14)
        } else {
            ("!", 3)
        };
        let mut limitaciones: Vec<_> = limitaciones.iter().collect();
        limitaciones.sort_by_key(|limitacion| limitacion.codigo != Limitacion::SIN_ADMIN);
        let textos = limitaciones.into_iter().map(|limitacion| {
            let texto = Paragraph::new(limitacion.texto.clone()).wrap(Wrap { trim: true });
            let alto = texto.line_count(columnas.saturating_sub(sangria + 1).max(1));
            (texto, alto as u16)
        });
        Self {
            textos: textos.collect(),
            marca,
            sangria,
        }
    }

    /// Todas en un renglón: el texto más completo que entre.
    fn resumida(limitaciones: &[Limitacion], columnas: u16) -> Self {
        let sangria = 3;
        let mut resumen = Self {
            textos: vec![],
            marca: "!",
            sangria,
        };
        if limitaciones.is_empty() {
            return resumen;
        }
        let nombre = if limitaciones.len() == 1 {
            "Limitación"
        } else {
            "Limitaciones"
        };
        let codigos = limitaciones.iter().map(|l| l.codigo.as_str());
        let mut codigos: Vec<_> = codigos.collect();
        codigos.sort_by_key(|codigo| *codigo != Limitacion::SIN_ADMIN);
        let causas = codigos.into_iter().map(Limitacion::resumen_de);
        // Si no conoce alguna, solo las cuenta.
        let causas = causas.collect::<Option<Vec<_>>>().map(|c| c.join(", "));
        let mut opciones = Vec::from_iter(causas.clone().map(|c| format!("{nombre}: {c}")));
        opciones.extend(causas);
        opciones.push(format!("{} {nombre}", limitaciones.len()));
        opciones.push(limitaciones.len().to_string());
        let entra = |texto: &String| ancho(texto) + sangria < columnas;
        let texto = opciones.into_iter().find(entra).unwrap_or_default();
        resumen.textos = vec![(Paragraph::new(texto), 1)];
        resumen
    }

    fn marca() -> Style {
        Style::new().fg(GRAFITO).bg(FOSFORO_VIVO).bold()
    }

    fn alto(&self) -> u16 {
        self.textos.iter().map(|(_, alto)| alto).sum()
    }

    fn dibujar(self, buffer: &mut Buffer, area: Rect) {
        buffer.set_style(area, Style::new().fg(TINTA_MANDO).bg(PISTA_CALOR));
        let mut y = area.y;
        for (texto, alto) in self.textos {
            let renglones = Rect {
                x: area.x + self.sangria,
                y,
                width: area.width.saturating_sub(self.sangria + 1),
                height: alto,
            };
            let renglones = renglones.intersection(area);
            if y >= area.bottom() {
                return;
            }
            pon(buffer, area.x + 1, y, self.marca, Self::marca());
            texto.render(renglones, buffer);
            y += alto;
        }
    }
}
