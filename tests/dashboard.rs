//! Primer punto de prueba de la spec: Instantáneas y teclas adentro, texto en
//! pantalla afuera. El reloj lo mueve cada test, así que nadie espera.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use pcmonitor::dashboard::{Dashboard, Orden};
use pcmonitor::fuente::{
    Componente, ErrorFatal, FuenteDeSensores, Id, Instantanea, Sensor, TipoDeSensor,
};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// Entrega, en orden, las Instantáneas que escribió el test.
struct FuenteGuionada(VecDeque<Result<Instantanea, ErrorFatal>>);

impl FuenteDeSensores for FuenteGuionada {
    fn instantanea(&mut self) -> Result<Instantanea, ErrorFatal> {
        self.0.pop_front().expect("el dashboard pidió de más")
    }
}

fn dashboard(guion: impl IntoIterator<Item = Result<Instantanea, ErrorFatal>>) -> Dashboard {
    Dashboard::new(
        Box::new(FuenteGuionada(guion.into_iter().collect())),
        Some("prueba".into()),
    )
}

fn componente(nombre: &str, sensores: Vec<Sensor>, subcomponentes: Vec<Componente>) -> Componente {
    Componente {
        id: Id::new(nombre),
        nombre: nombre.into(),
        sensores,
        subcomponentes,
    }
}

fn sensor(nombre: &str, tipo: TipoDeSensor, lectura: Option<f64>) -> Sensor {
    Sensor {
        id: Id::new(format!("{tipo:?}/{nombre}")),
        nombre: nombre.into(),
        tipo,
        lectura,
    }
}

fn instantanea(componentes: Vec<Componente>) -> Instantanea {
    Instantanea {
        componentes,
        limitaciones: vec![],
    }
}

fn pantalla(dashboard: &Dashboard, ancho: u16, alto: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(ancho, alto)).unwrap();
    terminal.draw(|frame| dashboard.dibujar(frame)).unwrap();
    let buffer = terminal.backend().buffer();
    buffer
        .content
        .chunks(ancho as usize)
        .map(|fila| fila.iter().map(|c| c.symbol()).collect::<String>())
        .map(|fila| fila.trim_end().to_string())
        .collect()
}

#[test]
fn muestra_el_arbol_con_subcomponentes_y_columnas_a_la_derecha() {
    let mut d = dashboard([Ok(instantanea(vec![componente(
        "Placa madre",
        vec![sensor("Zona", TipoDeSensor::Temperatura, Some(41.0))],
        vec![componente(
            "Super I/O",
            vec![
                sensor("CPU Fan", TipoDeSensor::Ventilador, Some(1220.0)),
                sensor("System", TipoDeSensor::Temperatura, Some(36.26)),
                sensor("VRM", TipoDeSensor::Temperatura, Some(108.5)),
            ],
            vec![],
        )],
    )]))]);

    d.avanzar(Instant::now()).unwrap();

    assert_eq!(
        pantalla(&d, 60, 11)[1..],
        [
            "Sensor                       Valor          Mín          Máx",
            "Placa madre",
            "  Temperatura",
            "    Zona                   41.0 °C            —            —",
            "  Super I/O",
            "    Temperatura",
            "      System               36.3 °C            —            —",
            "      VRM                 108.5 °C            —            —",
            "    Ventilador",
            "      CPU Fan             1220 RPM            —            —",
        ]
    );
}

#[test]
fn cada_valor_lleva_la_unidad_de_su_tipo_de_sensor() {
    use TipoDeSensor::*;
    let casos = [
        (Temperatura, 41.0, "41.0 °C"),
        (Consumo, 46.53, "46.5 W"),
        (Ventilador, 1220.0, "1220 RPM"),
        (ControlDeVentilador, 46.0, "46 %"),
        (Carga, 12.5, "12.5 %"),
        (Reloj, 4192.0, "4192 MHz"),
        (Voltaje, 1.272, "1.272 V"),
        (Corriente, 24.5, "24.5 A"),
        (Datos, 15.9, "15.9 GB"),
        (Throughput, 3.2, "3.2 MB/s"),
        (Tiempo, 8760.0, "8760 h"),
        (Timing, 16.0, "16"),
        (Nivel, 98.0, "98 %"),
        (Otro, 7.25, "7.25"),
    ];

    for (tipo, lectura, esperado) in casos {
        let mut d = dashboard([Ok(instantanea(vec![componente(
            "PC",
            vec![sensor("X", tipo, Some(lectura))],
            vec![],
        )]))]);
        d.avanzar(Instant::now()).unwrap();

        // Sin la columna del nombre: Valor, Mín y Máx, tal cual se ven.
        let fila = &pantalla(&d, 60, 5)[4];
        let valores = fila.trim_start().strip_prefix('X').unwrap().trim();
        assert_eq!(
            valores,
            format!("{esperado}            —            —"),
            "{tipo:?}"
        );
    }
}

