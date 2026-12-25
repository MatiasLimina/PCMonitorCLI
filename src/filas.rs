//! Las filas `Componente → Tipo de sensor → Sensor` y sus columnas, iguales en
//! las dos vistas.

use ratatui::layout::Constraint;
use ratatui::text::Text;
use ratatui::widgets::{Cell, Row};

use crate::acumulado::{Acumulado, Cambio};
use crate::fuente::{Componente, Id, Sensor, TipoDeSensor};

/// Lo que se muestra donde no hay valor, para distinguirlo de un cero.
const SIN_VALOR: &str = "—";

/// Identidad de una fila. No depende de su posición, así sobrevive a un refresco.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Nodo {
    Componente(Id),
    /// Los Sensores de un Tipo dentro de un Componente.
    Tipo(Id, TipoDeSensor),
    Sensor(Id),
}

pub struct Fila<'a> {
    pub nodo: Nodo,
    pub nivel: usize,
    pub contenido: Contenido<'a>,
}

pub enum Contenido<'a> {
    Rama(&'a str),
    Sensor(&'a Sensor),
}

pub fn nodos(filas: &[Fila]) -> Vec<Nodo> {
    filas.iter().map(|fila| fila.nodo.clone()).collect()
}

/// Agrega la fila del Componente y, si está expandida, lo que tiene adentro.
pub fn agregar_componente<'a>(
    filas: &mut Vec<Fila<'a>>,
    componente: &'a Componente,
    nivel: usize,
    expandida: &impl Fn(&Nodo) -> bool,
) {
    let nodo = Nodo::Componente(componente.id.clone());
    let abierta = expandida(&nodo);
    filas.push(Fila {
        nodo,
        nivel,
        contenido: Contenido::Rama(&componente.nombre),
    });
    if abierta {
        agregar_contenido(filas, componente, nivel + 1, expandida);
    }
}

/// Agrega los Sensores del Componente, por Tipo, y después sus subcomponentes.
pub fn agregar_contenido<'a>(
    filas: &mut Vec<Fila<'a>>,
    componente: &'a Componente,
    nivel: usize,
    expandida: &impl Fn(&Nodo) -> bool,
) {
    for tipo in TipoDeSensor::TODOS {
        let mut sensores = componente
            .sensores
            .iter()
            .filter(|s| s.tipo == tipo)
            .peekable();
        if sensores.peek().is_none() {
            continue;
        }
        let nodo = Nodo::Tipo(componente.id.clone(), tipo);
        let abierta = expandida(&nodo);
        filas.push(Fila {
            nodo,
            nivel,
            contenido: Contenido::Rama(tipo.nombre()),
        });
        if abierta {
            filas.extend(sensores.map(|sensor| Fila {
                nodo: Nodo::Sensor(sensor.id.clone()),
                nivel: nivel + 1,
                contenido: Contenido::Sensor(sensor),
            }));
        }
    }
    for subcomponente in &componente.subcomponentes {
        agregar_componente(filas, subcomponente, nivel, expandida);
    }
}

pub fn anchos(de_valor: u16) -> [Constraint; 5] {
    [
        Constraint::Fill(1),
        Constraint::Length(de_valor),
        // La flecha.
        Constraint::Length(1),
        Constraint::Length(de_valor),
        Constraint::Length(de_valor),
    ]
}

pub enum Celdas {
    /// Una rama: su nombre ocupa todo el ancho.
    Rama(String),
    /// Una por columna: Sensor, Valor, flecha, Mín y Máx.
    Columnas([String; 5]),
}

impl Celdas {
    pub fn encabezado() -> Self {
        Self::Columnas(["Sensor", "Valor", "", "Mín", "Máx"].map(String::from))
    }

    /// `nombre` es el del Sensor, con la sangría de la vista.
    pub fn de_sensor(nombre: String, sensor: &Sensor, acumulado: &Acumulado) -> Self {
        let formatear = |valor: Option<f64>| match valor {
            Some(valor) => sensor.tipo.formatear(valor),
            None => SIN_VALOR.to_string(),
        };
        let flecha = match acumulado.cambio(&sensor.id) {
            Some(Cambio::Subio) => "↑",
            Some(Cambio::Bajo) => "↓",
            None => "",
        };
        let extremos = acumulado.min_max(&sensor.id);
        Self::Columnas([
            nombre,
            formatear(sensor.lectura),
            flecha.into(),
            formatear(extremos.map(|e| e.min)),
            formatear(extremos.map(|e| e.max)),
        ])
    }
}

impl From<Celdas> for Row<'static> {
    fn from(celdas: Celdas) -> Self {
        let [sensor, valor, flecha, min, max] = match celdas {
            Celdas::Rama(nombre) => return Row::new([Cell::new(nombre).column_span(5)]),
            Celdas::Columnas(columnas) => columnas,
        };
        let a_la_derecha = |texto| Text::from(texto).right_aligned();
        Row::new([
            Text::from(sensor),
            a_la_derecha(valor),
            Text::from(flecha),
            a_la_derecha(min),
            a_la_derecha(max),
        ])
    }
}
