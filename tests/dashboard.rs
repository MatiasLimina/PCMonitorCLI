//! Primer punto de prueba de la spec: Instantáneas y teclas adentro, texto en
//! pantalla afuera. El reloj lo mueve cada test, así que nadie espera.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use pcmonitor::dashboard::{Dashboard, Orden};
use pcmonitor::fuente::{
    Componente, ErrorFatal, FuenteDeSensores, Id, Instantanea, Limitacion, Sensor, TipoDeSensor,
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

fn pantalla(dashboard: &mut Dashboard, ancho: u16, alto: u16) -> Vec<String> {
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

fn tecla(codigo: KeyCode) -> KeyEvent {
    KeyEvent::new(codigo, KeyModifiers::NONE)
}

/// Las filas del Árbol sin los valores, en una terminal con lugar para `alto` filas.
fn arbol(dashboard: &mut Dashboard, alto: u16) -> Vec<String> {
    // Arriba van el título y el encabezado. Los valores ocupan 41 columnas.
    let filas = pantalla(dashboard, 80, alto + 2).split_off(2);
    let sin_valores = |fila: String| fila.chars().take(39).collect::<String>();
    filas
        .into_iter()
        .map(|fila| sin_valores(fila).trim_end().to_string())
        .filter(|fila| !fila.is_empty())
        .collect()
}

#[test]
fn al_abrir_solo_se_ven_los_caminos_hasta_temperatura() {
    let s = |tipo| sensor("X", tipo, Some(1.0));
    let mut d = dashboard([Ok(instantanea(vec![
        componente(
            "Placa",
            vec![s(TipoDeSensor::Voltaje)],
            vec![
                componente(
                    "Super I/O",
                    vec![s(TipoDeSensor::Ventilador), s(TipoDeSensor::Temperatura)],
                    vec![],
                ),
                componente("Red", vec![s(TipoDeSensor::Throughput)], vec![]),
            ],
        ),
        componente("RAM", vec![s(TipoDeSensor::Carga)], vec![]),
    ]))]);

    d.avanzar(Instant::now()).unwrap();

    assert_eq!(
        arbol(&mut d, 20),
        [
            "> ▼ Placa",
            "    ► Voltaje",
            "    ▼ Super I/O",
            "      ▼ Temperatura",
            "          X",
            "      ► Ventilador",
            "    ► Red",
            "  ► RAM",
        ]
    );
}

/// Un CPU con dos Tipos de sensor y una placa con un subcomponente.
fn pc() -> Result<Instantanea, ErrorFatal> {
    Ok(instantanea(vec![
        componente(
            "CPU",
            vec![
                sensor("Tdie", TipoDeSensor::Temperatura, Some(50.0)),
                sensor("Total", TipoDeSensor::Carga, Some(10.0)),
            ],
            vec![],
        ),
        componente(
            "Placa",
            vec![],
            vec![componente(
                "Super I/O",
                vec![sensor("VRM", TipoDeSensor::Temperatura, Some(48.0))],
                vec![],
            )],
        ),
    ]))
}

#[test]
fn e_expande_todo_y_c_colapsa_todo() {
    let mut d = dashboard([pc()]);
    d.avanzar(Instant::now()).unwrap();

    d.tecla(tecla(KeyCode::Char('c')));
    assert_eq!(arbol(&mut d, 20), ["> ► CPU", "  ► Placa"]);

    d.tecla(tecla(KeyCode::Char('e')));
    assert_eq!(
        arbol(&mut d, 20),
        [
            "> ▼ CPU",
            "    ▼ Temperatura",
            "        Tdie",
            "    ▼ Carga",
            "        Total",
            "  ▼ Placa",
            "    ▼ Super I/O",
            "      ▼ Temperatura",
            "          VRM",
        ]
    );
}

fn apretar(d: &mut Dashboard, teclas: impl IntoIterator<Item = KeyCode>) {
    for codigo in teclas {
        d.tecla(tecla(codigo));
    }
}

/// La fila seleccionada, sin sangría ni marcas. Falla si no está en pantalla.
fn seleccion(d: &mut Dashboard, alto: u16) -> String {
    let filas = arbol(d, alto);
    let marcadas: Vec<_> = filas.iter().filter_map(|f| f.strip_prefix('>')).collect();
    assert_eq!(
        marcadas.len(),
        1,
        "tiene que haber una selección: {filas:#?}"
    );
    marcadas[0].trim_start_matches([' ', '▼', '►']).to_string()
}

/// Un Componente "PC" con los Sensores T1 a T20: 22 filas a la vista.
fn lista_larga() -> Dashboard {
    let sensores = (1..=20)
        .map(|i| sensor(&format!("T{i}"), TipoDeSensor::Temperatura, Some(40.0)))
        .collect();
    let mut d = dashboard([Ok(instantanea(vec![componente("PC", sensores, vec![])]))]);
    d.avanzar(Instant::now()).unwrap();
    d
}

#[test]
fn las_flechas_y_j_k_mueven_de_a_una_fila_sin_pasarse() {
    for (abajo, arriba) in [
        (KeyCode::Down, KeyCode::Up),
        (KeyCode::Char('j'), KeyCode::Char('k')),
    ] {
        let mut d = lista_larga();

        apretar(&mut d, [abajo, abajo]);
        assert_eq!(seleccion(&mut d, 30), "T1");
        apretar(&mut d, [arriba]);
        assert_eq!(seleccion(&mut d, 30), "Temperatura");
        apretar(&mut d, [arriba, arriba, arriba]);
        assert_eq!(seleccion(&mut d, 30), "PC");
        apretar(&mut d, [abajo; 50]);
        assert_eq!(seleccion(&mut d, 30), "T20");
    }
}

#[test]
fn home_end_y_g_van_a_los_extremos() {
    for (inicio, fin) in [
        (KeyCode::Home, KeyCode::End),
        (KeyCode::Char('g'), KeyCode::Char('G')),
    ] {
        let mut d = lista_larga();

        apretar(&mut d, [fin]);
        assert_eq!(seleccion(&mut d, 5), "T20");
        apretar(&mut d, [inicio]);
        assert_eq!(seleccion(&mut d, 5), "PC");
    }
}

#[test]
fn la_seleccion_queda_visible_y_la_pantalla_se_mueve_solo_si_hace_falta() {
    let mut d = lista_larga();
    let primera = |d: &mut Dashboard| arbol(d, 5)[0].trim_start_matches([' ', '>']).to_string();

    for _ in 0..21 {
        apretar(&mut d, [KeyCode::Down]);
        seleccion(&mut d, 5);
    }
    assert_eq!(primera(&mut d), "T16");

    apretar(&mut d, [KeyCode::Up; 4]);
    assert_eq!(seleccion(&mut d, 5), "T16");
    assert_eq!(primera(&mut d), "T16", "todavía entraba");

    apretar(&mut d, [KeyCode::Up]);
    assert_eq!(primera(&mut d), "T15");
}

#[test]
fn re_pag_y_av_pag_avanzan_lo_que_entra_en_pantalla() {
    let mut d = lista_larga();
    assert_eq!(seleccion(&mut d, 5), "PC");

    apretar(&mut d, [KeyCode::PageDown]);
    assert_eq!(seleccion(&mut d, 5), "T4");
    assert_eq!(arbol(&mut d, 5)[4].trim(), "T8", "pasa la página entera");

    apretar(&mut d, [KeyCode::PageDown; 9]);
    assert_eq!(seleccion(&mut d, 5), "T20");
    assert_eq!(arbol(&mut d, 5).len(), 5, "no deja lugar vacío al final");

    apretar(&mut d, [KeyCode::PageUp]);
    assert_eq!(seleccion(&mut d, 5), "T15");

    apretar(&mut d, [KeyCode::PageUp; 9]);
    assert_eq!(seleccion(&mut d, 5), "PC");
}

#[test]
fn al_cambiar_el_alto_la_seleccion_sigue_visible_y_no_queda_lugar_vacio() {
    let mut d = lista_larga();
    apretar(&mut d, [KeyCode::End]);
    assert_eq!(seleccion(&mut d, 30), "T20");

    assert_eq!(seleccion(&mut d, 5), "T20", "al achicar");
    assert_eq!(arbol(&mut d, 5).len(), 5);
    assert_eq!(arbol(&mut d, 30).len(), 22, "al agrandar");
}

#[test]
fn moverse_sin_componentes_no_rompe_nada() {
    let mut d = dashboard([Ok(instantanea(vec![]))]);
    let teclas = [
        KeyCode::Down,
        KeyCode::Up,
        KeyCode::PageDown,
        KeyCode::PageUp,
        KeyCode::Home,
        KeyCode::End,
        KeyCode::Enter,
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::Char('e'),
        KeyCode::Char('c'),
    ];

    apretar(&mut d, teclas);
    d.avanzar(Instant::now()).unwrap();
    apretar(&mut d, teclas);

    assert_eq!(arbol(&mut d, 5), [""; 0]);
}

#[test]
fn enter_y_espacio_alternan_la_rama_seleccionada() {
    for alternar in [KeyCode::Enter, KeyCode::Char(' ')] {
        let mut d = dashboard([pc()]);
        d.avanzar(Instant::now()).unwrap();
        let abierto = arbol(&mut d, 20);

        apretar(&mut d, [alternar]);
        assert_eq!(
            arbol(&mut d, 20),
            [
                "> ► CPU",
                "  ▼ Placa",
                "    ▼ Super I/O",
                "      ▼ Temperatura",
                "          VRM",
            ]
        );
        apretar(&mut d, [alternar]);
        assert_eq!(arbol(&mut d, 20), abierto);

        // Un Sensor no tiene nada que abrir.
        apretar(&mut d, [KeyCode::Down, KeyCode::Down]);
        let en_sensor = arbol(&mut d, 20);
        apretar(&mut d, [alternar]);
        assert_eq!(arbol(&mut d, 20), en_sensor);
    }
}

#[test]
fn izquierda_colapsa_o_sube_al_padre_y_derecha_expande() {
    let mut d = dashboard([pc()]);
    d.avanzar(Instant::now()).unwrap();
    apretar(&mut d, [KeyCode::End]);
    assert_eq!(seleccion(&mut d, 20), "VRM");

    apretar(&mut d, [KeyCode::Left]);
    assert_eq!(seleccion(&mut d, 20), "Temperatura");
    apretar(&mut d, [KeyCode::Left]);
    assert_eq!(arbol(&mut d, 20)[6..], [">     ► Temperatura"]);
    apretar(&mut d, [KeyCode::Left]);
    assert_eq!(seleccion(&mut d, 20), "Super I/O");
    apretar(&mut d, [KeyCode::Left, KeyCode::Left]);
    assert_eq!(seleccion(&mut d, 20), "Placa");
    // Colapsa la raíz; de ahí no hay adónde subir.
    apretar(&mut d, [KeyCode::Left, KeyCode::Left]);
    let cerrado = arbol(&mut d, 20);
    assert_eq!(cerrado[4..], ["> ► Placa"]);

    // Las ramas de adentro vuelven como estaban.
    apretar(&mut d, [KeyCode::Right]);
    assert_eq!(arbol(&mut d, 20)[4..], ["> ▼ Placa", "    ► Super I/O"]);
    // Sobre una rama ya abierta no hace nada.
    apretar(&mut d, [KeyCode::Right]);
    assert_eq!(arbol(&mut d, 20)[4..], ["> ▼ Placa", "    ► Super I/O"]);
}

#[test]
fn colapsar_todo_deja_la_seleccion_en_el_componente_que_la_contenia() {
    let mut d = dashboard([pc()]);
    d.avanzar(Instant::now()).unwrap();
    apretar(&mut d, [KeyCode::End, KeyCode::Char('c')]);

    assert_eq!(arbol(&mut d, 20), ["  ► CPU", "> ► Placa"]);
}

#[test]
fn expandir_todo_no_mueve_la_seleccion() {
    let mut d = dashboard([pc()]);
    d.avanzar(Instant::now()).unwrap();
    apretar(&mut d, [KeyCode::End, KeyCode::Char('e')]);

    assert_eq!(seleccion(&mut d, 4), "VRM");
}

/// Un Componente con esos Sensores, todos de Temperatura.
fn con_sensores(nombre: &str, sensores: &[&str]) -> Componente {
    let sensor = |s: &&str| sensor(s, TipoDeSensor::Temperatura, Some(40.0));
    componente(nombre, sensores.iter().map(sensor).collect(), vec![])
}

#[test]
fn un_refresco_no_cambia_la_seleccion_ni_lo_expandido() {
    let gpu = componente(
        "GPU",
        vec![sensor("Núcleo", TipoDeSensor::Temperatura, Some(44.0))],
        vec![],
    );
    let mut con_gpu = pc().unwrap();
    con_gpu.componentes.insert(0, gpu);
    let mut d = dashboard([pc(), pc(), Ok(con_gpu)]);
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    // Al revés de como arranca: Carga abierta y Temperatura cerrada.
    apretar(&mut d, [KeyCode::Down, KeyCode::Left]);
    apretar(&mut d, [KeyCode::Down, KeyCode::Right, KeyCode::Down]);
    let antes = arbol(&mut d, 20);
    assert_eq!(
        antes[..4],
        [
            "  ▼ CPU",
            "    ► Temperatura",
            "    ▼ Carga",
            ">       Total",
        ]
    );

    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    assert_eq!(arbol(&mut d, 20), antes);

    // Aparece un Componente arriba: la selección sigue en el mismo Sensor.
    d.avanzar(inicio + Duration::from_secs(2)).unwrap();
    let despues = arbol(&mut d, 20);
    assert_eq!(despues[0], "  ▼ GPU");
    assert_eq!(despues[3..], antes);
}

#[test]
fn si_desaparece_lo_seleccionado_la_seleccion_pasa_a_lo_mas_cercano() {
    let mut d = dashboard([
        Ok(instantanea(vec![
            con_sensores("CPU", &["A", "B", "C"]),
            con_sensores("GPU", &["D"]),
        ])),
        Ok(instantanea(vec![
            con_sensores("CPU", &["A", "C"]),
            con_sensores("GPU", &["D"]),
        ])),
        Ok(instantanea(vec![con_sensores("CPU", &["A", "C"])])),
        Ok(instantanea(vec![])),
        Ok(instantanea(vec![con_sensores("CPU", &["A"])])),
    ]);
    let inicio = Instant::now();
    let segundo = |s| inicio + Duration::from_secs(s);

    d.avanzar(segundo(0)).unwrap();
    apretar(&mut d, [KeyCode::Down; 3]);
    assert_eq!(seleccion(&mut d, 20), "B");

    d.avanzar(segundo(1)).unwrap();
    assert_eq!(seleccion(&mut d, 20), "C", "la que sigue");

    apretar(&mut d, [KeyCode::End]);
    d.avanzar(segundo(2)).unwrap();
    assert_eq!(seleccion(&mut d, 20), "C", "no hay siguiente: la anterior");

    d.avanzar(segundo(3)).unwrap();
    assert_eq!(arbol(&mut d, 20), [""; 0]);
    d.avanzar(segundo(4)).unwrap();
    assert_eq!(seleccion(&mut d, 20), "CPU", "vuelve a haber filas");
}

#[test]
fn una_rama_que_desaparece_vuelve_como_estaba() {
    let vacia = || Ok(instantanea(vec![]));
    let mut d = dashboard([pc(), vacia(), pc()]);
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    apretar(&mut d, [KeyCode::Char('c')]);

    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    d.avanzar(inicio + Duration::from_secs(2)).unwrap();

    assert_eq!(arbol(&mut d, 20), ["> ► CPU", "  ► Placa"]);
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

    d.tecla(tecla(KeyCode::Char('e')));

    assert_eq!(
        pantalla(&mut d, 60, 11)[1..],
        [
            "  Sensor                   Valor            Mín          Máx",
            "> ▼ Placa madre",
            "    ▼ Temperatura",
            "        Zona             41.0 °C        41.0 °C      41.0 °C",
            "    ▼ Super I/O",
            "      ▼ Temperatura",
            "          System         36.3 °C        36.3 °C      36.3 °C",
            "          VRM           108.5 °C       108.5 °C     108.5 °C",
            "      ▼ Ventilador",
            "          CPU Fan       1220 RPM       1220 RPM     1220 RPM",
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
        d.tecla(tecla(KeyCode::Char('e')));

        // Valor, Mín y Máx.
        assert_eq!(
            valores(&mut d, "X"),
            format!("{esperado} {esperado} {esperado}"),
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

    d.tecla(tecla(KeyCode::Char('e')));

    assert_eq!(
        pantalla(&mut d, 60, 6)[4..],
        [
            "        Vacío                  —              —            —",
            "        Quieto             0.0 %          0.0 %        0.0 %",
        ]
    );
}

/// Avanza un refresco por segundo y devuelve, tras cada uno, lo que muestra el
/// Sensor "CPU".
fn refrescar(d: &mut Dashboard, cantidad: usize) -> Vec<String> {
    let ahora = Instant::now();
    let inicio = ahora + d.espera(ahora);
    (0..cantidad)
        .map(|i| {
            d.avanzar(inicio + Duration::from_secs(i as u64)).unwrap();
            valores(d, "CPU")
        })
        .collect()
}

/// Lo que muestra un Sensor: Valor, flecha, Mín y Máx, separados por un espacio.
fn valores(d: &mut Dashboard, sensor: &str) -> String {
    let filas = pantalla(d, 60, 20);
    let columnas = |fila: &String| fila.split_whitespace().map(String::from).collect();
    filas
        .iter()
        .map(columnas)
        .find(|columnas: &Vec<String>| columnas.first().is_some_and(|c| c == sensor))
        .unwrap_or_else(|| panic!("no está el Sensor {sensor}: {filas:#?}"))[1..]
        .join(" ")
}

#[test]
fn min_y_max_se_acumulan_por_id() {
    // Dos Sensores con el mismo nombre, uno en un subcomponente.
    let placa = |arriba, abajo| {
        let sensor = |id: &str, lectura| Sensor {
            id: Id::new(id),
            ..sensor("Zona", TipoDeSensor::Temperatura, Some(lectura))
        };
        let chip = componente("Chip", vec![sensor("b", abajo)], vec![]);
        Ok(instantanea(vec![componente(
            "Placa",
            vec![sensor("a", arriba)],
            vec![chip],
        )]))
    };
    let mut d = dashboard([placa(41.0, 70.0), placa(45.5, 60.0), placa(43.0, 65.0)]);
    let inicio = Instant::now();
    for segundo in 0..3 {
        d.avanzar(inicio + Duration::from_secs(segundo)).unwrap();
    }

    assert_eq!(
        pantalla(&mut d, 60, 8)[4..],
        [
            "        Zona             43.0 °C ↓      41.0 °C      45.5 °C",
            "    ▼ Chip",
            "      ▼ Temperatura",
            "          Zona           65.0 °C ↑      60.0 °C      70.0 °C",
        ]
    );
}

#[test]
fn r_reinicia_min_y_max_desde_ese_momento() {
    let mut d = dashboard([41.0, 45.5, 43.0, 44.0].map(con_temperatura));
    refrescar(&mut d, 3);

    apretar(&mut d, [KeyCode::Char('r')]);
    assert!(
        valores(&mut d, "CPU").ends_with("43.0 °C 43.0 °C"),
        "al apretar"
    );

    let filas = refrescar(&mut d, 1);
    assert!(filas[0].ends_with("43.0 °C 44.0 °C"), "{filas:?}");
}

#[test]
fn la_flecha_dice_como_cambio_la_lectura_desde_el_refresco_anterior() {
    let mut d = dashboard([41.0, 45.5, 45.5, 38.0].map(con_temperatura));

    assert_eq!(
        refrescar(&mut d, 4),
        [
            "41.0 °C 41.0 °C 41.0 °C",
            "45.5 °C ↑ 41.0 °C 45.5 °C",
            "45.5 °C 41.0 °C 45.5 °C",
            "38.0 °C ↓ 38.0 °C 45.5 °C",
        ]
    );
}

/// Un Sensor "CPU" con esa Lectura, o ninguna, y otro que nunca falta.
fn cpu(lectura: Option<f64>) -> Vec<Sensor> {
    vec![
        sensor("CPU", TipoDeSensor::Temperatura, lectura),
        sensor("Fijo", TipoDeSensor::Temperatura, Some(30.0)),
    ]
}

fn con_sensores_de_pc(sensores: Vec<Sensor>) -> Result<Instantanea, ErrorFatal> {
    Ok(instantanea(vec![componente("PC", sensores, vec![])]))
}

#[test]
fn sin_lectura_no_hay_flecha_y_se_conservan_min_y_max() {
    let lecturas = [None, Some(41.0), None, Some(45.5), Some(44.0)];
    let mut d = dashboard(lecturas.map(|l| con_sensores_de_pc(cpu(l))));

    assert_eq!(
        refrescar(&mut d, 5),
        [
            "— — —",
            "41.0 °C 41.0 °C 41.0 °C",
            "— 41.0 °C 41.0 °C",
            // La anterior no tenía Lectura: no hay con qué comparar.
            "45.5 °C 41.0 °C 45.5 °C",
            "44.0 °C ↓ 41.0 °C 45.5 °C",
        ]
    );
}

#[test]
fn r_sin_lectura_deja_min_y_max_vacios_hasta_la_proxima() {
    let lecturas = [Some(41.0), None, Some(45.5)];
    let mut d = dashboard(lecturas.map(|l| con_sensores_de_pc(cpu(l))));
    refrescar(&mut d, 2);

    apretar(&mut d, [KeyCode::Char('r')]);
    assert_eq!(valores(&mut d, "CPU"), "— — —");

    assert_eq!(refrescar(&mut d, 1), ["45.5 °C 45.5 °C 45.5 °C"]);
}

/// Un Sensor que está, desaparece y vuelve con otra Lectura.
fn intermitente() -> Dashboard {
    let sin_cpu = cpu(None).split_off(1);
    dashboard([
        con_sensores_de_pc(cpu(Some(41.0))),
        con_sensores_de_pc(sin_cpu),
        con_sensores_de_pc(cpu(Some(38.0))),
    ])
}

#[test]
fn un_sensor_que_desaparece_no_se_muestra_y_si_vuelve_retoma_min_y_max() {
    let mut d = intermitente();
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    assert_eq!(valores(&mut d, "CPU"), "41.0 °C 41.0 °C 41.0 °C");

    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    assert_eq!(arbol(&mut d, 10)[2..], ["        Fijo"]);

    d.avanzar(inicio + Duration::from_secs(2)).unwrap();
    assert_eq!(valores(&mut d, "CPU"), "38.0 °C 38.0 °C 41.0 °C");
}

#[test]
fn r_tambien_reinicia_los_sensores_que_no_estan() {
    let mut d = intermitente();
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    d.avanzar(inicio + Duration::from_secs(1)).unwrap();

    apretar(&mut d, [KeyCode::Char('r')]);

    d.avanzar(inicio + Duration::from_secs(2)).unwrap();
    assert_eq!(valores(&mut d, "CPU"), "38.0 °C 38.0 °C 38.0 °C");
}

fn con_temperatura(lectura: f64) -> Result<Instantanea, ErrorFatal> {
    let cpu = sensor("CPU", TipoDeSensor::Temperatura, Some(lectura));
    con_sensores_de_pc(vec![cpu])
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
    let visible = |d: &mut Dashboard, valor: &str| pantalla(d, 60, 5)[4].contains(valor);

    d.avanzar(inicio).unwrap();
    assert!(visible(&mut d, "41.0 °C"));
    assert_eq!(d.espera(inicio), ms(1000));

    d.avanzar(inicio + ms(999)).unwrap();
    assert!(visible(&mut d, "41.0 °C"));
    assert_eq!(d.espera(inicio + ms(999)), ms(1));

    d.avanzar(inicio + ms(1000)).unwrap();
    assert!(visible(&mut d, "42.0 °C"));

    // Tras una pausa larga pide una sola vez: no intenta recuperar las perdidas.
    d.avanzar(inicio + ms(9000)).unwrap();
    d.avanzar(inicio + ms(9001)).unwrap();
    assert!(visible(&mut d, "43.0 °C"));
}

#[test]
fn el_nombre_del_escenario_esta_siempre_en_pantalla() {
    let mut d = dashboard([con_temperatura(41.0)]);
    assert!(
        pantalla(&mut d, 60, 5)[0].contains("prueba"),
        "antes de pedir"
    );

    d.avanzar(Instant::now()).unwrap();
    assert!(pantalla(&mut d, 60, 5)[0].contains("prueba"));
    assert!(
        pantalla(&mut d, 24, 1)[0].contains("prueba"),
        "terminal chica"
    );
}

#[test]
fn sin_escenario_no_habla_de_datos_falsos() {
    let fuente = FuenteGuionada([con_temperatura(41.0)].into());
    let mut d = Dashboard::new(Box::new(fuente), None);

    d.avanzar(Instant::now()).unwrap();

    assert_eq!(pantalla(&mut d, 60, 5)[0], "PCMonitor");
}

#[test]
fn q_esc_y_ctrl_c_cierran_la_app() {
    let mut d = dashboard([]);
    let ctrl = |codigo| KeyEvent::new(codigo, KeyModifiers::CONTROL);

    for salir in [
        tecla(KeyCode::Char('q')),
        tecla(KeyCode::Esc),
        ctrl(KeyCode::Char('c')),
        // Así llega con Bloq Mayús.
        ctrl(KeyCode::Char('C')),
    ] {
        assert_eq!(d.tecla(salir), Orden::Salir, "{salir:?}");
    }

    let soltar_q = KeyEvent::new_with_kind(
        KeyCode::Char('q'),
        KeyModifiers::NONE,
        KeyEventKind::Release,
    );
    for seguir in [
        tecla(KeyCode::Char('c')),
        tecla(KeyCode::Char('x')),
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

// Copiados de la tabla de la spec (#15).
const SIN_ADMIN: &str =
    "Sin permisos de administrador: faltan Sensores. Volvé a abrir la app y aceptá el permiso.";
const DRIVER_NO_INSTALADO: &str = "Falta el driver PawnIO (temperatura del CPU, ventiladores). Instalalo con `winget install namazso.PawnIO` o desde pawnio.eu y volvé a abrir la app.";
const DRIVER_NO_RESPONDE: &str = "PawnIO está instalado pero no responde. Actualizalo o reiniciá Windows; si sigue igual, puede estar bloqueándolo un anti-cheat.";

fn con_limitaciones(limitaciones: Vec<Limitacion>) -> Result<Instantanea, ErrorFatal> {
    Ok(Instantanea {
        limitaciones,
        ..pc()?
    })
}

/// Lo que hay entre el título y el encabezado de la tabla.
fn banner(d: &mut Dashboard, ancho: u16, alto: u16) -> Vec<String> {
    let filas = pantalla(d, ancho, alto);
    let encabezado = filas.iter().position(|f| f.starts_with("  Sensor"));
    filas[1..encabezado.expect("falta la tabla")].to_vec()
}

#[test]
fn el_banner_muestra_una_linea_por_limitacion_con_sin_admin_primero() {
    let admin = Limitacion::sin_admin;
    let falta = Limitacion::driver_no_instalado;
    let no_responde = Limitacion::driver_no_responde;
    let casos = [
        (vec![], vec![]),
        (vec![admin()], vec![SIN_ADMIN]),
        (vec![falta()], vec![DRIVER_NO_INSTALADO]),
        (vec![no_responde()], vec![DRIVER_NO_RESPONDE]),
        (vec![admin(), falta()], vec![SIN_ADMIN, DRIVER_NO_INSTALADO]),
        (vec![falta(), admin()], vec![SIN_ADMIN, DRIVER_NO_INSTALADO]),
        (
            vec![no_responde(), admin()],
            vec![SIN_ADMIN, DRIVER_NO_RESPONDE],
        ),
        (
            vec![falta(), no_responde()],
            vec![DRIVER_NO_INSTALADO, DRIVER_NO_RESPONDE],
        ),
        (
            vec![falta(), no_responde(), admin()],
            vec![SIN_ADMIN, DRIVER_NO_INSTALADO, DRIVER_NO_RESPONDE],
        ),
    ];
    for (limitaciones, textos) in casos {
        let mut d = dashboard([con_limitaciones(limitaciones)]);
        d.avanzar(Instant::now()).unwrap();

        let esperado: Vec<_> = textos.iter().map(|texto| format!("! {texto}")).collect();
        assert_eq!(banner(&mut d, 200, 20), esperado);
    }
}

fn todas() -> Vec<Limitacion> {
    vec![
        Limitacion::sin_admin(),
        Limitacion::driver_no_instalado(),
        Limitacion::driver_no_responde(),
    ]
}

#[test]
fn el_texto_del_banner_se_lee_completo_en_una_terminal_angosta() {
    for ancho in [20, 40, 80, 120] {
        let mut d = dashboard([con_limitaciones(todas())]);
        d.avanzar(Instant::now()).unwrap();

        let filas = pantalla(&mut d, ancho, 50);
        for texto in [SIN_ADMIN, DRIVER_NO_INSTALADO, DRIVER_NO_RESPONDE] {
            let texto = format!("! {texto}");
            assert!(
                filas.join(" ").contains(&texto),
                "ancho {ancho}: {filas:#?}"
            );
        }
        let comienzos = filas.iter().filter(|fila| fila.starts_with("! "));
        assert_eq!(comienzos.count(), 3, "cada una empieza en su propia fila");
    }
}

#[test]
fn si_falta_alto_el_arbol_cede_lugar_y_el_titulo_sigue() {
    let mut d = dashboard([con_limitaciones(todas())]);
    d.avanzar(Instant::now()).unwrap();

    let filas = pantalla(&mut d, 80, 7);
    assert!(filas[0].contains("DATOS FALSOS: prueba"), "{filas:#?}");
    assert_eq!(
        filas[1..].join(" "),
        format!("! {SIN_ADMIN} ! {DRIVER_NO_INSTALADO} ! {DRIVER_NO_RESPONDE}")
    );

    // Ni siquiera entra el banner: el título sigue y nada se rompe.
    let filas = pantalla(&mut d, 80, 3);
    assert!(filas[0].contains("DATOS FALSOS: prueba"), "{filas:#?}");
    assert!(filas[1].starts_with("! Sin permisos"), "{filas:#?}");
    pantalla(&mut d, 1, 1);
}

#[test]
fn el_banner_no_se_puede_descartar_y_se_va_con_la_ultima_limitacion() {
    let mut d = dashboard([
        con_limitaciones(vec![Limitacion::sin_admin()]),
        con_limitaciones(vec![Limitacion::sin_admin()]),
        con_limitaciones(vec![]),
    ]);
    let inicio = Instant::now();
    let segundo = |i| inicio + Duration::from_secs(i);
    let visible = [format!("! {SIN_ADMIN}")];
    d.avanzar(segundo(0)).unwrap();

    apretar(
        &mut d,
        [
            KeyCode::Enter,
            KeyCode::Char(' '),
            KeyCode::Char('x'),
            KeyCode::Char('c'),
            KeyCode::Char('e'),
            KeyCode::Char('r'),
            KeyCode::Delete,
            KeyCode::End,
        ],
    );
    assert_eq!(banner(&mut d, 200, 20), visible);
    d.avanzar(segundo(1)).unwrap();
    assert_eq!(banner(&mut d, 200, 20), visible);
    d.avanzar(segundo(2)).unwrap();
    assert_eq!(banner(&mut d, 200, 20), [""; 0]);
}

#[test]
fn el_dashboard_muestra_el_texto_de_la_fuente_aunque_no_conozca_el_codigo() {
    let nueva = Limitacion {
        codigo: "otra_causa".into(),
        texto: "Un texto que solo conoce la Fuente.".into(),
    };
    let mut d = dashboard([con_limitaciones(vec![nueva])]);
    d.avanzar(Instant::now()).unwrap();

    assert_eq!(
        banner(&mut d, 80, 20),
        ["! Un texto que solo conoce la Fuente."]
    );
}
