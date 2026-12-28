use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::widgets::{Paragraph, Widget, Wrap};

use crate::acumulado::Acumulado;
use crate::arbol::Arbol;
use crate::colores::{
    CHAPA, FOSFORO_VIVO, GRAFITO, PISTA_CALOR, TINTA_APOYO, TINTA_FRIA, TINTA_MANDO,
};
use crate::fuente::{Componente, ErrorFatal, FuenteDeSensores, Instantanea, Limitacion};
use crate::grande::Grande;
use crate::lienzo::{ancho, pon, pon_a_la_derecha};
use crate::panel_dividido::PanelDividido;
use crate::principales::Contexto;
use crate::tablero::Tablero;
use crate::tarjetas::Tarjetas;
use crate::ventilador::Rotor;

/// Cada cuánto se pide una Instantánea.
const REFRESCO: Duration = Duration::from_secs(1);
/// Cada cuánto se fija si llegó la Instantánea que pidió.
const SONDEO: Duration = Duration::from_millis(50);

/// Lo que dura un aviso si no se toca ninguna tecla.
const DURACION_DEL_AVISO: Duration = Duration::from_millis(3500);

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
    /// Hasta que tenga su propia pantalla, son el Árbol y el Panel dividido.
    Explorador,
}

#[derive(Clone, Copy)]
enum Exploracion {
    Arbol,
    PanelDividido,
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
    /// En la cabecera, hasta la próxima tecla o hasta que venza.
    aviso: Option<Aviso>,
    rotor: Rotor,
    exploracion: Exploracion,
    /// Las dos se actualizan siempre, así cada una vuelve como estaba.
    arbol: Arbol,
    panel_dividido: PanelDividido,
    /// Cuándo se hizo el pedido que la Fuente todavía no respondió.
    pedido_en_curso: Option<Instant>,
    /// `None` hasta la primera respuesta.
    proximo_pedido: Option<Instant>,
}

impl Dashboard {
    /// `escenario` es el nombre de los datos falsos, o `None` si son reales. `hora` da
    /// la del reloj de la PC, que solo se muestra: el ritmo lo marca `avanzar`.
    /// `con_animaciones` es la preferencia de Windows.
    pub fn new(
        fuente: Box<dyn FuenteDeSensores>,
        escenario: Option<String>,
        hora: fn() -> String,
        con_animaciones: bool,
    ) -> Self {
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
            tablero: Tablero::default(),
            grande: Grande::default(),
            aviso: None,
            rotor: Rotor::new(con_animaciones),
            exploracion: Exploracion::Arbol,
            arbol: Arbol::default(),
            panel_dividido: PanelDividido::default(),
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
        self.arbol
            .actualizar(&self.instantanea.componentes, &nueva.componentes);
        self.panel_dividido
            .actualizar(&self.instantanea.componentes, &nueva.componentes);
        self.tarjetas.actualizar(&nueva.componentes);
        self.tablero.actualizar(&self.tarjetas);
        self.acumulado.actualizar(&nueva.componentes, pedido);
        self.leida_a_las = (self.hora)();
        if self.proximo_pedido.is_none() {
            self.medida_desde = self.leida_a_las.clone();
        }
        self.instantanea = nueva;
        self.grande.actualizar(Contexto {
            tarjetas: &self.tarjetas,
            instantanea: &self.instantanea,
            acumulado: &self.acumulado,
        });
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
        match tecla.code {
            KeyCode::Char('q') => return Orden::Salir,
            KeyCode::Char('c' | 'C') if tecla.modifiers.contains(KeyModifiers::CONTROL) => {
                return Orden::Salir;
            }
            _ if self.vista == Vista::Tablero && self.tablero.menu_abierto() => {
                self.tablero.tecla(tecla, &self.tarjetas);
            }
            KeyCode::Char('r') => {
                self.acumulado.reiniciar();
                self.medida_desde = (self.hora)();
            }
            KeyCode::Char('/') => self.vista = Vista::Explorador,
            // Con la lista abierta, vuelve un paso: la cierra.
            KeyCode::Esc if self.vista != Vista::EnGrande || !self.grande.eligiendo() => {
                if self.vista == Vista::EnGrande {
                    self.tablero.enfocar(self.grande.tarjeta);
                }
                self.vista = Vista::Tablero;
            }
            // En el explorador cambia la vista.
            KeyCode::Char('v') if self.vista != Vista::Explorador => {
                let aviso = self.rotor.alternar();
                self.avisar(aviso);
            }
            otra => match self.vista {
                Vista::Tablero => {
                    if let Some(tarjeta) = self.tablero.tecla(tecla, &self.tarjetas) {
                        self.grande = Grande::new(tarjeta);
                        self.vista = Vista::EnGrande;
                    }
                }
                Vista::EnGrande => {
                    let contexto = Contexto {
                        tarjetas: &self.tarjetas,
                        instantanea: &self.instantanea,
                        acumulado: &self.acumulado,
                    };
                    self.grande.tecla(otra, contexto);
                }
                Vista::Explorador => self.explorar(otra),
            },
        }
        if let Some(aviso) = self.tablero.tomar_aviso() {
            self.avisar(aviso);
        }
        Orden::Seguir
    }

