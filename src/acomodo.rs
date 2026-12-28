//! Qué paneles hay en el tablero, en qué orden, con qué ancho y qué Sensores se les fijaron.

use crate::fuente::{ClaseDeComponente, Id};
use crate::principales::Eleccion;
use crate::tarjetas::Tarjetas;

/// El tablero se reparte en estas columnas.
pub const COLUMNAS: u16 = 12;
/// Los anchos que puede tener un panel, en columnas.
const ANCHOS: [u16; 4] = [4, 6, 8, 12];
/// Los renglones que siempre tiene un panel: ninguna clase pasa de cinco datos principales.
const DATOS: u16 = 5;
/// Lo que necesita una fila sin fijados. Comparte un borde con la de al lado.
pub const ALTO_DE_FILA: u16 = DATOS + 1;
/// Lo que hay al abrir, si la PC lo tiene: la clase y cuántas columnas ocupa.
const INICIAL: [(ClaseDeComponente, u16); 2] =
    [(ClaseDeComponente::Gpu, 4), (ClaseDeComponente::Cpu, 6)];

/// Un Componente en el tablero. Sigue en su lugar aunque el Componente no esté.
#[derive(Clone, Copy, PartialEq)]
pub struct Panel {
    /// La posición de su tarjeta.
    pub tarjeta: usize,
    pub columnas: u16,
}

impl Panel {
    /// El que se suma empieza con el ancho mínimo.
    fn nuevo(tarjeta: usize) -> Self {
        Self {
            tarjeta,
            columnas: ANCHOS[0],
        }
    }
}

/// Un Sensor que el usuario sumó a los datos principales de un panel.
#[derive(Clone)]
struct Fijado {
    /// La posición de la tarjeta de ese panel.
    tarjeta: usize,
    eleccion: Eleccion,
}

/// Dónde cae un panel al repartirlos en filas.
#[derive(Clone, Copy)]
pub struct Lugar {
    pub fila: u16,
    /// La primera columna que ocupa y la que sigue a la última.
    pub desde: u16,
    pub hasta: u16,
}

/// Hacia dónde se busca o se lleva un panel.
#[derive(Clone, Copy)]
pub enum Direccion {
    Izquierda,
    Derecha,
    Arriba,
    Abajo,
}

#[derive(Clone)]
pub struct Acomodo {
    paneles: Vec<Panel>,
    /// Siguen acá aunque se quite su panel, para cuando vuelva.
    fijados: Vec<Fijado>,
    /// Posición en `paneles`.
    foco: usize,
    /// Lo que falta del acomodo inicial porque su Componente todavía no apareció.
    por_ubicar: Vec<(ClaseDeComponente, u16)>,
}

impl Default for Acomodo {
    /// El inicial, sin ubicar todavía.
    fn default() -> Self {
        Self {
            paneles: Vec::new(),
            fijados: Vec::new(),
            foco: 0,
            por_ubicar: INICIAL.into(),
        }
    }
}

impl Acomodo {
    /// Ubica lo que faltaba del inicial, si ya tiene tarjeta y entra en ese alto.
    pub fn completar(&mut self, tarjetas: &Tarjetas, alto: u16) {
        let estaba_vacio = self.paneles.is_empty();
        for (clase, columnas) in std::mem::take(&mut self.por_ubicar) {
            let Some(tarjeta) = tarjetas.primera_de(clase) else {
                self.por_ubicar.push((clase, columnas));
                continue;
            };
            self.paneles.push(Panel { tarjeta, columnas });
            if self.alto() > alto {
                // El usuario ya ocupó ese lugar con otros.
                self.paneles.pop();
            }
        }
        if estaba_vacio {
            let cpu = |p: &Panel| tarjetas.tarjeta(p.tarjeta).clase == ClaseDeComponente::Cpu;
            self.foco = self.paneles.iter().position(cpu).unwrap_or(0);
        }
    }

    pub fn paneles(&self) -> &[Panel] {
        &self.paneles
    }

    pub fn foco(&self) -> usize {
        self.foco
    }

    pub fn enfocado(&self) -> Option<Panel> {
        self.paneles.get(self.foco).copied()
    }

    pub fn tiene(&self, tarjeta: usize) -> bool {
        self.paneles.iter().any(|p| p.tarjeta == tarjeta)
    }

    /// Dónde va cada panel. El que no entra en una fila pasa a la de abajo.
    pub fn lugares(&self) -> Vec<Lugar> {
        let (mut fila, mut desde) = (0, 0);
        let lugares = self.paneles.iter().map(|panel| {
            if desde + panel.columnas > COLUMNAS {
                (fila, desde) = (fila + 1, 0);
            }
            let hasta = desde + panel.columnas;
            let lugar = Lugar { fila, desde, hasta };
            desde = hasta;
            lugar
        });
        lugares.collect()
    }

    pub fn filas(&self) -> u16 {
        self.lugares().last().map_or(0, |lugar| lugar.fila + 1)
    }

    /// El alto que necesita cada fila para no cortar ningún panel, sin el borde de abajo.
    pub fn altos(&self) -> Vec<u16> {
        let mut altos = vec![ALTO_DE_FILA; self.filas().into()];
        for (panel, lugar) in self.paneles.iter().zip(self.lugares()) {
            let alto = &mut altos[usize::from(lugar.fila)];
            let fijados = self.fijados_en(panel.tarjeta).count() as u16;
            *alto = (*alto).max(ALTO_DE_FILA + fijados);
        }
        altos
    }

    /// El de todas las filas.
    pub fn alto(&self) -> u16 {
        self.altos().iter().sum()
    }

