//! Una lista vertical con una fila seleccionada que siempre queda a la vista.

use ratatui::Frame;
use ratatui::crossterm::event::KeyCode;
use ratatui::layout::Rect;
use ratatui::widgets::{Table, TableState};

const ALTO_ENCABEZADO: u16 = 1;

/// Dónde está parado el usuario. Recuerda la identidad `N` de la fila y no su
/// posición, así sobrevive a un refresco. Las filas las pone quien la usa.
pub struct Lista<N> {
    /// `None` si no hay filas.
    seleccion: Option<N>,
    /// Primera fila en pantalla.
    desplazamiento: usize,
    /// Cuántas filas entraron en el último dibujo.
    alto: usize,
}

impl<N> Default for Lista<N> {
    fn default() -> Self {
        Self {
            seleccion: None,
            desplazamiento: 0,
            alto: 0,
        }
    }
}

impl<N: Clone + PartialEq> Lista<N> {
    pub fn seleccion(&self) -> Option<&N> {
        self.seleccion.as_ref()
    }

    pub fn seleccionar(&mut self, fila: N) {
        self.seleccion = Some(fila);
    }

    pub fn posicion(&self, filas: &[N]) -> Option<usize> {
        let seleccion = self.seleccion.as_ref()?;
        filas.iter().position(|fila| fila == seleccion)
    }

    /// Si lo seleccionado ya no está, pasa a la fila más cercana que siga,
    /// primero hacia abajo y después hacia arriba.
    pub fn actualizar(&mut self, anteriores: &[N], nuevas: &[N]) {
        if self.posicion(nuevas).is_some() {
            return;
        }
        let actual = self.posicion(anteriores).unwrap_or(0);
        let (arriba, abajo) = anteriores.split_at(actual);
        let cercana = abajo
            .iter()
            .chain(arriba.iter().rev())
            .find(|anterior| nuevas.contains(anterior));
        self.seleccion = cercana.or(nuevas.first()).cloned();
    }

    /// Las teclas de movimiento. Ignora las demás.
    pub fn tecla(&mut self, tecla: KeyCode, filas: &[N]) {
        match tecla {
            KeyCode::Up | KeyCode::Char('k') => self.subir(1, filas),
            KeyCode::Down | KeyCode::Char('j') => self.bajar(1, filas),
            KeyCode::PageUp => {
                self.desplazamiento = self.desplazamiento.saturating_sub(self.alto);
                self.subir(self.alto, filas);
            }
            KeyCode::PageDown => {
                self.desplazamiento += self.alto;
                self.bajar(self.alto, filas);
            }
            KeyCode::Home | KeyCode::Char('g') => self.subir(usize::MAX, filas),
            KeyCode::End | KeyCode::Char('G') => self.bajar(usize::MAX, filas),
            _ => {}
        }
    }

    /// Cuántas filas entran, para quien las dibuja por su cuenta.
    pub fn medir(&mut self, alto: u16) {
        self.alto = alto.into();
    }

    /// `tabla` tiene un encabezado de un renglón y las mismas filas que `filas`.
    pub fn dibujar(&mut self, frame: &mut Frame, area: Rect, filas: &[N], tabla: Table) {
        let alto = usize::from(area.height.saturating_sub(ALTO_ENCABEZADO));
        // Si hay filas para llenar la pantalla, no deja lugar vacío abajo.
        let tope = filas.len().saturating_sub(alto);
        let mut estado = TableState::new()
            .with_offset(self.desplazamiento.min(tope))
            .with_selected(self.posicion(filas));
        // La tabla corre el desplazamiento si la selección quedaba afuera.
        frame.render_stateful_widget(tabla, area, &mut estado);
        self.desplazamiento = estado.offset();
        self.alto = alto;
    }

    fn subir(&mut self, cantidad: usize, filas: &[N]) {
        self.mover(filas, |actual| actual.saturating_sub(cantidad));
    }

    fn bajar(&mut self, cantidad: usize, filas: &[N]) {
        self.mover(filas, |actual| actual.saturating_add(cantidad));
    }

    /// Si el destino se pasa del final, elige la última fila.
    fn mover(&mut self, filas: &[N], destino: impl Fn(usize) -> usize) {
        if let Some(actual) = self.posicion(filas) {
            let destino = destino(actual).min(filas.len() - 1);
            self.seleccion = Some(filas[destino].clone());
        }
    }
}
