//! Lo que comparten los tests del dashboard: la Fuente guionada y la pantalla.

// Cada archivo de tests usa una parte.
#![allow(dead_code)]

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use pcmonitor::dashboard::Dashboard;
use pcmonitor::fuente::{
    ClaseDeComponente, Componente, ErrorFatal, FuenteDeSensores, Id, Instantanea, Papel, Sensor,
    TipoDeSensor,
};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// La hora que muestra el dashboard en los tests.
pub const HORA: &str = "17:30:21";

/// Entrega, en orden, lo que escribió el test. `None` es que todavía no hay respuesta.
pub struct FuenteGuionada(pub VecDeque<Option<Result<Instantanea, ErrorFatal>>>);

impl FuenteDeSensores for FuenteGuionada {
    fn instantanea(&mut self) -> Option<Result<Instantanea, ErrorFatal>> {
        self.0.pop_front().expect("el dashboard pidió de más")
    }
}

pub fn dashboard(guion: impl IntoIterator<Item = Result<Instantanea, ErrorFatal>>) -> Dashboard {
    dashboard_con_demoras(guion.into_iter().map(Some))
}

pub fn dashboard_con_demoras(
    guion: impl IntoIterator<Item = Option<Result<Instantanea, ErrorFatal>>>,
) -> Dashboard {
    Dashboard::new(
        Box::new(FuenteGuionada(guion.into_iter().collect())),
        Some("prueba".into()),
        || HORA.into(),
        true,
        None,
    )
}

pub fn componente(
    nombre: &str,
    sensores: Vec<Sensor>,
    subcomponentes: Vec<Componente>,
) -> Componente {
    Componente {
        id: Id::new(nombre),
        nombre: nombre.into(),
        clase: ClaseDeComponente::Otro,
        sensores,
        subcomponentes,
    }
}

pub fn sensor(nombre: &str, tipo: TipoDeSensor, lectura: Option<f64>) -> Sensor {
    Sensor {
        id: Id::new(format!("{tipo:?}/{nombre}")),
        nombre: nombre.into(),
        tipo,
        papel: None,
        lectura,
    }
}

pub fn instantanea(componentes: Vec<Componente>) -> Instantanea {
    Instantanea {
        componentes,
        limitaciones: vec![],
    }
}

pub fn dibujar(dashboard: &mut Dashboard, ancho: u16, alto: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(ancho, alto)).unwrap();
    terminal.draw(|frame| dashboard.dibujar(frame)).unwrap();
    terminal.backend().buffer().clone()
}

pub fn pantalla(dashboard: &mut Dashboard, ancho: u16, alto: u16) -> Vec<String> {
    dibujar(dashboard, ancho, alto)
        .content
        .chunks(ancho as usize)
        .map(|fila| fila.iter().map(|c| c.symbol()).collect::<String>())
        .map(|fila| fila.trim_end().to_string())
        .collect()
}

pub fn tecla(codigo: KeyCode) -> KeyEvent {
    KeyEvent::new(codigo, KeyModifiers::NONE)
}

pub fn apretar(d: &mut Dashboard, teclas: impl IntoIterator<Item = KeyCode>) {
    for codigo in teclas {
        d.tecla(tecla(codigo));
    }
}

pub fn principal(
    componente: &str,
    nombre: &str,
    tipo: TipoDeSensor,
    papel: Papel,
    lectura: f64,
) -> Sensor {
    Sensor {
        id: Id::new(format!("{componente}/{tipo:?}/{nombre}")),
        papel: Some(papel),
        ..sensor(nombre, tipo, Some(lectura))
    }
}

pub fn de_clase(clase: ClaseDeComponente, componente: Componente) -> Componente {
    Componente {
        clase,
        ..componente
    }
}

/// Las Lecturas de un momento: temperatura, uso, ventilador, consumo y el quinto dato.
pub type Momento = [f64; 5];

pub fn gpu([temperatura, uso, ventilador, consumo, memoria]: Momento) -> Componente {
    use TipoDeSensor::*;
    let s = |nombre, tipo, papel, lectura| principal("gpu", nombre, tipo, papel, lectura);
    let sensores = vec![
        s("Núcleo", Temperatura, Papel::Temperatura, temperatura),
        sensor("Punto caliente", Temperatura, None),
        s("Núcleo", Carga, Papel::Uso, uso),
        s("Ventilador #1", Ventilador, Papel::Ventilador, ventilador),
        s("Total", Consumo, Papel::Consumo, consumo),
        s("VRAM usada", Datos, Papel::MemoriaUsada, memoria),
    ];
    let gpu = componente("NVIDIA GeForce GTX 1650", sensores, vec![]);
    de_clase(ClaseDeComponente::Gpu, gpu)
}

