//! Vista Árbol: `Componente → Tipo de sensor → Sensor`.

use std::collections::HashMap;

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::{Constraint, Rect};
use ratatui::style::Style;
use ratatui::text::Text;
use ratatui::widgets::{Row, Table, TableState};

use crate::acumulado::{Acumulado, Cambio};
use crate::fuente::{Componente, Id, Sensor, TipoDeSensor};

/// Lo que se muestra donde no hay valor, para distinguirlo de un cero.
const SIN_VALOR: &str = "—";

const ALTO_ENCABEZADO: u16 = 1;

/// Identidad de una fila. No depende de su posición, así sobrevive a un refresco.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Nodo {
    Componente(Id),
    /// Los Sensores de un Tipo dentro de un Componente.
    Tipo(Id, TipoDeSensor),
    Sensor(Id),
}

/// Qué ramas están abiertas y dónde está parado el usuario.
#[derive(Default)]
pub struct Arbol {
    /// Si cada rama vista hasta ahora está expandida. Las que desaparecen quedan,
    /// para volver como estaban.
    ramas: HashMap<Nodo, bool>,
    /// `None` si no hay filas.
    seleccion: Option<Nodo>,
    /// Primera fila en pantalla.
    desplazamiento: usize,
    /// Cuántas filas entraron en el último dibujo.
    alto: usize,
}

impl Arbol {
    /// Incorpora los Componentes de una Instantánea nueva.
    pub fn actualizar(&mut self, anteriores: &[Componente], nuevos: &[Componente]) {
        let filas_anteriores = self.filas(anteriores);
        for componente in nuevos {
            self.registrar(componente);
        }
        let filas = self.filas(nuevos);
        if self.posicion(&filas).is_some() {
            return;
        }
        // Lo seleccionado ya no está: pasa a la fila más cercana que siga,
        // primero hacia abajo y después hacia arriba.
        let actual = self.posicion(&filas_anteriores).unwrap_or(0);
        let (arriba, abajo) = filas_anteriores.split_at(actual);
        let cercana = abajo
            .iter()
            .chain(arriba.iter().rev())
            .find(|anterior| filas.iter().any(|fila| fila.nodo == anterior.nodo));
        self.seleccion = cercana.or(filas.first()).map(|fila| fila.nodo.clone());
    }

    pub fn tecla(&mut self, tecla: KeyCode, componentes: &[Componente]) {
        match tecla {
            KeyCode::Up | KeyCode::Char('k') => self.subir(1, componentes),
            KeyCode::Down | KeyCode::Char('j') => self.bajar(1, componentes),
            KeyCode::PageUp => {
                self.desplazamiento = self.desplazamiento.saturating_sub(self.alto);
                self.subir(self.alto, componentes);
            }
            KeyCode::PageDown => {
                self.desplazamiento += self.alto;
                self.bajar(self.alto, componentes);
            }
            KeyCode::Home | KeyCode::Char('g') => self.subir(usize::MAX, componentes),
            KeyCode::End | KeyCode::Char('G') => self.bajar(usize::MAX, componentes),
            KeyCode::Char('e') => self.ramas.values_mut().for_each(|r| *r = true),
            KeyCode::Char('c') => {
                // Lo único que queda a la vista son las raíces.
                while self.subir_al_padre(componentes) {}
                self.ramas.values_mut().for_each(|r| *r = false);
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                if let Some(expandida) = self.rama_seleccionada() {
                    *expandida = !*expandida;
                }
            }
            KeyCode::Right => {
                if let Some(expandida) = self.rama_seleccionada() {
                    *expandida = true;
                }
            }
            KeyCode::Left => match self.rama_seleccionada() {
                Some(expandida @ true) => *expandida = false,
                _ => {
                    self.subir_al_padre(componentes);
                }
            },
            _ => {}
        }
    }

    pub fn dibujar(
        &mut self,
        frame: &mut Frame,
        area: Rect,
        componentes: &[Componente],
        acumulado: &Acumulado,
    ) {
        let filas = self.filas(componentes);
        let anchos = [
            Constraint::Fill(1),
            Constraint::Length(12),
            // La flecha.
            Constraint::Length(1),
            Constraint::Length(12),
            Constraint::Length(12),
        ];
        let dibujadas = filas.iter().map(|fila| self.dibujar_fila(fila, acumulado));
        let tabla = Table::new(dibujadas, anchos)
            .header(fila_con_valores("Sensor", "Valor", "", "Mín", "Máx"))
            .row_highlight_style(Style::new().reversed())
            .highlight_symbol("> ");

        let alto = usize::from(area.height.saturating_sub(ALTO_ENCABEZADO));
        // Si hay filas para llenar la pantalla, no deja lugar vacío abajo.
        let tope = filas.len().saturating_sub(alto);
        let mut estado = TableState::new()
            .with_offset(self.desplazamiento.min(tope))
            .with_selected(self.posicion(&filas));
        // La tabla corre el desplazamiento si la selección quedaba afuera.
        frame.render_stateful_widget(tabla, area, &mut estado);
        self.desplazamiento = estado.offset();
        self.alto = alto;
    }

    /// `None` si la selección es un Sensor o no hay.
    fn rama_seleccionada(&mut self) -> Option<&mut bool> {
        self.ramas.get_mut(self.seleccion.as_ref()?)
    }

