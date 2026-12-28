//! Datos inventados para trabajar en el dashboard sin permisos ni hardware real.

use crate::fuente::{
    ClaseDeComponente, Componente, ErrorFatal, FuenteDeSensores, Id, Instantanea, Limitacion,
    Papel, Sensor, TipoDeSensor, TipoDeSensor::*,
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

/// El Tipo, el nombre, cómo varía y el papel, si es de los principales.
type Ficha<'a> = (TipoDeSensor, &'a str, Valor, Option<Papel>);

/// Un Componente sin subcomponentes, como se ve en ese pedido.
fn componente(
    pedido: usize,
    id: &str,
    clase: ClaseDeComponente,
    nombre: &str,
    sensores: Vec<Ficha>,
) -> Componente {
    let sensores = sensores.into_iter().enumerate();
    Componente {
        id: Id::new(id),
        nombre: nombre.into(),
        clase,
        sensores: sensores
            .map(|(i, (tipo, nombre, valor, papel))| Sensor {
                id: Id::new(format!("{id}/{tipo:?}/{nombre}")),
                nombre: nombre.into(),
                tipo,
                papel,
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
    let componente = |id, clase, nombre, sensores| componente(pedido, id, clase, nombre, sensores);

    let super_io = componente(
        "placa/super-io",
        ClaseDeComponente::Otro,
        "Super I/O",
        vec![
            (
                Temperatura,
                "Sistema",
                Vivo(36.0, 0.8),
                Some(Papel::Temperatura),
            ),
            (
                Temperatura,
                "VRM",
                Vivo(48.0, 2.5),
                Some(Papel::Temperatura),
            ),
            (
                Ventilador,
                "Ventilador CPU",
                Vivo(1220.0, 60.0),
                Some(Papel::VentiladorDeCpu),
            ),
            (
                Ventilador,
                "Ventilador #1",
                Vivo(910.0, 25.0),
                Some(Papel::Ventilador),
            ),
            (
                Ventilador,
                "Ventilador #2",
                Estatico(0.0),
                Some(Papel::Ventilador),
            ),
            (
                Ventilador,
                "Ventilador #3",
                SinLectura,
                Some(Papel::Ventilador),
            ),
            (
                ControlDeVentilador,
                "Ventilador CPU",
                Vivo(46.0, 5.0),
                Some(Papel::ControlDeVentiladorDeCpu),
            ),
            (
                ControlDeVentilador,
                "Ventilador #1",
                SinLectura,
                Some(Papel::ControlDeVentilador),
            ),
            (Voltaje, "+12V", Vivo(12.096, 0.036), None),
        ],
    );
    let placa = Componente {
        subcomponentes: vec![super_io],
        ..componente(
            "placa",
            ClaseDeComponente::PlacaMadre,
            "Placa madre de ejemplo",
            vec![],
        )
    };

    vec![
        placa,
        componente(
            "cpu",
            ClaseDeComponente::Cpu,
            "CPU de ejemplo",
            vec![
                (
                    Temperatura,
                    "Núcleos",
                    Vivo(53.5, 6.0),
                    Some(Papel::Temperatura),
                ),
                (Consumo, "Total", Vivo(46.5, 12.0), Some(Papel::Consumo)),
                (Carga, "Total", Vivo(18.0, 9.0), Some(Papel::Uso)),
                (Reloj, "Núcleo #1", Vivo(4050.0, 150.0), Some(Papel::Reloj)),
                (Voltaje, "Núcleos", Vivo(1.285, 0.045), None),
                (Corriente, "Núcleos", Vivo(24.5, 4.5), None),
                (Otro, "Factor de potencia", Vivo(0.8, 0.1), None),
            ],
        ),
        componente(
            "gpu",
            ClaseDeComponente::Gpu,
            "GPU de ejemplo",
            vec![
                (
                    Temperatura,
                    "Núcleo",
                    Vivo(44.0, 3.0),
                    Some(Papel::Temperatura),
                ),
                (Temperatura, "Punto caliente", SinLectura, None),
                (Consumo, "Total", Vivo(31.0, 8.0), Some(Papel::Consumo)),
                (
                    Ventilador,
                    "Ventilador #1",
                    Estatico(0.0),
                    Some(Papel::Ventilador),
                ),
                (Carga, "Núcleo", Vivo(12.0, 7.0), Some(Papel::Uso)),
                (
                    Datos,
                    "VRAM usada",
                    Vivo(1.4, 0.2),
                    Some(Papel::MemoriaUsada),
                ),
                (Throughput, "PCIe recepción", Vivo(35.0, 20.0), None),
            ],
        ),
        componente(
            "ram",
            ClaseDeComponente::Ram,
            "RAM de ejemplo",
            vec![
                (Carga, "Memoria", Vivo(52.0, 3.0), Some(Papel::Uso)),
                (Datos, "Usada", Vivo(16.6, 1.0), Some(Papel::MemoriaUsada)),
                (
                    Datos,
                    "Disponible",
                    Vivo(15.4, -1.0),
                    Some(Papel::MemoriaDisponible),
                ),
                (Datos, "Capacidad", Estatico(32.0), None),
                (Timing, "CAS", Estatico(16.0), None),
            ],
        ),
        componente(
            "disco",
            ClaseDeComponente::Disco,
            "Disco de ejemplo",
            vec![
                (
                    Temperatura,
                    "Disco",
                    Vivo(33.0, 1.0),
                    Some(Papel::Temperatura),
                ),
                (
                    Throughput,
                    "Lectura",
                    Vivo(12.0, 11.0),
                    Some(Papel::LecturaDeDisco),
                ),
                (
                    Throughput,
                    "Escritura",
                    Vivo(6.0, 5.0),
                    Some(Papel::EscrituraDeDisco),
                ),
                (Tiempo, "Encendido", Estatico(8760.0), None),
                (Nivel, "Vida útil restante", Estatico(98.0), None),
            ],
        ),
        componente(
            "disco-2",
            ClaseDeComponente::Disco,
            "Segundo disco de ejemplo",
            vec![
                (
                    Temperatura,
                    "Disco",
                    Vivo(41.0, 2.0),
                    Some(Papel::Temperatura),
                ),
                (
                    Throughput,
                    "Lectura",
                    SinLectura,
                    Some(Papel::LecturaDeDisco),
                ),
                (
                    Throughput,
                    "Escritura",
                    SinLectura,
                    Some(Papel::EscrituraDeDisco),
                ),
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
        ["Memoria", "Usada", "Disponible"].contains(&sensor.nombre.as_str())
    });
    componentes
}

/// El driver también pide permisos, así que falta lo mismo y el estado de los discos.
fn sin_admin(pedido: usize) -> Vec<Componente> {
    let mut componentes = sin_driver(pedido);
    for disco in ["disco", "disco-2"] {
        dejar_solo(&mut componentes, disco, |sensor| sensor.tipo == Throughput);
    }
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
    let componente = |id, clase, nombre, sensores| componente(pedido, id, clase, nombre, sensores);
    // Está la primera mitad de cada período y falta la segunda.
    let esta = |periodo: usize| pedido % periodo < periodo / 2;

    let mut placa = vec![(
        Temperatura,
        "Sistema",
        Vivo(36.0, 0.8),
        Some(Papel::Temperatura),
    )];
    if esta(10) {
        placa.push((
            Temperatura,
            "Se va y vuelve",
            Vivo(48.0, 2.5),
            Some(Papel::Temperatura),
        ));
    }
    let pierde_la_lectura = if esta(6) { Vivo(53.5, 6.0) } else { SinLectura };

    let mut componentes = vec![
        componente(
            "placa",
            ClaseDeComponente::PlacaMadre,
            "Placa madre de ejemplo",
            placa,
        ),
        componente(
            "cpu",
            ClaseDeComponente::Cpu,
            "CPU de ejemplo",
            vec![
                (Temperatura, "Siempre está", Vivo(51.0, 4.0), None),
                (
                    Temperatura,
                    "Pierde la Lectura",
                    pierde_la_lectura,
                    Some(Papel::Temperatura),
                ),
                (Carga, "Total", Vivo(18.0, 9.0), Some(Papel::Uso)),
            ],
        ),
    ];
    if esta(14) {
        componentes.push(componente(
            "disco-usb",
            ClaseDeComponente::Disco,
            "Disco USB de ejemplo",
            vec![(
                Temperatura,
                "Disco",
                Vivo(33.0, 1.0),
                Some(Papel::Temperatura),
            )],
        ));
    }
    componentes
}
