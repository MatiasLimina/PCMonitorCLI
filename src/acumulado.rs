//! Lo que se sabe de cada Sensor por haber visto varias Instantáneas.

use std::cmp::Ordering;
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use crate::fuente::{Componente, Id, Sensor};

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

/// Cuántas Lecturas se guardan de cada Sensor, incluidas las ausentes.
pub const RECIENTES: usize = 60;

#[derive(Default)]
pub struct Acumulado {
    /// Cuándo se pidió cada una de las últimas Instantáneas, la última al final.
    momentos: VecDeque<Instant>,
    /// Una por Instantánea, la última al final. `None` si el Sensor no estaba o no
    /// tenía Lectura.
    recientes: HashMap<Id, VecDeque<Option<f64>>>,
    /// Los Sensores que desaparecen quedan, para retomar su Mín/Máx si vuelven.
    extremos: HashMap<Id, MinMax>,
}

impl Acumulado {
    /// Incorpora una Instantánea nueva.
    pub fn actualizar(&mut self, componentes: &[Componente], pedida: Instant) {
        self.momentos.push_back(pedida);
        if self.momentos.len() > RECIENTES {
            self.momentos.pop_front();
        }
        for lecturas in self.recientes.values_mut() {
            lecturas.push_back(None);
            if lecturas.len() > RECIENTES {
                lecturas.pop_front();
            }
        }
        self.agregar(componentes);
    }

    /// Mín, Máx e historial vuelven a empezar desde las Lecturas actuales. Los Sensores que
    /// ahora no tienen Lectura empiezan cuando la tengan.
    pub fn reiniciar(&mut self) {
        self.momentos.drain(..self.momentos.len().saturating_sub(1));
        for lecturas in self.recientes.values_mut() {
            lecturas.drain(..lecturas.len().saturating_sub(1));
        }
        let actuales = self.recientes.iter();
        self.extremos = actuales
            .filter_map(|(sensor, lecturas)| {
                let actual = lecturas.back().copied().flatten()?;
                Some((sensor.clone(), MinMax::desde(actual)))
            })
            .collect();
    }

    /// `None` si el Sensor no tuvo Lectura desde que se empezó a medir.
    pub fn min_max(&self, sensor: &Id) -> Option<MinMax> {
        self.extremos.get(sensor).copied()
    }

    /// Las últimas Lecturas, de la más nueva a la más vieja.
    pub fn recientes(&self, sensor: &Id) -> impl Iterator<Item = Option<f64>> {
        self.recientes
            .get(sensor)
            .into_iter()
            .flat_map(|lecturas| lecturas.iter().rev().copied())
    }

    /// Cuánto pasó entre la Instantánea de hace `atras` pedidos y la última.
    pub fn hace(&self, atras: usize) -> Duration {
        match (self.momentos.back(), self.momentos.iter().rev().nth(atras)) {
            (Some(ultimo), Some(viejo)) => ultimo.saturating_duration_since(*viejo),
            _ => Duration::ZERO,
        }
    }

    /// Hacia dónde cambió la Lectura y cuánto, con la precisión que se muestra. `None`
    /// si no hay con qué comparar.
    pub fn cambio(&self, sensor: &Sensor) -> Option<(&'static str, String)> {
        let visible = |lectura| sensor.tipo.numero(lectura).parse::<f64>().ok();
        let mut recientes = self.recientes(&sensor.id);
        let actual = visible(recientes.next()??)?;
        let anterior = visible(recientes.next()??)?;
        let cuanto = sensor.tipo.numero((actual - anterior).abs());
        Some(match actual.partial_cmp(&anterior)? {
            Ordering::Greater => ("↑", cuanto),
            Ordering::Less => ("↓", cuanto),
            Ordering::Equal => ("=", "igual".into()),
        })
    }

    fn agregar(&mut self, componentes: &[Componente]) {
        for componente in componentes {
            for sensor in &componente.sensores {
                let recientes = self.recientes.entry(sensor.id.clone()).or_default();
                // El lugar de esta Instantánea, que un Sensor nuevo todavía no tiene.
                recientes.pop_back();
                recientes.push_back(sensor.lectura);
                if let Some(lectura) = sensor.lectura {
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
