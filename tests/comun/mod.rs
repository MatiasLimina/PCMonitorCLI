//! Lo que comparten los tests del dashboard: la Fuente guionada y la pantalla.

// Cada archivo de tests usa una parte.
#![allow(dead_code)]

use std::collections::VecDeque;

use pcmonitor::dashboard::Dashboard;
use pcmonitor::fuente::{
    ClaseDeComponente, Componente, ErrorFatal, FuenteDeSensores, Id, Instantanea, Sensor,
    TipoDeSensor,
};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// La hora que muestra el dashboard en los tests.
pub const HORA: &str = "17:30:21";

/// Entrega, en orden, lo que escribió el test. `None` es que todavía no hay respuesta.
pub struct FuenteGuionada(pub VecDeque<Option<Result<Instantanea, ErrorFatal>>>);

impl FuenteDeSensores for FuenteGuionada {
    fn instantanea(&mut self) -> Option<Result<Instantanea, ErrorFatal>> {
        self.0.pop_front().expect("el dashboard pidió de más")
    }
}

pub fn dashboard(guion: impl IntoIterator<Item = Result<Instantanea, ErrorFatal>>) -> Dashboard {
    dashboard_con_demoras(guion.into_iter().map(Some))
}

pub fn dashboard_con_demoras(
    guion: impl IntoIterator<Item = Option<Result<Instantanea, ErrorFatal>>>,
) -> Dashboard {
    Dashboard::new(
        Box::new(FuenteGuionada(guion.into_iter().collect())),
        Some("prueba".into()),
        || HORA.into(),
    )
}

pub fn componente(
    nombre: &str,
    sensores: Vec<Sensor>,
    subcomponentes: Vec<Componente>,
) -> Componente {
    Componente {
        id: Id::new(nombre),
        nombre: nombre.into(),
        clase: ClaseDeComponente::Otro,
        sensores,
        subcomponentes,
    }
}

pub fn sensor(nombre: &str, tipo: TipoDeSensor, lectura: Option<f64>) -> Sensor {
    Sensor {
        id: Id::new(format!("{tipo:?}/{nombre}")),
        nombre: nombre.into(),
        tipo,
        papel: None,
        lectura,
    }
}

pub fn instantanea(componentes: Vec<Componente>) -> Instantanea {
    Instantanea {
        componentes,
        limitaciones: vec![],
    }
}

pub fn dibujar(dashboard: &mut Dashboard, ancho: u16, alto: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(ancho, alto)).unwrap();
    terminal.draw(|frame| dashboard.dibujar(frame)).unwrap();
    terminal.backend().buffer().clone()
}

pub fn pantalla(dashboard: &mut Dashboard, ancho: u16, alto: u16) -> Vec<String> {
    dibujar(dashboard, ancho, alto)
        .content
        .chunks(ancho as usize)
        .map(|fila| fila.iter().map(|c| c.symbol()).collect::<String>())
        .map(|fila| fila.trim_end().to_string())
        .collect()
}

pub fn tecla(codigo: KeyCode) -> KeyEvent {
    KeyEvent::new(codigo, KeyModifiers::NONE)
}

pub fn apretar(d: &mut Dashboard, teclas: impl IntoIterator<Item = KeyCode>) {
    for codigo in teclas {
        d.tecla(tecla(codigo));
    }
}