    /// Devuelve si había un padre.
    fn subir_al_padre(&mut self, componentes: &[Componente]) -> bool {
        let filas = self.filas(componentes);
        let padre = self.posicion(&filas).and_then(|actual| {
            // Las filas van en profundidad: el padre es la anterior menos anidada.
            let nivel = filas[actual].nivel;
            filas[..actual].iter().rfind(|fila| fila.nivel < nivel)
        });
        match padre.map(|fila| fila.nodo.clone()) {
            Some(nodo) => {
                self.seleccion = Some(nodo);
                true
            }
            None => false,
        }
    }

    fn posicion(&self, filas: &[Fila]) -> Option<usize> {
        let seleccion = self.seleccion.as_ref()?;
        filas.iter().position(|fila| fila.nodo == *seleccion)
    }

    fn subir(&mut self, cantidad: usize, componentes: &[Componente]) {
        self.mover(componentes, |actual| actual.saturating_sub(cantidad));
    }

    fn bajar(&mut self, cantidad: usize, componentes: &[Componente]) {
        self.mover(componentes, |actual| actual.saturating_add(cantidad));
    }

    /// Si el destino se pasa del final, elige la última fila.
    fn mover(&mut self, componentes: &[Componente], destino: impl Fn(usize) -> usize) {
        let filas = self.filas(componentes);
        if let Some(actual) = self.posicion(&filas) {
            let destino = destino(actual).min(filas.len() - 1);
            self.seleccion = Some(filas[destino].nodo.clone());
        }
    }

    /// Una rama nueva se abre solo si lleva hasta una Temperatura. Devuelve si
    /// el Componente la tiene, propia o en un subcomponente.
    fn registrar(&mut self, componente: &Componente) -> bool {
        let mut con_temperatura = false;
        for sensor in &componente.sensores {
            let es_temperatura = sensor.tipo == TipoDeSensor::Temperatura;
            con_temperatura |= es_temperatura;
            self.ramas
                .entry(Nodo::Tipo(componente.id.clone(), sensor.tipo))
                .or_insert(es_temperatura);
        }
        for subcomponente in &componente.subcomponentes {
            con_temperatura |= self.registrar(subcomponente);
        }
        self.ramas
            .entry(Nodo::Componente(componente.id.clone()))
            .or_insert(con_temperatura);
        con_temperatura
    }

    fn expandida(&self, nodo: &Nodo) -> bool {
        self.ramas.get(nodo).copied().unwrap_or(false)
    }

    /// Las filas a la vista, de arriba abajo: las de una rama colapsada no están.
    fn filas<'a>(&self, componentes: &'a [Componente]) -> Vec<Fila<'a>> {
        let mut filas = Vec::new();
        for componente in componentes {
            self.agregar_componente(&mut filas, componente, 0);
        }
        filas
    }

    fn agregar_componente<'a>(
        &self,
        filas: &mut Vec<Fila<'a>>,
        componente: &'a Componente,
        nivel: usize,
    ) {
        let nodo = Nodo::Componente(componente.id.clone());
        let expandida = self.expandida(&nodo);
        filas.push(Fila {
            nodo,
            nivel,
            contenido: Contenido::Rama(&componente.nombre),
        });
        if !expandida {
            return;
        }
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
            let expandida = self.expandida(&nodo);
            filas.push(Fila {
                nodo,
                nivel: nivel + 1,
                contenido: Contenido::Rama(tipo.nombre()),
            });
            if expandida {
                filas.extend(sensores.map(|sensor| Fila {
                    nodo: Nodo::Sensor(sensor.id.clone()),
                    nivel: nivel + 2,
                    contenido: Contenido::Sensor(sensor),
                }));
            }
        }
        for subcomponente in &componente.subcomponentes {
            self.agregar_componente(filas, subcomponente, nivel + 1);
        }
    }

    fn dibujar_fila(&self, fila: &Fila, acumulado: &Acumulado) -> Row<'static> {
        let sangria = "  ".repeat(fila.nivel);
        match fila.contenido {
            Contenido::Rama(nombre) => {
                let marca = if self.expandida(&fila.nodo) {
                    "▼"
                } else {
                    "►"
                };
                Row::new([format!("{sangria}{marca} {nombre}")])
            }
            Contenido::Sensor(sensor) => {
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
                // Dos espacios en el lugar de la marca de las ramas.
                let nombre = format!("{sangria}  {}", sensor.nombre);
                fila_con_valores(
                    &nombre,
                    &formatear(sensor.lectura),
                    flecha,
                    &formatear(extremos.map(|e| e.min)),
                    &formatear(extremos.map(|e| e.max)),
                )
            }
        }
    }
}

struct Fila<'a> {
    nodo: Nodo,
    nivel: usize,
    contenido: Contenido<'a>,
}

enum Contenido<'a> {
    Rama(&'a str),
    Sensor(&'a Sensor),
}

fn fila_con_valores(sensor: &str, valor: &str, flecha: &str, min: &str, max: &str) -> Row<'static> {
    let a_la_derecha = |texto: &str| Text::from(texto.to_string()).right_aligned();
    Row::new([
        Text::from(sensor.to_string()),
        a_la_derecha(valor),
        Text::from(flecha.to_string()),
        a_la_derecha(min),
        a_la_derecha(max),
    ])
}
