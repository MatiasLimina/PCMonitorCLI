//! Datos inventados para trabajar en el dashboard sin permisos ni hardware real.

use crate::fuente::{
    Componente, ErrorFatal, FuenteDeSensores, Id, Instantanea, Sensor, TipoDeSensor,
};

#[derive(Debug, Clone, Copy)]
pub enum Escenario {
    /// Todo anda: incluye Sensores sin Lectura y estáticos.
    Normal,
}

impl Escenario {
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Normal => "normal",
        }
    }
}

/// Las Lecturas dependen solo del número de pedido, así la secuencia es
/// siempre la misma.
pub struct FuenteFalsa {
    escenario: Escenario,
    pedido: usize,
}

impl FuenteFalsa {
    pub fn new(escenario: Escenario) -> Self {
        Self {
            escenario,
            pedido: 0,
        }
    }
}

impl FuenteDeSensores for FuenteFalsa {
    fn instantanea(&mut self) -> Result<Instantanea, ErrorFatal> {
        let componentes = match self.escenario {
            Escenario::Normal => normal(self.pedido),
        };
        self.pedido += 1;
        Ok(Instantanea {
            componentes,
            limitaciones: vec![],
        })
    }
}

enum Valor {
    /// Oscila alrededor de una base, con esa amplitud.
    Vivo(f64, f64),
    Estatico(f64),
    SinLectura,
}

/// Un ciclo de oscilación. No repite valores seguidos, así todo Sensor vivo
/// cambia en cada pedido.
const ONDA: [f64; 8] = [0.0, 0.4, 0.9, 0.5, -0.1, -0.6, -1.0, -0.3];

fn normal(pedido: usize) -> Vec<Componente> {
    use TipoDeSensor::*;
    use Valor::*;

    let componente = |id: &str, nombre: &str, sensores: Vec<(TipoDeSensor, &str, Valor)>| {
        let sensores = sensores.into_iter().enumerate();
        Componente {
            id: Id::new(id),
            nombre: nombre.into(),
            sensores: sensores
                .map(|(i, (tipo, nombre, valor))| Sensor {
                    id: Id::new(format!("{id}/{tipo:?}/{nombre}")),
                    nombre: nombre.into(),
                    tipo,
                    lectura: match valor {
                        // Cada Sensor arranca en otro punto del ciclo.
                        Vivo(base, amplitud) => {
                            Some(base + amplitud * ONDA[(pedido + i) % ONDA.len()])
                        }
                        Estatico(valor) => Some(valor),
                        SinLectura => None,
                    },
                })
                .collect(),
            subcomponentes: vec![],
        }
    };

    let super_io = componente(
        "placa/super-io",
        "Super I/O",
        vec![
            (Temperatura, "Sistema", Vivo(36.0, 0.8)),
            (Temperatura, "VRM", Vivo(48.0, 2.5)),
            (Ventilador, "Ventilador CPU", Vivo(1220.0, 60.0)),
            (Ventilador, "Ventilador #1", Vivo(910.0, 25.0)),
            (ControlDeVentilador, "Ventilador CPU", Vivo(46.0, 5.0)),
            (ControlDeVentilador, "Ventilador #1", SinLectura),
            (Voltaje, "+12V", Vivo(12.096, 0.036)),
        ],
    );
    let placa = Componente {
        subcomponentes: vec![super_io],
        ..componente("placa", "Placa madre de ejemplo", vec![])
    };

    vec![
        placa,
        componente(
            "cpu",
            "CPU de ejemplo",
            vec![
                (Temperatura, "Núcleos", Vivo(53.5, 6.0)),
                (Consumo, "Total", Vivo(46.5, 12.0)),
                (Carga, "Total", Vivo(18.0, 9.0)),
                (Reloj, "Núcleo #1", Vivo(4050.0, 150.0)),
                (Voltaje, "Núcleos", Vivo(1.285, 0.045)),
                (Corriente, "Núcleos", Vivo(24.5, 4.5)),
                (Otro, "Factor de potencia", Vivo(0.8, 0.1)),
            ],
        ),
        componente(
            "gpu",
            "GPU de ejemplo",
            vec![
                (Temperatura, "Núcleo", Vivo(44.0, 3.0)),
                (Temperatura, "Punto caliente", SinLectura),
                (Consumo, "Total", Vivo(31.0, 8.0)),
                (Ventilador, "Ventilador", Estatico(0.0)),
                (Carga, "Núcleo", Vivo(12.0, 7.0)),
                (Throughput, "PCIe recepción", Vivo(35.0, 20.0)),
            ],
        ),
        componente(
            "ram",
            "RAM de ejemplo",
            vec![
                (Carga, "Memoria", Vivo(52.0, 3.0)),
                (Datos, "Usada", Vivo(16.6, 1.0)),
                (Datos, "Capacidad", Estatico(32.0)),
                (Timing, "CAS", Estatico(16.0)),
            ],
        ),
        componente(
            "disco",
            "Disco de ejemplo",
            vec![
                (Temperatura, "Disco", Vivo(33.0, 1.0)),
                (Throughput, "Lectura", Vivo(12.0, 11.0)),
                (Tiempo, "Encendido", Estatico(8760.0)),
                (Nivel, "Vida útil restante", Estatico(98.0)),
            ],
        ),
    ]
}