    fn explorar(&mut self, tecla: KeyCode) {
        let componentes = &self.instantanea.componentes;
        self.exploracion = match (tecla, self.exploracion) {
            (KeyCode::Char('v'), Exploracion::Arbol) => Exploracion::PanelDividido,
            (KeyCode::Char('v'), Exploracion::PanelDividido) => Exploracion::Arbol,
            (_, actual) => {
                match actual {
                    Exploracion::Arbol => self.arbol.tecla(tecla, componentes),
                    Exploracion::PanelDividido => self.panel_dividido.tecla(tecla, componentes),
                }
                actual
            }
        };
    }

    pub fn dibujar(&mut self, frame: &mut Frame) {
        self.rotor.olvidar();
        let ventana = frame.area();
        let fondo = Style::new().fg(TINTA_FRIA).bg(GRAFITO);
        frame.buffer_mut().set_style(ventana, fondo);
        let banda = Banda::new(&self.instantanea.limitaciones, ventana.width);
        let [cabecera, area_de_la_banda, cuerpo] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(banda.alto()),
            Constraint::Fill(1),
        ])
        .areas(ventana);
        self.cabecera(frame.buffer_mut(), cabecera);
        banda.dibujar(frame.buffer_mut(), area_de_la_banda);
        if self.proximo_pedido.is_none() {
            frame.render_widget("Leyendo los Sensores...", cuerpo);
            return;
        }
        let componentes = &self.instantanea.componentes;
        let contexto = Contexto {
            tarjetas: &self.tarjetas,
            instantanea: &self.instantanea,
            acumulado: &self.acumulado,
        };
        match (self.vista, self.exploracion) {
            (Vista::Tablero, _) => {
                self.tablero
                    .dibujar(frame, cuerpo, contexto, &mut self.rotor);
            }
            (Vista::EnGrande, _) => {
                self.grande.dibujar(
                    frame,
                    cuerpo,
                    contexto,
                    |tarjeta| self.tablero.tiene(tarjeta),
                    &mut self.rotor,
                );
            }
            (Vista::Explorador, Exploracion::Arbol) => {
                self.arbol
                    .dibujar(frame, cuerpo, componentes, &self.acumulado);
            }
            (Vista::Explorador, Exploracion::PanelDividido) => {
                self.panel_dividido
                    .dibujar(frame, cuerpo, componentes, &self.acumulado);
            }
        }
    }

    /// El escenario va primero para que se lea aunque la terminal sea angosta.
    fn cabecera(&self, buffer: &mut Buffer, area: Rect) {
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
        x = pon(buffer, x, y, "PCMonitor", nombre) + 2;
        for (vista, texto) in [
            (Vista::Tablero, "Tablero"),
            (Vista::EnGrande, "En grande"),
            (Vista::Explorador, "Explorador"),
        ] {
            x = if vista == self.vista {
                let estilo = Style::new().fg(TINTA_FRIA).bg(GRAFITO).bold();
                pon(buffer, x, y, &format!("►{texto} "), estilo)
            } else {
                pon(buffer, x, y, &format!(" {texto} "), chapa.fg(TINTA_APOYO))
            } + 1;
        }
        if let Some(Aviso { texto: aviso, .. }) = &self.aviso {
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
        if self.vista == Vista::Explorador {
            return vec![
                "Esc vuelve al tablero    v cambia la vista".into(),
                "Esc vuelve".into(),
            ];
        }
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

    fn alto(&self) -> u16 {
        self.textos.iter().map(|(_, alto)| alto).sum()
    }

    fn dibujar(self, buffer: &mut Buffer, area: Rect) {
        buffer.set_style(area, Style::new().fg(TINTA_MANDO).bg(PISTA_CALOR));
        let marca = Style::new().fg(GRAFITO).bg(FOSFORO_VIVO).bold();
        let mut y = area.y;
        for (texto, alto) in self.textos {
            let renglones = Rect {
                x: area.x + self.sangria,
                y,
                width: area.width.saturating_sub(self.sangria + 1),
                height: alto,
            };
            let renglones = renglones.intersection(area);
            if renglones.is_empty() {
                return;
            }
            pon(buffer, area.x + 1, y, self.marca, marca);
            texto.render(renglones, buffer);
            y += alto;
        }
    }
}
