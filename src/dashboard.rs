use std::time::{Duration, Instant};

use ratatui::Frame;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::Stylize;
use ratatui::text::{Line, Text};
use ratatui::widgets::{Row, Table};

use crate::fuente::{Componente, ErrorFatal, FuenteDeSensores, Instantanea, Sensor, TipoDeSensor};

/// Cada cuánto se pide una Instantánea.
const REFRESCO: Duration = Duration::from_secs(1);

/// Lo que se muestra donde no hay valor, para distinguirlo de un cero.
const SIN_VALOR: &str = "—";

/// Qué tiene que hacer la app después de una tecla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orden {
    Seguir,
    Salir,
}

pub struct Dashboard {
    fuente: Box<dyn FuenteDeSensores>,
    escenario: Option<String>,
    instantanea: Instantanea,
    /// `None` hasta el primer pedido.
    proximo_pedido: Option<Instant>,
}

impl Dashboard {
    /// `escenario` es el nombre de los datos falsos, o `None` si son reales.
    pub fn new(fuente: Box<dyn FuenteDeSensores>, escenario: Option<String>) -> Self {
        Self {
            fuente,
            escenario,
            instantanea: Instantanea::default(),
            proximo_pedido: None,
        }
    }

    /// Pide una Instantánea si ya le toca.
    pub fn avanzar(&mut self, ahora: Instant) -> Result<(), ErrorFatal> {
        if self.espera(ahora).is_zero() {
            self.instantanea = self.fuente.instantanea()?;
            self.proximo_pedido = Some(ahora + REFRESCO);
        }
        Ok(())
    }

    /// Cuánto falta para el próximo pedido.
    pub fn espera(&self, ahora: Instant) -> Duration {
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
            _ => Orden::Seguir,
        }
    }

    pub fn dibujar(&self, frame: &mut Frame) {
        let [titulo, cuerpo] =
            Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).areas(frame.area());
        frame.render_widget(self.titulo(), titulo);
        frame.render_widget(arbol(&self.instantanea), cuerpo);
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

fn arbol(instantanea: &Instantanea) -> Table<'static> {
    let mut filas = Vec::new();
    for componente in &instantanea.componentes {
        agregar_componente(&mut filas, componente, 0);
    }
    let anchos = [
        Constraint::Fill(1),
        Constraint::Length(12),
        Constraint::Length(12),
        Constraint::Length(12),
    ];
    Table::new(filas, anchos).header(fila_con_valores("Sensor", "Valor", "Mín", "Máx"))
}

fn agregar_componente(filas: &mut Vec<Row<'static>>, componente: &Componente, nivel: usize) {
    filas.push(Row::new([con_sangria(nivel, &componente.nombre)]));
    for tipo in TipoDeSensor::TODOS {
        let mut sensores = componente
            .sensores
            .iter()
            .filter(|s| s.tipo == tipo)
            .peekable();
        if sensores.peek().is_none() {
            continue;
        }
        filas.push(Row::new([con_sangria(nivel + 1, tipo.nombre())]));
        filas.extend(sensores.map(|sensor| fila_de_sensor(sensor, nivel + 2)));
    }
    for subcomponente in &componente.subcomponentes {
        agregar_componente(filas, subcomponente, nivel + 1);
    }
}

fn fila_de_sensor(sensor: &Sensor, nivel: usize) -> Row<'static> {
    let valor = match sensor.lectura {
        Some(lectura) => sensor.tipo.formatear(lectura),
        None => SIN_VALOR.to_string(),
    };
    fila_con_valores(
        &con_sangria(nivel, &sensor.nombre),
        &valor,
        SIN_VALOR,
        SIN_VALOR,
    )
}

fn fila_con_valores(sensor: &str, valor: &str, min: &str, max: &str) -> Row<'static> {
    let a_la_derecha = |texto: &str| Text::from(texto.to_string()).right_aligned();
    Row::new([
        Text::from(sensor.to_string()),
        a_la_derecha(valor),
        a_la_derecha(min),
        a_la_derecha(max),
    ])
}

fn con_sangria(nivel: usize, texto: &str) -> String {
    format!("{}{texto}", "  ".repeat(nivel))
}