    pub fn fijados_en(&self, tarjeta: usize) -> impl Iterator<Item = &Eleccion> {
        let propios = self.fijados.iter().filter(move |f| f.tarjeta == tarjeta);
        propios.map(|f| &f.eleccion)
    }

    pub fn esta_fijado(&self, sensor: &Id) -> bool {
        self.fijados.iter().any(|f| f.eleccion.sensor.id == *sensor)
    }

    /// Si se ve igual que otro, sin contar el foco.
    pub fn se_ve_como(&self, otro: &Self) -> bool {
        let fijados = |acomodo: &Self| -> Vec<_> {
            let fijados = acomodo.fijados.iter();
            fijados.map(|f| f.eleccion.sensor.id.clone()).collect()
        };
        self.paneles == otro.paneles && fijados(self) == fijados(otro)
    }

    /// Lleva el foco al panel de esa tarjeta. Dice si lo encontró.
    pub fn enfocar(&mut self, tarjeta: usize) -> bool {
        let panel = self.paneles.iter().position(|p| p.tarjeta == tarjeta);
        self.foco = panel.unwrap_or(self.foco);
        panel.is_some()
    }

    /// Pasa el foco al siguiente o al anterior, dando la vuelta.
    pub fn rotar_foco(&mut self, adelante: bool) {
        let cantidad = self.paneles.len();
        if cantidad > 0 {
            let paso = if adelante { 1 } else { cantidad - 1 };
            self.foco = (self.foco + paso) % cantidad;
        }
    }

    /// Pasa el foco al panel que está en esa dirección.
    pub fn mover_foco(&mut self, direccion: Direccion) {
        self.foco = self.vecino(direccion).unwrap_or(self.foco);
    }

    fn vecino(&self, direccion: Direccion) -> Option<usize> {
        use Direccion::{Abajo, Arriba, Derecha, Izquierda};
        let lugares = self.lugares();
        let actual = lugares.get(self.foco)?;
        let fila = match direccion {
            Arriba => actual.fila.checked_sub(1),
            Abajo => Some(actual.fila + 1),
            Izquierda | Derecha => None,
        };
        // El doble del centro, para no perder la mitad.
        let centro = |lugar: &Lugar| lugar.desde + lugar.hasta;
        let en_la_fila = lugares.iter().enumerate();
        let en_la_fila = en_la_fila.filter(|(_, lugar)| Some(lugar.fila) == fila);
        let cercano = en_la_fila.min_by_key(|(_, l)| centro(l).abs_diff(centro(actual)));
        // Los costados, y arriba y abajo si no hay otra fila, siguen el orden de lectura.
        cercano
            .map(|(i, _)| i)
            .or_else(|| self.contiguo(matches!(direccion, Derecha | Abajo)))
    }

    /// El que sigue al enfocado, o el anterior, en el orden de los paneles.
    fn contiguo(&self, adelante: bool) -> Option<usize> {
        if adelante {
            Some(self.foco + 1).filter(|i| *i < self.paneles.len())
        } else {
            self.foco.checked_sub(1)
        }
    }

    // Los cambios devuelven otro acomodo, para probar si entra antes de aplicarlo.

    /// Con un panel más al final, enfocado.
    pub fn con(&self, tarjeta: usize) -> Self {
        let mut nuevo = self.clone();
        nuevo.foco = nuevo.paneles.len();
        nuevo.paneles.push(Panel::nuevo(tarjeta));
        nuevo
    }

    /// Con un panel de esa tarjeta, si no estaba. No mueve el foco.
    pub fn con_panel_de(&self, tarjeta: usize) -> Self {
        if self.tiene(tarjeta) {
            return self.clone();
        }
        Self {
            foco: self.foco,
            ..self.con(tarjeta)
        }
    }

    /// Con ese Sensor al final del panel de esa tarjeta.
    pub fn con_fijado(&self, tarjeta: usize, eleccion: Eleccion) -> Self {
        let mut nuevo = self.clone();
        nuevo.fijados.push(Fijado { tarjeta, eleccion });
        nuevo
    }

    pub fn sin_fijado(&self, sensor: &Id) -> Self {
        let mut nuevo = self.clone();
        nuevo.fijados.retain(|f| f.eleccion.sensor.id != *sensor);
        nuevo
    }

    /// Sin el enfocado. El foco pasa al que ocupa su lugar.
    pub fn sin_el_enfocado(&self) -> Self {
        let mut nuevo = self.clone();
        if self.foco < self.paneles.len() {
            nuevo.paneles.remove(self.foco);
            nuevo.foco = self.foco.min(nuevo.paneles.len().saturating_sub(1));
        }
        nuevo
    }

    /// Con el enfocado un lugar más allá. `None` si ya está en la punta.
    pub fn con_el_enfocado_movido(&self, adelante: bool) -> Option<Self> {
        let destino = self.contiguo(adelante)?;
        let mut nuevo = self.clone();
        nuevo.paneles.swap(self.foco, destino);
        nuevo.foco = destino;
        Some(nuevo)
    }

    /// Con el enfocado del ancho que sigue. `None` si no hay otro.
    pub fn con_otro_ancho(&self, mas: bool) -> Option<Self> {
        let actual = self.enfocado()?.columnas;
        let otro = if mas {
            ANCHOS.into_iter().find(|ancho| *ancho > actual)
        } else {
            ANCHOS.into_iter().rev().find(|ancho| *ancho < actual)
        };
        let mut nuevo = self.clone();
        nuevo.paneles[self.foco].columnas = otro?;
        Some(nuevo)
    }
}
