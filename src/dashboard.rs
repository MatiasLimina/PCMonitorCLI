use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::Stylize;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Wrap};

use crate::acumulado::Acumulado;
use crate::arbol::Arbol;
use crate::fuente::{ErrorFatal, FuenteDeSensores, Instantanea, Limitacion};
use crate::panel_dividido::PanelDividido;

/// Cada cuánto se pide una Instantánea.
const REFRESCO: Duration = Duration::from_secs(1);
/// Cada cuánto se fija si llegó la Instantánea que pidió.
const SONDEO: Duration = Duration::from_millis(50);

/// Qué tiene que hacer la app después de una tecla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orden {
    Seguir,
    Salir,
}

#[derive(Clone, Copy)]
enum Vista {
    Arbol,
    PanelDividido,
}

pub struct Dashboard {
    fuente: Box<dyn FuenteDeSensores>,
    escenario: Option<String>,
    instantanea: Instantanea,
    acumulado: Acumulado,
    vista: Vista,
    /// Las dos vistas se actualizan siempre, así cada una vuelve como estaba.
    arbol: Arbol,
    panel_dividido: PanelDividido,
    /// Cuándo se hizo el pedido que la Fuente todavía no respondió.
    pedido_en_curso: Option<Instant>,
    /// `None` hasta la primera respuesta.
    proximo_pedido: Option<Instant>,
}

impl Dashboard {
    /// `escenario` es el nombre de los datos falsos, o `None` si son reales.
    pub fn new(fuente: Box<dyn FuenteDeSensores>, escenario: Option<String>) -> Self {
        Self {
            fuente,
            escenario,
            instantanea: Instantanea::default(),
            acumulado: Acumulado::default(),
            vista: Vista::Arbol,
            arbol: Arbol::default(),
            panel_dividido: PanelDividido::default(),
            pedido_en_curso: None,
            proximo_pedido: None,
        }
    }

    /// Pide una Instantánea si ya le toca, o se fija si llegó la que pidió. No
    /// espera a la Fuente, así el teclado anda siempre.
    pub fn avanzar(&mut self, ahora: Instant) -> Result<(), ErrorFatal> {
        if self.pedido_en_curso.is_none() && !self.espera(ahora).is_zero() {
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
        self.acumulado.actualizar(&nueva.componentes);
        self.instantanea = nueva;
        self.pedido_en_curso = None;
        self.proximo_pedido = Some(pedido + REFRESCO);
        Ok(())
    }

    /// Cuánto falta para que haya que volver a llamar a `avanzar`.
    pub fn espera(&self, ahora: Instant) -> Duration {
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
        match tecla.code {
            KeyCode::Char('q') | KeyCode::Esc => Orden::Salir,
            KeyCode::Char('c' | 'C') if tecla.modifiers.contains(KeyModifiers::CONTROL) => {
                Orden::Salir
            }
            KeyCode::Char('r') => {
                self.acumulado.reiniciar();
                Orden::Seguir
            }
            KeyCode::Char('v') => {
                self.vista = match self.vista {
                    Vista::Arbol => Vista::PanelDividido,
                    Vista::PanelDividido => Vista::Arbol,
                };
                Orden::Seguir
            }
            otra => {
                let componentes = &self.instantanea.componentes;
                match self.vista {
                    Vista::Arbol => self.arbol.tecla(otra, componentes),
                    Vista::PanelDividido => self.panel_dividido.tecla(otra, componentes),
                }
                Orden::Seguir
            }
        }
    }

    pub fn dibujar(&mut self, frame: &mut Frame) {
        let banner = self.banner();
        let alto = banner.line_count(frame.area().width) as u16;
        let [titulo, area_banner, cuerpo] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(alto),
            Constraint::Fill(1),
        ])
        .areas(frame.area());
        frame.render_widget(self.titulo(), titulo);
        frame.render_widget(banner, area_banner);
        if self.proximo_pedido.is_none() {
            frame.render_widget("Leyendo los Sensores...", cuerpo);
            return;
        }
        let componentes = &self.instantanea.componentes;
        match self.vista {
            Vista::Arbol => self
                .arbol
                .dibujar(frame, cuerpo, componentes, &self.acumulado),
            Vista::PanelDividido => {
                self.panel_dividido
                    .dibujar(frame, cuerpo, componentes, &self.acumulado);
            }
        }
    }

    /// Una línea por Limitación, con `sin_admin` primero. La marca muestra dónde
    /// empieza cada una.
    fn banner(&self) -> Paragraph<'static> {
        let mut limitaciones: Vec<_> = self.instantanea.limitaciones.iter().collect();
        limitaciones.sort_by_key(|limitacion| limitacion.codigo != Limitacion::SIN_ADMIN);
        let lineas = limitaciones
            .into_iter()
            .map(|limitacion| Line::from(format!("! {}", limitacion.texto)));
        Paragraph::new(lineas.collect::<Vec<_>>())
            .wrap(Wrap { trim: true })
            .yellow()
    }

    /// El escenario va primero para que se lea aunque la terminal sea angosta.
    fn titulo(&self) -> Line<'static> {
        match &self.escenario {
            Some(nombre) => Line::from(vec![
                format!("DATOS FALSOS: {nombre}").bold().reversed(),
                " · PCMonitor".into(),
            ]),
            None => Line::from("PCMonitor"),
        }
    }
}
