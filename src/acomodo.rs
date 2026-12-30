//! Qué paneles hay en el tablero, en qué orden, con qué ancho, qué Sensores se les fijaron y
//! cuáles van en la cifra de cada Componente.

use std::collections::HashSet;

use crate::caracteres::Nivel;
use crate::fuente::{ClaseDeComponente, Id};
use crate::guardado::{AcomodoGuardado, PanelGuardado, SensorGuardado};
use crate::principales::{Contexto, Eleccion, Elegida, Elegidas};
use crate::tarjetas::Tarjetas;

/// El tablero se reparte en estas columnas.
pub const COLUMNAS: u16 = 12;
/// Los anchos que puede tener un panel, en columnas.
pub const ANCHOS: [u16; 4] = [4, 6, 8, 12];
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

/// Lo guardado que todavía no apareció, con la posición que le toca en el orden completo,
/// de menor a mayor. Los que se ven ocupan las que quedan.
#[derive(Clone)]
struct EnEspera<T>(Vec<(usize, T)>);

impl<T: Clone> EnEspera<T> {
    /// Todo espera hasta que haya una Instantánea.
    fn todos(guardados: Vec<T>) -> Self {
        Self(guardados.into_iter().enumerate().collect())
    }

    /// La posición en el orden completo del que se ve en `visible`.
    fn posicion(&self, visible: usize) -> usize {
        let mut posicion = visible;
        for (ocupada, _) in &self.0 {
            posicion += usize::from(*ocupada <= posicion);
        }
        posicion
    }

    /// Se quitó el que estaba en esa posición del orden completo.
    fn cerrar_hueco(&mut self, quitada: usize) {
        for (posicion, _) in &mut self.0 {
            *posicion -= usize::from(*posicion > quitada);
        }
    }

    /// Saca los que cumplen, si no van a volver.
    fn olvidar(&mut self, cumple: impl Fn(&T) -> bool) {
        while let Some(i) = self.0.iter().position(|(_, guardado)| cumple(guardado)) {
            let (posicion, _) = self.0.remove(i);
            self.cerrar_hueco(posicion);
        }
    }

    /// Los que se ven y los que esperan, cada uno en su lugar.
    fn orden_completo(&self, mut visibles: Vec<T>) -> Vec<T> {
        for (posicion, guardado) in &self.0 {
            visibles.insert((*posicion).min(visibles.len()), guardado.clone());
        }
        visibles
    }
}

#[derive(Clone)]
pub struct Acomodo {
    paneles: Vec<Panel>,
    /// Siguen acá aunque se quite su panel, para cuando vuelva.
    fijados: Vec<Fijado>,
    /// Los Sensores que van en la cifra, también los de Componentes sin panel.
    elegidas: Elegidas,
    /// Posición en `paneles`.
    foco: usize,
    /// Lo que falta del acomodo inicial porque su Componente todavía no apareció.
    por_ubicar: Vec<(ClaseDeComponente, u16)>,
    /// Lo guardado que no está en esta PC.
    paneles_en_espera: EnEspera<PanelGuardado>,
    fijados_en_espera: EnEspera<SensorGuardado>,
    /// Las cifras de los Componentes que no están. No tienen orden.
    cifras_en_espera: Vec<SensorGuardado>,
}

impl Default for Acomodo {
    /// El inicial, sin ubicar todavía.
    fn default() -> Self {
        Self {
            paneles: Vec::new(),
            fijados: Vec::new(),
            elegidas: Elegidas::default(),
            foco: 0,
            por_ubicar: INICIAL.into(),
            paneles_en_espera: EnEspera(Vec::new()),
            fijados_en_espera: EnEspera(Vec::new()),
            cifras_en_espera: Vec::new(),
        }
    }
}

impl From<AcomodoGuardado> for Acomodo {
    /// Sin ubicar todavía: falta saber qué hay en esta PC.
    fn from(guardado: AcomodoGuardado) -> Self {
        Self {
            por_ubicar: Vec::new(),
            paneles_en_espera: EnEspera::todos(guardado.paneles),
            fijados_en_espera: EnEspera::todos(guardado.fijados),
            cifras_en_espera: guardado.cifras,
            ..Self::default()
        }
    }
}

