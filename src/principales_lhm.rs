//! Reconoce, por los nombres que usa LHM, la clase de cada Componente y sus Sensores
//! principales. Lo que no está en estas tablas queda sin papel: la app no adivina.

use crate::fuente::{ClaseDeComponente, Componente, Papel, Sensor, TipoDeSensor};

/// Un papel, el Tipo que tiene que tener el Sensor y sus nombres posibles. Si hay más
/// de uno, gana el que está antes en la lista.
type Regla = (Papel, TipoDeSensor, &'static [&'static str]);

const DE_GPU: &[Regla] = &[
    (Papel::Temperatura, TipoDeSensor::Temperatura, &["GPU Core"]),
    (Papel::Uso, TipoDeSensor::Carga, &["GPU Core", "GPU Total"]),
    (
        Papel::Ventilador,
        TipoDeSensor::Ventilador,
        VENTILADOR_DE_GPU,
    ),
    (
        Papel::ControlDeVentilador,
        TipoDeSensor::ControlDeVentilador,
        VENTILADOR_DE_GPU,
    ),
    (
        Papel::Consumo,
        TipoDeSensor::Consumo,
        &["GPU Package", "GPU Power"],
    ),
    (
        Papel::MemoriaUsada,
        TipoDeSensor::Datos,
        &["GPU Memory Used", "D3D Dedicated Memory Used"],
    ),
    (
        Papel::MemoriaDisponible,
        TipoDeSensor::Datos,
        &["GPU Memory Free", "D3D Dedicated Memory Free"],
    ),
];

/// Con más de un ventilador, LHM los numera.
const VENTILADOR_DE_GPU: &[&str] = &["GPU Fan", "GPU Fan 1", "GPU Fan #1"];

const DE_CPU: &[Regla] = &[
    (
        Papel::Temperatura,
        TipoDeSensor::Temperatura,
        // `Tctl` va última porque en algunos Ryzen tiene un corrimiento.
        &[
            "Core (Tctl/Tdie)",
            "Core (Tdie)",
            "CPU Package",
            "CPU Cores",
            "Core (Tctl)",
        ],
    ),
    (Papel::Uso, TipoDeSensor::Carga, &["CPU Total"]),
    (
        Papel::Consumo,
        TipoDeSensor::Consumo,
        &["Package", "CPU Package"],
    ),
    (
        Papel::Reloj,
        TipoDeSensor::Reloj,
        &["Core #1", "CPU Core #1", "P-Core #1"],
    ),
];

const DE_RAM: &[Regla] = &[
    (Papel::Uso, TipoDeSensor::Carga, &["Memory"]),
    (Papel::MemoriaUsada, TipoDeSensor::Datos, &["Memory Used"]),
    (
        Papel::MemoriaDisponible,
        TipoDeSensor::Datos,
        &["Memory Available"],
    ),
];

/// Sin `Uso`: "Total Activity" llega a marcar 100 % con el disco quieto.
const DE_DISCO: &[Regla] = &[
    (
        Papel::Temperatura,
        TipoDeSensor::Temperatura,
        &["Composite Temperature", "Temperature"],
    ),
    (
        Papel::LecturaDeDisco,
        TipoDeSensor::Throughput,
        &["Read Rate"],
    ),
    (
        Papel::EscrituraDeDisco,
        TipoDeSensor::Throughput,
        &["Write Rate"],
    ),
];

/// Según la placa, los da el Super I/O u otro chip.
const DE_PLACA: &[Regla] = &[
    (
        Papel::VentiladorDeCpu,
        TipoDeSensor::Ventilador,
        &["CPU Fan", "CPU Fan #1"],
    ),
    (
        Papel::ControlDeVentiladorDeCpu,
        TipoDeSensor::ControlDeVentilador,
        &[
            "CPU Fan",
            "CPU Fan #1",
            "CPU Fan Control",
            "CPU Fan PWM Control",
        ],
    ),
];