#[test]
fn un_sensor_sin_lectura_muestra_una_raya_y_no_un_cero() {
    let mut d = dashboard([Ok(instantanea(vec![componente(
        "PC",
        vec![
            sensor("Vacío", TipoDeSensor::Carga, None),
            sensor("Quieto", TipoDeSensor::Carga, Some(0.0)),
        ],
        vec![],
    )]))]);

    d.avanzar(Instant::now()).unwrap();

    assert_eq!(
        pantalla(&d, 60, 6)[4..],
        [
            "    Vacío                        —            —            —",
            "    Quieto                   0.0 %            —            —",
        ]
    );
}

fn con_temperatura(lectura: f64) -> Result<Instantanea, ErrorFatal> {
    Ok(instantanea(vec![componente(
        "PC",
        vec![sensor("CPU", TipoDeSensor::Temperatura, Some(lectura))],
        vec![],
    )]))
}

#[test]
fn pide_una_instantanea_por_segundo() {
    let mut d = dashboard([
        con_temperatura(41.0),
        con_temperatura(42.0),
        con_temperatura(43.0),
    ]);
    let inicio = Instant::now();
    let ms = Duration::from_millis;
    let visible = |d: &Dashboard, valor: &str| pantalla(d, 60, 5)[4].contains(valor);

    d.avanzar(inicio).unwrap();
    assert!(visible(&d, "41.0 °C"));
    assert_eq!(d.espera(inicio), ms(1000));

    d.avanzar(inicio + ms(999)).unwrap();
    assert!(visible(&d, "41.0 °C"));
    assert_eq!(d.espera(inicio + ms(999)), ms(1));

    d.avanzar(inicio + ms(1000)).unwrap();
    assert!(visible(&d, "42.0 °C"));

    // Tras una pausa larga pide una sola vez: no intenta recuperar las perdidas.
    d.avanzar(inicio + ms(9000)).unwrap();
    d.avanzar(inicio + ms(9001)).unwrap();
    assert!(visible(&d, "43.0 °C"));
}

#[test]
fn el_nombre_del_escenario_esta_siempre_en_pantalla() {
    let mut d = dashboard([con_temperatura(41.0)]);
    assert!(pantalla(&d, 60, 5)[0].contains("prueba"), "antes de pedir");

    d.avanzar(Instant::now()).unwrap();
    assert!(pantalla(&d, 60, 5)[0].contains("prueba"));
    assert!(pantalla(&d, 24, 1)[0].contains("prueba"), "terminal chica");
}

#[test]
fn sin_escenario_no_habla_de_datos_falsos() {
    let fuente = FuenteGuionada([con_temperatura(41.0)].into());
    let mut d = Dashboard::new(Box::new(fuente), None);

    d.avanzar(Instant::now()).unwrap();

    assert_eq!(pantalla(&d, 60, 5)[0], "PCMonitor");
}

#[test]
fn q_esc_y_ctrl_c_cierran_la_app() {
    let mut d = dashboard([]);
    let tecla = |codigo, modificadores| KeyEvent::new(codigo, modificadores);

    for salir in [
        tecla(KeyCode::Char('q'), KeyModifiers::NONE),
        tecla(KeyCode::Esc, KeyModifiers::NONE),
        tecla(KeyCode::Char('c'), KeyModifiers::CONTROL),
        // Así llega con Bloq Mayús.
        tecla(KeyCode::Char('C'), KeyModifiers::CONTROL),
    ] {
        assert_eq!(d.tecla(salir), Orden::Salir, "{salir:?}");
    }

    let soltar_q = KeyEvent::new_with_kind(
        KeyCode::Char('q'),
        KeyModifiers::NONE,
        KeyEventKind::Release,
    );
    for seguir in [
        tecla(KeyCode::Char('c'), KeyModifiers::NONE),
        tecla(KeyCode::Char('x'), KeyModifiers::NONE),
        soltar_q,
    ] {
        assert_eq!(d.tecla(seguir), Orden::Seguir, "{seguir:?}");
    }
}

#[test]
fn un_error_fatal_de_la_fuente_llega_con_su_mensaje() {
    let mut d = dashboard([
        con_temperatura(41.0),
        Err(ErrorFatal("La Fuente dejó de responder".into())),
    ]);
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();

    let error = d.avanzar(inicio + Duration::from_secs(1)).unwrap_err();

    assert_eq!(error.to_string(), "La Fuente dejó de responder");
}
