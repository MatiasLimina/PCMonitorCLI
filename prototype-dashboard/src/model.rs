//! PROTOTIPO DESCARTABLE — Modelo de datos según el contrato definido en #7 y GLOSSARY.md.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TipoSensor {
    Temperatura,
    Consumo,
    Ventilador,
    ControlVentilador,
    Carga,
    Reloj,
    Voltaje,
    Corriente,
    Datos,
    Throughput,
    Tiempo,
    Timing,
    Nivel,
    Otro,
}

impl TipoSensor {
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Temperatura => "Temperatura",
            Self::Consumo => "Consumo",
            Self::Ventilador => "Ventilador",
            Self::ControlVentilador => "Control de ventilador",
            Self::Carga => "Carga",
            Self::Reloj => "Reloj",
            Self::Voltaje => "Voltaje",
            Self::Corriente => "Corriente",
            Self::Datos => "Datos",
            Self::Throughput => "Throughput",
            Self::Tiempo => "Tiempo",
            Self::Timing => "Timing",
            Self::Nivel => "Nivel",
            Self::Otro => "Otro",
        }
    }

    pub fn nombre_corto(self) -> &'static str {
        match self {
            Self::Temperatura => "Temp",
            Self::Consumo => "Consumo",
            Self::Ventilador => "Ventil.",
            Self::ControlVentilador => "Control",
            Self::Carga => "Carga",
            Self::Reloj => "Reloj",
            Self::Voltaje => "Voltaje",
            Self::Corriente => "Corr.",
            Self::Datos => "Datos",
            Self::Throughput => "Tasa",
            Self::Tiempo => "Tiempo",
            Self::Timing => "Timing",
            Self::Nivel => "Nivel",
            Self::Otro => "Otro",
        }
    }

    pub fn formatear(self, valor: Option<f64>) -> String {
        let Some(v) = valor else {
            return "—".to_string();
        };
        match self {
            Self::Temperatura => format!("{v:.1} °C"),
            Self::Consumo => format!("{v:.1} W"),
            Self::Ventilador => format!("{v:.0} RPM"),
            Self::ControlVentilador => format!("{v:.0} %"),
            Self::Carga => format!("{v:.1} %"),
            Self::Reloj => format!("{v:.0} MHz"),
            Self::Voltaje => format!("{v:.3} V"),
            Self::Corriente => format!("{v:.1} A"),
            Self::Datos => format!("{v:.1} GB"),
            Self::Throughput => format!("{v:.1} MB/s"),
            Self::Tiempo => format!("{v:.0} h"),
            Self::Timing => format!("{v:.0}"),
            Self::Nivel => format!("{v:.0} %"),
            Self::Otro => format!("{v:.2}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Sensor {
    pub id: String,
    pub nombre: String,
    pub tipo: TipoSensor,
    pub lectura: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct Componente {
    pub id: String,
    pub nombre: String,
    pub subcomponentes: Vec<Componente>,
    pub sensores: Vec<Sensor>,
}

#[derive(Debug, Clone)]
pub struct Limitacion {
    pub codigo: String,
    pub mensaje: String,
}

#[derive(Debug, Clone)]
pub struct Instantanea {
    pub componentes: Vec<Componente>,
    pub limitaciones: Vec<Limitacion>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DireccionCambio {
    Subio,
    Bajo,
    Igual,
}

#[derive(Debug, Clone, Copy)]
pub struct EstadoSensor {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub anterior: Option<f64>,
    pub direccion: DireccionCambio,
    pub nuevo_min: bool,
    pub nuevo_max: bool,
    pub cambio_valor: bool,
}

/// Acumula Mín/Máx y deltas por id de Sensor fuera de la Fuente de sensores (decisión #7).
#[derive(Debug, Default)]
pub struct AcumuladorMinMax {
    pub por_id: HashMap<String, EstadoSensor>,
}

impl AcumuladorMinMax {
    pub fn actualizar(&mut self, instantanea: &Instantanea) {
        for comp in &instantanea.componentes {
            self.actualizar_componente(comp);
        }
    }

    fn actualizar_componente(&mut self, comp: &Componente) {
        for s in &comp.sensores {
            let entry = self.por_id.entry(s.id.clone()).or_insert(EstadoSensor {
                min: None,
                max: None,
                anterior: None,
                direccion: DireccionCambio::Igual,
                nuevo_min: false,
                nuevo_max: false,
                cambio_valor: false,
            });

            if let Some(v) = s.lectura {
                let (direccion, cambio_valor) = match entry.anterior {
                    Some(prev) if (v - prev).abs() > 1e-6 => {
                        if v > prev {
                            (DireccionCambio::Subio, true)
                        } else {
                            (DireccionCambio::Bajo, true)
                        }
                    }
                    _ => (DireccionCambio::Igual, false),
                };

                let nuevo_min = match entry.min {
                    Some(m) if v < m - 1e-6 => {
                        entry.min = Some(v);
                        true
                    }
                    None => {
                        entry.min = Some(v);
                        false
                    }
                    _ => false,
                };

                let nuevo_max = match entry.max {
                    Some(m) if v > m + 1e-6 => {
                        entry.max = Some(v);
                        true
                    }
                    None => {
                        entry.max = Some(v);
                        false
                    }
                    _ => false,
                };

                entry.anterior = Some(v);
                entry.direccion = direccion;
                entry.nuevo_min = nuevo_min;
                entry.nuevo_max = nuevo_max;
                entry.cambio_valor = cambio_valor;
            } else {
                entry.direccion = DireccionCambio::Igual;
                entry.nuevo_min = false;
                entry.nuevo_max = false;
                entry.cambio_valor = false;
            }
        }

        for sub in &comp.subcomponentes {
            self.actualizar_componente(sub);
        }
    }

    pub fn reiniciar(&mut self) {
        self.por_id.clear();
    }
}