/// El CPU y la placa, que es la que mide su ventilador.
pub fn cpu([temperatura, uso, ventilador, consumo, reloj]: Momento) -> [Componente; 2] {
    use TipoDeSensor::*;
    let s = |nombre, tipo, papel, lectura| principal("cpu", nombre, tipo, papel, lectura);
    let sensores = vec![
        s("Total", Carga, Papel::Uso, uso),
        s("Paquete", Consumo, Papel::Consumo, consumo),
        s("Núcleo #1", Reloj, Papel::Reloj, reloj),
        s("Tctl/Tdie", Temperatura, Papel::Temperatura, temperatura),
    ];
    let cpu = componente("AMD Ryzen 7 5700X", sensores, vec![]);
    let fan = s("CPU Fan", Ventilador, Papel::VentiladorDeCpu, ventilador);
    let super_io = componente("Super I/O", vec![fan], vec![]);
    let placa = componente("Placa madre B550", vec![], vec![super_io]);
    [
        de_clase(ClaseDeComponente::PlacaMadre, placa),
        de_clase(ClaseDeComponente::Cpu, cpu),
    ]
}

pub fn pc(de_la_gpu: Momento, del_cpu: Momento) -> Vec<Componente> {
    // La Fuente no entrega la GPU primero.
    let mut componentes: Vec<_> = cpu(del_cpu).into();
    componentes.push(gpu(de_la_gpu));
    componentes
}

/// Un dashboard que ya mostró todas esas Instantáneas, una por segundo.
pub fn abrir(guion: impl IntoIterator<Item = Vec<Componente>>) -> Dashboard {
    recorrer(guion.into_iter().map(instantanea).collect())
}

pub fn recorrer(guion: Vec<Instantanea>) -> Dashboard {
    let cantidad = guion.len() as u64;
    let mut d = dashboard(guion.into_iter().map(Ok::<_, ErrorFatal>));
    let inicio = Instant::now();
    for segundo in 0..cantidad {
        d.avanzar(inicio + Duration::from_secs(segundo)).unwrap();
    }
    d
}

pub const NORMAL: Momento = [50.0, 20.0, 1000.0, 40.0, 2.0];

/// La RAM como la entrega la Fuente: la virtual primero, la física y un módulo.
pub fn ram(uso: f64) -> [Componente; 3] {
    use TipoDeSensor::*;
    let s = |nombre, tipo, papel, lectura| principal("ram", nombre, tipo, papel, lectura);
    let virtual_ = Sensor {
        id: Id::new("virtual/Memoria"),
        ..sensor("Memoria", Carga, Some(99.0))
    };
    let fisica = vec![
        s("Memoria", Carga, Papel::Uso, uso),
        s("Usada", Datos, Papel::MemoriaUsada, 17.3),
        s("Disponible", Datos, Papel::MemoriaDisponible, 14.7),
    ];
    let modulo = sensor("DIMM #1", Temperatura, Some(41.3));
    [
        componente("Memoria virtual", vec![virtual_], vec![]),
        componente("DDR4 32 GB", fisica, vec![]),
        componente("Módulo #1", vec![modulo], vec![]),
    ]
    .map(|c| de_clase(ClaseDeComponente::Ram, c))
}

pub fn disco(nombre: &str, temperatura: f64) -> Componente {
    use TipoDeSensor::*;
    let s = |sensor, tipo, papel, lectura| principal(nombre, sensor, tipo, papel, lectura);
    let sensores = vec![
        s("Compuesta", Temperatura, Papel::Temperatura, temperatura),
        s("Leído", Throughput, Papel::LecturaDeDisco, 142.5),
        s("Escrito", Throughput, Papel::EscrituraDeDisco, 36.2),
    ];
    let disco = componente(nombre, sensores, vec![]);
    de_clase(ClaseDeComponente::Disco, disco)
}

/// Los títulos de los paneles, en orden, con `►` en el enfocado.
pub fn paneles(d: &mut Dashboard) -> Vec<String> {
    let filas = pantalla(d, 150, 40);
    let vigas = filas[1..34].iter().filter(|fila| fila.contains('━'));
    let pedazos = vigas.flat_map(|fila| fila.split(['━', '┏', '┳', '┓', '┣', '┻', '┫', '┃', '╋']));
    pedazos
        .map(str::trim)
        .filter(|texto| {
            texto
                .trim_start_matches('►')
                .starts_with(|c: char| c.is_ascii_digit())
        })
        .map(String::from)
        .collect()
}

/// Los números que faltan hasta `total` son discos: "Disco 4", "Disco 5"...
pub fn con_muchos(total: usize) -> Vec<Componente> {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes.extend((4..=total).map(|n| disco(&format!("Disco {n}"), n as f64)));
    componentes
}
