//! Datos inventados para trabajar en el dashboard sin permisos ni hardware real.

use crate::fuente::{
    Componente, ErrorFatal, FuenteDeSensores, Id, Instantanea, Limitacion, Sensor, TipoDeSensor,
    TipoDeSensor::*,
};
use Valor::*;

#[derive(Debug, Clone, Copy)]
pub enum Escenario {
    /// Todo anda: incluye Sensores sin Lectura y estáticos.
    Normal,
    /// Faltan los Sensores que necesitan permisos de administrador.
    SinAdmin,
    /// Hay permisos, pero faltan los Sensores que necesitan PawnIO.
    SinDriver,
    /// Hay Sensores y Componentes que se van y vuelven, y otros que pierden la
    /// Lectura por un rato.
    SensoresIntermitentes,
}

impl Escenario {
    pub const TODOS: [Self; 4] = [
        Self::Normal,
        Self::SinAdmin,
        Self::SinDriver,
        Self::SensoresIntermitentes,
    ];

    pub fn con_nombre(nombre: &str) -> Result<Self, ErrorFatal> {
        let elegido = Self::TODOS.into_iter().find(|e| e.nombre() == nombre);
        elegido.ok_or_else(|| {
            let todos = Self::TODOS.map(Self::nombre).join(", ");
            ErrorFatal(format!("no existe el escenario \"{nombre}\". Hay: {todos}"))
        })
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::SinAdmin => "sin-admin",
            Self::SinDriver => "sin-driver",
            Self::SensoresIntermitentes => "sensores-intermitentes",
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
    fn instantanea(&mut self) -> Option<Result<Instantanea, ErrorFatal>> {
        let (componentes, limitaciones) = match self.escenario {
            Escenario::Normal => (normal(self.pedido), vec![]),
            Escenario::SinAdmin => (sin_admin(self.pedido), vec![Limitacion::sin_admin()]),
            Escenario::SinDriver => (
                sin_driver(self.pedido),
                vec![Limitacion::driver_no_instalado()],
            ),
            Escenario::SensoresIntermitentes => (sensores_intermitentes(self.pedido), vec![]),
        };
        self.pedido += 1;
        Some(Ok(Instantanea {
            componentes,
            limitaciones,
        }))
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

/// Un Componente sin subcomponentes, como se ve en ese pedido.
fn componente(
    pedido: usize,
    id: &str,
    nombre: &str,
    sensores: Vec<(TipoDeSensor, &str, Valor)>,
) -> Componente {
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
                    Vivo(base, amplitud) => Some(base + amplitud * ONDA[(pedido + i) % ONDA.len()]),
                    Estatico(valor) => Some(valor),
                    SinLectura => None,
                },
            })
            .collect(),
        subcomponentes: vec![],
    }
}

fn normal(pedido: usize) -> Vec<Componente> {
    let componente = |id, nombre, sensores| componente(pedido, id, nombre, sensores);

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

/// Sin PawnIO no se leen el Super I/O, casi nada del CPU ni lo que informa
/// cada módulo de RAM.
fn sin_driver(pedido: usize) -> Vec<Componente> {
    let mut componentes = normal(pedido);
    for componente in &mut componentes {
        componente.subcomponentes.clear();
    }
    dejar_solo(&mut componentes, "cpu", |sensor| sensor.tipo == Carga);
    dejar_solo(&mut componentes, "ram", |sensor| {
        ["Memoria", "Usada"].contains(&sensor.nombre.as_str())
    });
    componentes
}

/// El driver también pide permisos, así que falta lo mismo y el estado del disco.
fn sin_admin(pedido: usize) -> Vec<Componente> {
    let mut componentes = sin_driver(pedido);
    dejar_solo(&mut componentes, "disco", |sensor| {
        sensor.tipo == Throughput
    });
    componentes
}

/// Saca de un Componente principal los Sensores que no cumplen la condición.
fn dejar_solo(componentes: &mut [Componente], id: &str, queda: impl Fn(&Sensor) -> bool) {
    let elegidos = componentes.iter_mut().filter(|c| c.id == Id::new(id));
    for componente in elegidos {
        componente.sensores.retain(&queda);
    }
}

/// Lo que va y viene lo hace con períodos distintos, para que se vea por separado.
fn sensores_intermitentes(pedido: usize) -> Vec<Componente> {
    let componente = |id, nombre, sensores| componente(pedido, id, nombre, sensores);
    // Está la primera mitad de cada período y falta la segunda.
    let esta = |periodo: usize| pedido % periodo < periodo / 2;

    let mut placa = vec![(Temperatura, "Sistema", Vivo(36.0, 0.8))];
    if esta(10) {
        placa.push((Temperatura, "Se va y vuelve", Vivo(48.0, 2.5)));
    }
    let pierde_la_lectura = if esta(6) { Vivo(53.5, 6.0) } else { SinLectura };

    let mut componentes = vec![
        componente("placa", "Placa madre de ejemplo", placa),
        componente(
            "cpu",
            "CPU de ejemplo",
            vec![
                (Temperatura, "Siempre está", Vivo(51.0, 4.0)),
                (Temperatura, "Pierde la Lectura", pierde_la_lectura),
                (Carga, "Total", Vivo(18.0, 9.0)),
            ],
        ),
    ];
    if esta(14) {
        componentes.push(componente(
            "disco-usb",
            "Disco USB de ejemplo",
            vec![(Temperatura, "Disco", Vivo(33.0, 1.0))],
        ));
    }
    componentes
}