impl Acomodo {
    /// Ubica lo que faltaba del inicial o de lo guardado, si ya apareció. Dice si ubicó algo
    /// del inicial.
    pub fn completar(&mut self, contexto: &Contexto) -> bool {
        let tarjetas = contexto.tarjetas;
        let estaba_vacio = self.paneles.is_empty();
        let ubico = self.ubicar_iniciales(tarjetas);
        self.recuperar_paneles(tarjetas);
        self.recuperar_fijados(contexto);
        self.recuperar_cifras(contexto);
        if estaba_vacio {
            let cpu = |p: &Panel| tarjetas.tarjeta(p.tarjeta).clase == ClaseDeComponente::Cpu;
            self.foco = self.paneles.iter().position(cpu).unwrap_or(0);
        }
        ubico
    }

    fn ubicar_iniciales(&mut self, tarjetas: &Tarjetas) -> bool {
        let antes = self.paneles.len();
        for (clase, columnas) in std::mem::take(&mut self.por_ubicar) {
            let Some(tarjeta) = tarjetas.primera_de(clase) else {
                self.por_ubicar.push((clase, columnas));
                continue;
            };
            self.paneles.push(Panel { tarjeta, columnas });
        }
        self.paneles.len() > antes
    }

    fn recuperar_paneles(&mut self, tarjetas: &Tarjetas) {
        let mut siguen = Vec::new();
        for (posicion, guardado) in std::mem::take(&mut self.paneles_en_espera.0) {
            let Some(tarjeta) = tarjetas.con_clave(&guardado.componente) else {
                siguen.push((posicion, guardado));
                continue;
            };
            // Los que siguen esperando antes que este no ocupan lugar.
            let visible = (posicion - siguen.len()).min(self.paneles.len());
            let columnas = guardado.columnas;
            self.paneles.insert(visible, Panel { tarjeta, columnas });
            if visible <= self.foco && self.paneles.len() > 1 {
                self.foco += 1;
            }
        }
        self.paneles_en_espera.0 = siguen;
    }

    fn recuperar_fijados(&mut self, contexto: &Contexto) {
        let mut siguen = Vec::new();
        for (posicion, guardado) in std::mem::take(&mut self.fijados_en_espera.0) {
            let Some(fijado) = encontrar(&guardado, contexto) else {
                siguen.push((posicion, guardado));
                continue;
            };
            let visible = (posicion - siguen.len()).min(self.fijados.len());
            self.fijados.insert(visible, fijado);
        }
        self.fijados_en_espera.0 = siguen;
    }

    /// Alcanza con que esté el Componente: si falta el Sensor, la cifra lo dice.
    fn recuperar_cifras(&mut self, contexto: &Contexto) {
        let elegidas = &mut self.elegidas;
        self.cifras_en_espera.retain(|guardada| {
            let tarjeta = contexto.tarjetas.con_clave(&guardada.componente);
            if let Some(tarjeta) = tarjeta {
                let id = Id::new(guardada.sensor.as_str());
                elegidas.poner(tarjeta, Some(Elegida { id, vista: None }));
            }
            tarjeta.is_none()
        });
        elegidas.completar(contexto);
    }