/// Cómo empiezan los nombres de las zonas de la placa. Las que LHM solo numera, como
/// "Temperature #1", pueden ser una entrada sin conectar.
const ZONAS: [&str; 7] = [
    "System",
    "Motherboard",
    "CPU",
    "Chipset",
    "PCH",
    "VRM",
    "VSoC",
];

/// Le pone la clase al Componente de primer nivel y el papel a sus Sensores. A los
/// principales del CPU les saca además el 0 que no es una Lectura.
pub fn marcar(componente: &mut Componente, identificador: &str) {
    let (clase, reglas) = reconocer(identificador);
    componente.clase = clase;
    let mut sensores = Vec::new();
    juntar(componente, &mut sensores);
    aplicar(&mut sensores, reglas);
    match clase {
        ClaseDeComponente::PlacaMadre => marcar_el_resto_de_la_placa(&mut sensores),
        ClaseDeComponente::Cpu => descartar_ceros(&mut sensores),
        _ => {}
    }
}

/// Los identificadores de LHM empiezan con la clase, como `/gpu-nvidia/0`.
fn reconocer(identificador: &str) -> (ClaseDeComponente, &'static [Regla]) {
    match identificador.split('/').nth(1).unwrap_or_default() {
        "gpu-nvidia" | "gpu-amd" | "gpu-intel" | "gpu-intel-integrated" => {
            (ClaseDeComponente::Gpu, DE_GPU)
        }
        "amdcpu" | "intelcpu" | "genericcpu" => (ClaseDeComponente::Cpu, DE_CPU),
        "motherboard" => (ClaseDeComponente::PlacaMadre, DE_PLACA),
        "ram" => (ClaseDeComponente::Ram, DE_RAM),
        // La memoria virtual y los módulos: la que se mira es la física.
        "vram" | "memory" => (ClaseDeComponente::Ram, &[]),
        "hdd" | "ssd" | "nvme" => (ClaseDeComponente::Disco, DE_DISCO),
        _ => (ClaseDeComponente::Otro, &[]),
    }
}

/// Los Sensores del Componente y los de sus subcomponentes.
fn juntar<'a>(componente: &'a mut Componente, sensores: &mut Vec<&'a mut Sensor>) {
    sensores.extend(&mut componente.sensores);
    for subcomponente in &mut componente.subcomponentes {
        juntar(subcomponente, sensores);
    }
}

fn aplicar(sensores: &mut [&mut Sensor], reglas: &[Regla]) {
    for (papel, tipo, nombres) in reglas {
        let elegido = nombres.iter().find_map(|nombre| {
            sensores
                .iter()
                .position(|s| s.tipo == *tipo && s.nombre == *nombre)
        });
        if let Some(elegido) = elegido {
            sensores[elegido].papel = Some(*papel);
        }
    }
}

/// Sin permisos, LHM pone 0 en la temperatura y el consumo del CPU en vez de dejarlos
/// sin valor. Un CPU encendido nunca está en 0, salvo la Carga.
fn descartar_ceros(sensores: &mut [&mut Sensor]) {
    let principales = sensores
        .iter_mut()
        .filter(|s| s.papel.is_some_and(|papel| papel != Papel::Uso));
    for sensor in principales {
        sensor.lectura = sensor.lectura.filter(|lectura| *lectura != 0.0);
    }
}

/// Los otros ventiladores y las temperaturas: puede haber varios de cada uno.
fn marcar_el_resto_de_la_placa(sensores: &mut [&mut Sensor]) {
    for sensor in sensores.iter_mut().filter(|s| s.papel.is_none()) {
        let es_ventilador = sensor.nombre.to_lowercase().contains("fan");
        sensor.papel = match sensor.tipo {
            TipoDeSensor::Ventilador if es_ventilador => Some(Papel::Ventilador),
            TipoDeSensor::ControlDeVentilador if es_ventilador => Some(Papel::ControlDeVentilador),
            TipoDeSensor::Temperatura if ZONAS.iter().any(|z| sensor.nombre.starts_with(z)) => {
                Some(Papel::Temperatura)
            }
            _ => None,
        };
    }
}
