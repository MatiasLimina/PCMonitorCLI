//! Lo que se sabe de cada Sensor por haber visto varias Instantáneas.

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::fuente::{Componente, Id};

#[derive(Debug, Clone, Copy)]
pub struct MinMax {
    pub min: f64,
    pub max: f64,
}

impl MinMax {
    fn desde(lectura: f64) -> Self {
        Self {
            min: lectura,
            max: lectura,
        }
    }

    fn incluir(&mut self, lectura: f64) {
        self.min = self.min.min(lectura);
        self.max = self.max.max(lectura);
    }
}

/// Cómo cambió una Lectura respecto a la Instantánea anterior.
#[derive(Debug, Clone, Copy)]
pub enum Cambio {
    Subio,
    Bajo,
}

#[derive(Default)]
pub struct Acumulado {
    /// Las de la última Instantánea. Sin Lectura no hay entrada.
    lecturas: HashMap<Id, f64>,
    /// Las de la Instantánea anterior a esa.
    anteriores: HashMap<Id, f64>,
    /// Los Sensores que desaparecen quedan, para retomar su Mín/Máx si vuelven.
    extremos: HashMap<Id, MinMax>,
}

impl Acumulado {
    /// Incorpora una Instantánea nueva.
    pub fn actualizar(&mut self, componentes: &[Componente]) {
        self.anteriores = std::mem::take(&mut self.lecturas);
        self.agregar(componentes);
    }

    /// Mín y Máx vuelven a empezar desde las Lecturas actuales. Los Sensores que
    /// ahora no tienen Lectura empiezan cuando la tengan.
    pub fn reiniciar(&mut self) {
        let actuales = self.lecturas.iter();
        self.extremos = actuales
            .map(|(sensor, lectura)| (sensor.clone(), MinMax::desde(*lectura)))
            .collect();
    }

    /// `None` si el Sensor no tuvo Lectura desde que se empezó a medir.
    pub fn min_max(&self, sensor: &Id) -> Option<MinMax> {
        self.extremos.get(sensor).copied()
    }

    /// `None` si no cambió o si le falta alguna de las dos Lecturas.
    pub fn cambio(&self, sensor: &Id) -> Option<Cambio> {
        let actual = self.lecturas.get(sensor)?;
        let anterior = self.anteriores.get(sensor)?;
        match actual.partial_cmp(anterior)? {
            Ordering::Greater => Some(Cambio::Subio),
            Ordering::Less => Some(Cambio::Bajo),
            Ordering::Equal => None,
        }
    }

    fn agregar(&mut self, componentes: &[Componente]) {
        for componente in componentes {
            for sensor in &componente.sensores {
                if let Some(lectura) = sensor.lectura {
                    self.lecturas.insert(sensor.id.clone(), lectura);
                    self.extremos
                        .entry(sensor.id.clone())
                        .or_insert(MinMax::desde(lectura))
                        .incluir(lectura);
                }
            }
            self.agregar(&componente.subcomponentes);
        }
    }
}