    /// Con lo que espera, cada cosa en su lugar.
    pub fn para_guardar(&self, tarjetas: &Tarjetas, nivel: Nivel) -> AcomodoGuardado {
        let clave = |tarjeta| tarjetas.tarjeta(tarjeta).clave().to_string();
        let paneles = self.paneles.iter().map(|panel| PanelGuardado {
            componente: clave(panel.tarjeta),
            columnas: panel.columnas,
        });
        let fijados = self.fijados.iter().map(|fijado| SensorGuardado {
            componente: clave(fijado.tarjeta),
            sensor: fijado.eleccion.sensor.id.como_texto().into(),
        });
        let cifras = self
            .elegidas
            .iter()
            .map(|(tarjeta, elegida)| SensorGuardado {
                componente: clave(tarjeta),
                sensor: elegida.id.como_texto().into(),
            });
        AcomodoGuardado::new(
            self.paneles_en_espera.orden_completo(paneles.collect()),
            self.fijados_en_espera.orden_completo(fijados.collect()),
            cifras
                .chain(self.cifras_en_espera.iter().cloned())
                .collect(),
            nivel,
        )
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

    /// Dónde va cada panel si ninguno se dibuja con menos columnas que `minimas`. El que no
    /// entra en una fila pasa a la de abajo.
    pub fn lugares(&self, minimas: u16) -> Vec<Lugar> {
        let (mut fila, mut desde) = (0, 0);
        let lugares = self.paneles.iter().map(|panel| {
            let columnas = panel.columnas.max(minimas);
            if desde + columnas > COLUMNAS {
                (fila, desde) = (fila + 1, 0);
            }
            let hasta = desde + columnas;
            let lugar = Lugar { fila, desde, hasta };
            desde = hasta;
            lugar
        });
        lugares.collect()
    }

    pub fn fijados_en(&self, tarjeta: usize) -> impl Iterator<Item = &Eleccion> {
        let propios = self.fijados.iter().filter(move |f| f.tarjeta == tarjeta);
        propios.map(|f| &f.eleccion)
    }

    pub fn esta_fijado(&self, sensor: &Id) -> bool {
        self.fijados.iter().any(|f| f.eleccion.sensor.id == *sensor)
    }

    pub fn elegidas(&self) -> &Elegidas {
        &self.elegidas
    }

    /// Si se ve igual que otro, sin contar el foco.
    pub fn se_ve_como(&self, otro: &Self) -> bool {
        let fijados = |acomodo: &Self| -> Vec<_> {
            let fijados = acomodo.fijados.iter();
            fijados.map(|f| f.eleccion.sensor.id.clone()).collect()
        };
        let cifras = |acomodo: &Self| -> HashSet<_> {
            let elegidas = acomodo.elegidas.iter();
            elegidas.map(|(de, e)| (de, e.id.clone())).collect()
        };
        self.paneles == otro.paneles
            && fijados(self) == fijados(otro)
            && cifras(self) == cifras(otro)
    }

    /// Si guarda lugar para algo que ahora no se ve.
    pub fn espera_algo(&self) -> bool {
        !self.paneles_en_espera.0.is_empty()
            || !self.fijados_en_espera.0.is_empty()
            || !self.cifras_en_espera.is_empty()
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

    /// Pasa el foco al panel que está en esa dirección, con los paneles como los ubica
    /// `lugares`.
    pub fn mover_foco(&mut self, direccion: Direccion, minimas: u16) {
        self.foco = self.vecino(direccion, minimas).unwrap_or(self.foco);
    }

    fn vecino(&self, direccion: Direccion, minimas: u16) -> Option<usize> {
        use Direccion::{Abajo, Arriba, Derecha, Izquierda};
        let lugares = self.lugares(minimas);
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

    // Los cambios devuelven otro acomodo, para poder deshacerlos.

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
        // Lo guardado puede tenerlo en otro panel, donde nunca va a aparecer.
        let id = eleccion.sensor.id.como_texto();
        let fijados = &mut nuevo.fijados_en_espera;
        fijados.olvidar(|guardado| guardado.sensor == id);
        nuevo.fijados.push(Fijado { tarjeta, eleccion });
        nuevo
    }

    pub fn sin_fijado(&self, sensor: &Id) -> Self {
        let mut nuevo = self.clone();
        let mut fijados = self.fijados.iter();
        if let Some(i) = fijados.position(|f| f.eleccion.sensor.id == *sensor) {
            nuevo.fijados.remove(i);
            let en_espera = &mut nuevo.fijados_en_espera;
            en_espera.cerrar_hueco(en_espera.posicion(i));
        }
        nuevo
    }

    /// Con ese Sensor en la cifra de esa tarjeta o, con `None`, con la de por defecto.
    pub fn con_cifra(&self, tarjeta: usize, elegida: Option<Elegida>) -> Self {
        let mut nuevo = self.clone();
        nuevo.elegidas.poner(tarjeta, elegida);
        nuevo
    }

    /// Sin el enfocado. El foco pasa al que ocupa su lugar.
    pub fn sin_el_enfocado(&self) -> Self {
        let mut nuevo = self.clone();
        if self.foco < self.paneles.len() {
            nuevo.paneles.remove(self.foco);
            let en_espera = &mut nuevo.paneles_en_espera;
            en_espera.cerrar_hueco(en_espera.posicion(self.foco));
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

/// El Sensor de ese fijado, si ahora está en su Componente.
fn encontrar(guardado: &SensorGuardado, contexto: &Contexto) -> Option<Fijado> {
    let tarjeta = contexto.tarjetas.con_clave(&guardado.componente)?;
    let principales = contexto.principales(tarjeta);
    let sensores = principales.sensores();
    let mut sensores = sensores.into_iter().map(|(_, sensor)| sensor);
    let sensor = sensores.find(|sensor| sensor.id.como_texto() == guardado.sensor)?;
    let eleccion = Eleccion::new(&principales, sensor);
    Some(Fijado { tarjeta, eleccion })
}
