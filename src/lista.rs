//! Una lista vertical con una fila seleccionada que siempre queda a la vista.

use ratatui::crossterm::event::KeyCode;

/// La primera fila que se ve si no entran todas: `actual` queda en el medio, salvo cerca de
/// las puntas.
pub fn desde(actual: Option<usize>, filas: usize, alto: u16) -> usize {
    let alto = usize::from(alto);
    let tope = filas.saturating_sub(alto);
    actual.unwrap_or(0).saturating_sub(alto / 2).min(tope)
}

/// Dónde está parado el usuario. Recuerda la identidad `N` de la fila y no su
/// posición, así sobrevive a un refresco. Las filas las pone quien la usa.
pub struct Lista<N> {
    /// `None` si no hay filas.
    seleccion: Option<N>,
    /// Cuántas filas entraron en el último dibujo.
    alto: usize,
}

impl<N> Default for Lista<N> {
    fn default() -> Self {
        Self {
            seleccion: None,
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
            KeyCode::Up => self.subir(1, filas),
            KeyCode::Down => self.bajar(1, filas),
            KeyCode::PageUp => self.subir(self.alto, filas),
            KeyCode::PageDown => self.bajar(self.alto, filas),
            KeyCode::Home => self.subir(usize::MAX, filas),
            KeyCode::End => self.bajar(usize::MAX, filas),
            _ => {}
        }
    }

    /// Cuántas filas entran, para avanzar de a una página.
    pub fn medir(&mut self, alto: u16) {
        self.alto = alto.into();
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
