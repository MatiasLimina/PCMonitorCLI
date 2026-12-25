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

/// Entrega, en orden, lo que escribió el test. `None` es que todavía no hay respuesta.
struct FuenteGuionada(VecDeque<Option<Result<Instantanea, ErrorFatal>>>);

impl FuenteDeSensores for FuenteGuionada {
    fn instantanea(&mut self) -> Option<Result<Instantanea, ErrorFatal>> {
        self.0.pop_front().expect("el dashboard pidió de más")
    }
}

fn dashboard(guion: impl IntoIterator<Item = Result<Instantanea, ErrorFatal>>) -> Dashboard {
    dashboard_con_demoras(guion.into_iter().map(Some))
}

fn dashboard_con_demoras(
    guion: impl IntoIterator<Item = Option<Result<Instantanea, ErrorFatal>>>,
) -> Dashboard {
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
fn mientras_espera_la_respuesta_atiende_el_teclado() {
    let ms = Duration::from_millis;
    let mut d = dashboard_con_demoras([
        Some(con_temperatura(41.0)),
        None,
        None,
        Some(con_temperatura(42.0)),
        Some(con_temperatura(43.0)),
    ]);
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    d.avanzar(inicio + ms(1000)).unwrap();

    // Sigue con lo último que leyó, y las teclas andan.
    assert_eq!(valores(&mut d, "CPU"), "41.0 °C 41.0 °C 41.0 °C");
    apretar(&mut d, [KeyCode::Down]);
    assert_eq!(seleccion(&mut d, 20), "Temperatura");
    assert_eq!(d.tecla(tecla(KeyCode::Char('q'))), Orden::Salir);
    // Vuelve pronto a ver si llegó, sin acaparar el procesador.
    let espera = d.espera(inicio + ms(1000));
    assert!((ms(10)..=ms(100)).contains(&espera), "{espera:?}");

    d.avanzar(inicio + ms(1050)).unwrap();
    d.avanzar(inicio + ms(1200)).unwrap();
    assert_eq!(valores(&mut d, "CPU"), "42.0 °C ↑ 41.0 °C 42.0 °C");
    // El segundo cuenta desde el pedido, no desde la respuesta.
    assert_eq!(d.espera(inicio + ms(1200)), ms(800));
}

#[test]
fn si_la_respuesta_tardo_mas_de_un_segundo_pide_otra_enseguida() {
    let s = Duration::from_secs;
    let mut d = dashboard_con_demoras([None, Some(con_temperatura(41.0))]);
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();

    d.avanzar(inicio + s(6)).unwrap();

    assert_eq!(d.espera(inicio + s(6)), Duration::ZERO);
}

#[test]
fn hasta_la_primera_respuesta_avisa_que_esta_leyendo() {
    let aviso = "Leyendo los Sensores...";
    let mut d = dashboard_con_demoras([None, Some(con_temperatura(41.0)), None]);
    let inicio = Instant::now();
    let en_pantalla = |d: &mut Dashboard| pantalla(d, 60, 5).join("\n");

    d.avanzar(inicio).unwrap();
    assert!(en_pantalla(&mut d).contains(aviso));
    apretar(&mut d, [KeyCode::Char('v')]);
    assert!(en_pantalla(&mut d).contains(aviso), "en las dos vistas");

    d.avanzar(inicio + Duration::from_millis(50)).unwrap();
    assert!(!en_pantalla(&mut d).contains(aviso));

    // Una espera posterior no se nota.
    let antes = en_pantalla(&mut d);
    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    assert_eq!(en_pantalla(&mut d), antes);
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
    let fuente = FuenteGuionada([Some(con_temperatura(41.0))].into());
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

/// Las filas de cada panel, sin las vacías del final.
fn paneles(d: &mut Dashboard, ancho: u16, alto: u16) -> [Vec<String>; 2] {
    // Arriba va el título.
    let filas = pantalla(d, ancho, alto + 1).split_off(1);
    let partidas: Vec<_> = filas
        .iter()
        .map(|fila| fila.split_once('│').expect("no se ve el Panel dividido"))
        .collect();
    let panel = |filas: Vec<&str>| {
        let mut filas: Vec<_> = filas.iter().map(|f| f.trim_end().to_string()).collect();
        while filas.last().is_some_and(String::is_empty) {
            filas.pop();
        }
        filas
    };
    [
        panel(partidas.iter().map(|(izquierdo, _)| *izquierdo).collect()),
        panel(partidas.iter().map(|(_, derecho)| *derecho).collect()),
    ]
}

/// Una placa con un subcomponente, un CPU y un disco.
fn pc_con_disco() -> Result<Instantanea, ErrorFatal> {
    use TipoDeSensor::*;
    Ok(instantanea(vec![
        componente(
            "Placa",
            vec![
                sensor("Batería", Voltaje, Some(3.1)),
                sensor("Zona", Temperatura, Some(41.0)),
            ],
            vec![componente(
                "Super I/O",
                vec![
                    sensor("CPU Fan", Ventilador, Some(1220.0)),
                    sensor("VRM", Temperatura, None),
                ],
                vec![],
            )],
        ),
        con_sensores("CPU", &["Tdie", "Tctl"]),
        con_sensores("Disco", &["Compuesta"]),
    ]))
}

/// Un dashboard en el Panel dividido, con el primer refresco hecho.
fn dividido(guion: impl IntoIterator<Item = Result<Instantanea, ErrorFatal>>) -> Dashboard {
    let mut d = dashboard(guion);
    d.avanzar(Instant::now()).unwrap();
    apretar(&mut d, [KeyCode::Char('v')]);
    d
}

#[test]
fn v_alterna_entre_el_arbol_y_el_panel_dividido() {
    let mut d = dashboard([pc_con_disco()]);
    d.avanzar(Instant::now()).unwrap();
    apretar(&mut d, [KeyCode::Down, KeyCode::Down]);
    let antes = pantalla(&mut d, 80, 20);

    apretar(&mut d, [KeyCode::Char('v')]);
    let [izquierdo, derecho] = paneles(&mut d, 68, 20);
    assert_eq!(
        izquierdo,
        [
            "  Componentes",
            "> Placa",
            "    Super I/O",
            "  CPU",
            "  Disco"
        ]
    );
    // El padre incluye los Sensores del subcomponente, todos a la vista.
    assert_eq!(
        derecho,
        [
            "  Sensor           Valor        Mín      Máx",
            "· Temperatura",
            "    Zona         41.0 °C    41.0 °C  41.0 °C",
            "  Voltaje",
            "    Batería      3.100 V    3.100 V  3.100 V",
            "  Super I/O",
            "    Temperatura",
            "      VRM              —          —        —",
            "    Ventilador",
            "      CPU Fan   1220 RPM   1220 RPM 1220 RPM",
        ]
    );

    apretar(&mut d, [KeyCode::Char('v')]);
    assert_eq!(pantalla(&mut d, 80, 20), antes, "vuelve como estaba");
}

/// Las filas marcadas con `>` de cada panel. Solo el activo tiene una.
fn activas(d: &mut Dashboard, alto: u16) -> [Option<String>; 2] {
    paneles(d, 80, alto).map(|filas| {
        let marcadas: Vec<_> = filas.iter().filter_map(|f| f.strip_prefix('>')).collect();
        assert!(marcadas.len() <= 1, "{filas:#?}");
        marcadas.first().map(|fila| nombre(fila))
    })
}

/// El nombre de una fila, sin sangría ni valores.
fn nombre(fila: &str) -> String {
    let nombre = fila.trim_start().split("  ").next().unwrap();
    nombre.to_string()
}

fn activa_izquierda(nombre: &str) -> [Option<String>; 2] {
    [Some(nombre.into()), None]
}

fn activa_derecha(nombre: &str) -> [Option<String>; 2] {
    [None, Some(nombre.into())]
}

#[test]
fn tab_y_las_flechas_cambian_de_panel() {
    use KeyCode::{Left, Right, Tab};
    let mut d = dividido([pc_con_disco()]);
    let izquierda = activa_izquierda("Placa");
    let derecha = activa_derecha("Temperatura");
    assert_eq!(activas(&mut d, 20), izquierda, "al abrir");

    for (codigo, esperado) in [
        (Tab, &derecha),
        (Tab, &izquierda),
        // No hay nada más a la izquierda, ni después a la derecha.
        (Left, &izquierda),
        (Right, &derecha),
        (Right, &derecha),
        (Left, &izquierda),
    ] {
        apretar(&mut d, [codigo]);
        assert_eq!(&activas(&mut d, 20), esperado, "{codigo:?}");
    }
}

#[test]
fn las_teclas_de_movimiento_actuan_solo_sobre_el_panel_activo() {
    use KeyCode::*;
    let casos = [
        // Tecla, Componente y fila de Sensores que quedan elegidos en cada panel.
        (Down, "Super I/O", "Voltaje"),
        (Char('j'), "CPU", "Batería"),
        (Up, "Super I/O", "Voltaje"),
        (Char('k'), "Placa", "Zona"),
        (End, "Disco", "CPU Fan"),
        (Home, "Placa", "Temperatura"),
        (Char('G'), "Disco", "CPU Fan"),
        (Char('g'), "Placa", "Temperatura"),
        (PageDown, "CPU", "Voltaje"),
        (PageUp, "Placa", "Temperatura"),
    ];

    let mut d = dividido([pc_con_disco()]);
    for (codigo, componente, _) in casos {
        // Dos filas por página.
        activas(&mut d, 3);
        apretar(&mut d, [codigo]);
        assert_eq!(
            activas(&mut d, 3),
            activa_izquierda(componente),
            "{codigo:?}"
        );
    }

    let mut d = dividido([pc_con_disco()]);
    apretar(&mut d, [Tab, Down]);
    assert_eq!(activas(&mut d, 3), activa_derecha("Zona"));
    for (codigo, _, fila) in casos {
        activas(&mut d, 3);
        apretar(&mut d, [codigo]);
        assert_eq!(activas(&mut d, 3), activa_derecha(fila), "{codigo:?}");
    }
    let [izquierdo, _] = paneles(&mut d, 80, 20);
    assert_eq!(izquierdo[1], "· Placa", "el Componente elegido no cambió");
}

#[test]
fn al_elegir_otro_componente_el_panel_derecho_muestra_sus_sensores_desde_arriba() {
    let mut d = dividido([pc_con_disco()]);
    apretar(&mut d, [KeyCode::Tab, KeyCode::End, KeyCode::Tab]);

    apretar(&mut d, [KeyCode::Down]);
    let [_, derecho] = paneles(&mut d, 80, 20);
    let nombres: Vec<_> = derecho.iter().map(|fila| nombre(fila)).collect();
    assert_eq!(
        nombres,
        ["Sensor", "· Temperatura", "VRM", "Ventilador", "CPU Fan"]
    );

    // Volver al padre tampoco recuerda dónde se había quedado.
    apretar(&mut d, [KeyCode::Up, KeyCode::Tab]);
    assert_eq!(activas(&mut d, 20), activa_derecha("Temperatura"));
}

#[test]
fn si_desaparece_el_componente_elegido_la_seleccion_pasa_a_otro() {
    let sin = |fuera: &[&str]| {
        let mut pc = pc_con_disco().unwrap();
        pc.componentes
            .retain(|c| !fuera.contains(&c.nombre.as_str()));
        Ok(pc)
    };
    let mut d = dividido([
        pc_con_disco(),
        sin(&["CPU"]),
        sin(&["CPU", "Disco"]),
        Ok(instantanea(vec![])),
        pc_con_disco(),
    ]);
    apretar(&mut d, [KeyCode::Down, KeyCode::Down]);
    assert_eq!(activas(&mut d, 20), activa_izquierda("CPU"));
    // Se va con el foco puesto en sus Sensores.
    apretar(&mut d, [KeyCode::Tab, KeyCode::End]);
    let refrescar = |d: &mut Dashboard| {
        let ahora = Instant::now();
        d.avanzar(ahora + d.espera(ahora)).unwrap();
    };
    let elegido = |d: &mut Dashboard| {
        let [izquierdo, _] = paneles(d, 80, 20);
        let elegido = izquierdo.iter().find_map(|f| f.strip_prefix("· "));
        elegido.map(nombre)
    };

    refrescar(&mut d);
    assert_eq!(elegido(&mut d).as_deref(), Some("Disco"), "el que sigue");
    assert_eq!(activas(&mut d, 20), activa_derecha("Temperatura"));

    refrescar(&mut d);
    assert_eq!(
        elegido(&mut d).as_deref(),
        Some("Super I/O"),
        "no hay siguiente: el anterior"
    );

    refrescar(&mut d);
    assert_eq!(
        paneles(&mut d, 80, 20).map(|filas| filas.len()),
        [1, 1],
        "solo los encabezados"
    );
    apretar(
        &mut d,
        [
            KeyCode::Down,
            KeyCode::Tab,
            KeyCode::End,
            KeyCode::PageUp,
            KeyCode::Right,
        ],
    );

    refrescar(&mut d);
    assert_eq!(elegido(&mut d).as_deref(), Some("Placa"), "vuelve a haber");
    assert_eq!(activas(&mut d, 20), activa_derecha("Temperatura"));
}

#[test]
fn un_refresco_no_mueve_el_panel_dividido() {
    let mut sin_zona = pc_con_disco().unwrap();
    sin_zona.componentes[0].sensores.pop();
    let mut d = dividido([pc_con_disco(), pc_con_disco(), Ok(sin_zona)]);
    apretar(&mut d, [KeyCode::Tab, KeyCode::Down]);
    assert_eq!(activas(&mut d, 20), activa_derecha("Zona"));
    let ahora = Instant::now();

    d.avanzar(ahora + d.espera(ahora)).unwrap();
    assert_eq!(activas(&mut d, 20), activa_derecha("Zona"));

    // El Sensor se va: pasa al que sigue, dentro del mismo Componente.
    d.avanzar(ahora + d.espera(ahora)).unwrap();
    assert_eq!(activas(&mut d, 20), activa_derecha("Voltaje"));
    assert_eq!(paneles(&mut d, 80, 20)[0][1], "· Placa");
}

#[test]
fn las_teclas_del_panel_dividido_no_tocan_el_arbol() {
    let mut d = dashboard([pc_con_disco()]);
    d.avanzar(Instant::now()).unwrap();
    let antes = pantalla(&mut d, 80, 20);

    apretar(
        &mut d,
        [
            KeyCode::Char('v'),
            KeyCode::Down,
            KeyCode::Char('c'),
            KeyCode::Enter,
            KeyCode::Tab,
            KeyCode::Char('v'),
        ],
    );
    assert_eq!(pantalla(&mut d, 80, 20), antes);

    apretar(&mut d, [KeyCode::Tab]);
    assert_eq!(pantalla(&mut d, 80, 20), antes, "Tab no hace nada acá");
    apretar(&mut d, [KeyCode::Char('v')]);
    assert_eq!(activas(&mut d, 20), activa_derecha("Temperatura"));
}

#[test]
fn el_panel_activo_se_distingue_aunque_no_tenga_filas() {
    let mut d = dividido([Ok(instantanea(vec![componente("Vacío", vec![], vec![])]))]);
    let encabezado = |d: &mut Dashboard| {
        let mut terminal = Terminal::new(TestBackend::new(80, 5)).unwrap();
        terminal.draw(|frame| d.dibujar(frame)).unwrap();
        let buffer = terminal.backend().buffer();
        // El comienzo de "Componentes" y el de "Sensor".
        [(2, 1), (30, 1)].map(|posicion| buffer[posicion].style())
    };

    let [componentes, sensores] = encabezado(&mut d);
    assert_ne!(componentes, sensores);
    apretar(&mut d, [KeyCode::Tab]);
    assert_eq!(encabezado(&mut d), [sensores, componentes]);
}

#[test]
fn el_banner_y_r_andan_igual_en_el_panel_dividido() {
    let con = |lectura| {
        let mut instantanea = con_temperatura(lectura)?;
        instantanea.limitaciones = vec![Limitacion::sin_admin()];
        Ok(instantanea)
    };
    let mut d = dividido([con(41.0), con(45.5)]);
    let ahora = Instant::now();
    d.avanzar(ahora + d.espera(ahora)).unwrap();
    let valores = |d: &mut Dashboard| {
        let filas = pantalla(d, 100, 5);
        assert_eq!(filas[1], format!("! {SIN_ADMIN}"));
        let columnas: Vec<_> = filas[4].split_whitespace().collect();
        columnas.join(" ")
    };

    assert_eq!(valores(&mut d), "│ CPU 45.5 °C ↑ 41.0 °C 45.5 °C");
    apretar(&mut d, [KeyCode::Char('r')]);
    assert_eq!(valores(&mut d), "│ CPU 45.5 °C ↑ 45.5 °C 45.5 °C");
}

#[test]
fn en_80_columnas_los_titulos_del_panel_derecho_se_leen_completos() {
    let nombre = "Un chip con un nombre bastante largo";
    let chip = componente(
        nombre,
        vec![sensor("F1", TipoDeSensor::ControlDeVentilador, Some(46.0))],
        vec![],
    );
    let mut d = dividido([Ok(instantanea(vec![componente(
        "Placa",
        vec![],
        vec![chip],
    )]))]);

    let [_, derecho] = paneles(&mut d, 80, 20);
    assert_eq!(derecho[1], format!("· {nombre}"));
    assert_eq!(derecho[2], "    Control de ventilador");
}

#[test]
fn el_encabezado_no_se_corre_si_el_componente_no_tiene_sensores() {
    let vacio = componente("Vacío", vec![], vec![]);
    let mut d = dividido([Ok(instantanea(vec![vacio, con_sensores("CPU", &["Tdie"])]))]);

    let encabezado = |d: &mut Dashboard| paneles(d, 80, 20)[1][0].clone();
    let sin_sensores = encabezado(&mut d);
    apretar(&mut d, [KeyCode::Down]);
    assert_eq!(sin_sensores, encabezado(&mut d));
}
