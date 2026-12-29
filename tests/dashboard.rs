//! Primer punto de prueba de la spec: Instantáneas y teclas adentro, texto en
//! pantalla afuera. El reloj lo mueve cada test, así que nadie espera. Acá está lo
//! común a todas las vistas, mirado en la tabla del explorador, que las tiene todas. Lo
//! propio de esa vista, en `tests/explorador.rs`; el tablero, en `tests/tablero.rs`.

mod comun;

use std::time::{Duration, Instant};

use comun::{
    FuenteGuionada, HORA, NORMAL, apretar, componente, instantanea, pantalla, sensor, tecla,
};
use pcmonitor::dashboard::{Dashboard, Orden};
use pcmonitor::fuente::{
    Componente, ErrorFatal, Id, Instantanea, Limitacion, Sensor, TipoDeSensor,
};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// Un dashboard con el explorador abierto, escribiendo el filtro.
fn dashboard(guion: impl IntoIterator<Item = Result<Instantanea, ErrorFatal>>) -> Dashboard {
    dashboard_con_demoras(guion.into_iter().map(Some))
}

fn dashboard_con_demoras(
    guion: impl IntoIterator<Item = Option<Result<Instantanea, ErrorFatal>>>,
) -> Dashboard {
    let mut d = comun::dashboard_con_demoras(guion);
    apretar(&mut d, [KeyCode::Char('/')]);
    d
}

/// Las filas de la tabla que entran en 80x24.
const ALTO_MINIMO: u16 = 17;

/// Las filas de la tabla, sin los bordes, la regla ni la marca de los que están en su panel,
/// en una terminal con lugar para `alto` filas o la más chica.
fn tabla(d: &mut Dashboard, alto: u16) -> Vec<String> {
    // Los demás renglones: cabecera, título, filtro, encabezado, borde, tarjetas y barra.
    let filas = pantalla(d, 80, alto.max(ALTO_MINIMO) + 7);
    let Some(encabezado) = filas.iter().position(|f| f.contains("Lectura")) else {
        return vec![];
    };
    let filas = filas[encabezado + 1..].iter();
    let filas = filas.take_while(|fila| !fila.starts_with('┗'));
    let sin_borde = |fila: &String| {
        let fila = fila.trim_matches(['┃', '█']).replace('■', " ");
        let (antes, resto) = fila.split_once('├').unwrap_or((&fila, ""));
        let despues = resto.split_once('┤').map_or("", |(_, despues)| despues);
        let fila = format!("{antes}{despues}");
        fila.trim_end().to_string()
    };
    filas.map(sin_borde).filter(|f| !f.is_empty()).collect()
}

/// Lo que muestra la fila marcada antes de los valores.
fn seleccion(d: &mut Dashboard, alto: u16) -> String {
    let filas = tabla(d, alto);
    let marcadas: Vec<_> = filas.iter().filter_map(|f| f.strip_prefix('►')).collect();
    assert_eq!(
        marcadas.len(),
        1,
        "tiene que haber una selección: {filas:#?}"
    );
    nombre(marcadas[0])
}

fn nombre(fila: &str) -> String {
    let fila = fila.trim_start_matches(['►', ' ']);
    fila.split("  ").next().unwrap().to_string()
}

/// Un Componente "PC" con los Sensores T1 a T40, parado en el primero: 41 filas.
fn lista_larga() -> Dashboard {
    let sensores = (1..=40)
        .map(|i| sensor(&format!("T{i}"), TipoDeSensor::Temperatura, Some(40.0)))
        .collect();
    let mut d = dashboard([Ok(instantanea(vec![componente("PC", sensores, vec![])]))]);
    d.avanzar(Instant::now()).unwrap();
    apretar(&mut d, [KeyCode::Enter]);
    d
}

#[test]
fn las_flechas_mueven_de_a_una_fila_sin_pasarse() {
    let mut d = lista_larga();

    apretar(&mut d, [KeyCode::Down, KeyCode::Down]);
    assert_eq!(seleccion(&mut d, 50), "T3");
    apretar(&mut d, [KeyCode::Up]);
    assert_eq!(seleccion(&mut d, 50), "T2");
    apretar(&mut d, [KeyCode::Down; 60]);
    assert_eq!(seleccion(&mut d, 50), "T40");
}

#[test]
fn inicio_y_fin_van_a_los_extremos() {
    let mut d = lista_larga();

    apretar(&mut d, [KeyCode::End]);
    assert_eq!(seleccion(&mut d, ALTO_MINIMO), "T40");
    apretar(&mut d, [KeyCode::Home]);
    assert_eq!(seleccion(&mut d, ALTO_MINIMO), "T1");
}

#[test]
fn la_seleccion_queda_siempre_a_la_vista() {
    let mut d = lista_larga();
    for i in 2..=40 {
        apretar(&mut d, [KeyCode::Down]);
        assert_eq!(seleccion(&mut d, ALTO_MINIMO), format!("T{i}"));
        assert_eq!(
            tabla(&mut d, ALTO_MINIMO).len(),
            usize::from(ALTO_MINIMO),
            "no deja lugar vacío"
        );
    }
    for i in (1..40).rev() {
        apretar(&mut d, [KeyCode::Up]);
        assert_eq!(seleccion(&mut d, ALTO_MINIMO), format!("T{i}"));
    }
}

#[test]
fn re_pag_y_av_pag_avanzan_lo_que_entra_en_pantalla() {
    let mut d = lista_larga();
    assert_eq!(seleccion(&mut d, ALTO_MINIMO), "T1");

    apretar(&mut d, [KeyCode::PageDown]);
    assert_eq!(seleccion(&mut d, ALTO_MINIMO), "T18");

    apretar(&mut d, [KeyCode::PageDown; 9]);
    assert_eq!(seleccion(&mut d, ALTO_MINIMO), "T40");
    assert_eq!(
        tabla(&mut d, ALTO_MINIMO).len(),
        usize::from(ALTO_MINIMO),
        "no deja lugar vacío al final"
    );

    apretar(&mut d, [KeyCode::PageUp]);
    assert_eq!(seleccion(&mut d, ALTO_MINIMO), "T23");

    apretar(&mut d, [KeyCode::PageUp; 9]);
    assert_eq!(seleccion(&mut d, ALTO_MINIMO), "T1");
}

#[test]
fn al_cambiar_el_alto_la_seleccion_sigue_visible_y_no_queda_lugar_vacio() {
    let mut d = lista_larga();
    apretar(&mut d, [KeyCode::End]);
    assert_eq!(seleccion(&mut d, 50), "T40");

    assert_eq!(seleccion(&mut d, ALTO_MINIMO), "T40", "al achicar");
    assert_eq!(tabla(&mut d, ALTO_MINIMO).len(), usize::from(ALTO_MINIMO));
    assert_eq!(tabla(&mut d, 50).len(), 41, "al agrandar");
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
        KeyCode::Tab,
        KeyCode::BackTab,
    ];

    apretar(&mut d, teclas);
    d.avanzar(Instant::now()).unwrap();
    apretar(&mut d, teclas);

    assert_eq!(tabla(&mut d, 20), [""; 0]);
    assert!(
        pantalla(&mut d, 80, 24)
            .join("\n")
            .contains("No hay Sensores")
    );
}

/// Un Componente con esos Sensores, todos de Temperatura.
fn con_sensores(nombre: &str, sensores: &[&str]) -> Componente {
    let sensor = |s: &&str| sensor(s, TipoDeSensor::Temperatura, Some(40.0));
    componente(nombre, sensores.iter().map(sensor).collect(), vec![])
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
    apretar(&mut d, [KeyCode::Enter, KeyCode::Down]);
    assert_eq!(seleccion(&mut d, 20), "B");

    d.avanzar(segundo(1)).unwrap();
    assert_eq!(seleccion(&mut d, 20), "C", "la que sigue");

    apretar(&mut d, [KeyCode::End]);
    d.avanzar(segundo(2)).unwrap();
    assert_eq!(seleccion(&mut d, 20), "C", "no hay siguiente: la anterior");

    d.avanzar(segundo(3)).unwrap();
    assert_eq!(tabla(&mut d, 20), [""; 0]);
    d.avanzar(segundo(4)).unwrap();
    assert_eq!(seleccion(&mut d, 20), "A", "vuelve a haber filas");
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

        // La Lectura, el Mín y el Máx.
        let numero = esperado.split(' ').next().unwrap();
        assert_eq!(
            valores(&mut d, "X"),
            format!("{esperado} {numero} {numero}"),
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

    assert_eq!(valores(&mut d, "Vacío"), "— sin Lectura");
    assert_eq!(valores(&mut d, "Quieto"), "0.0 % 0.0 0.0");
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

/// Lo que muestra un Sensor: la Lectura, el cambio, el Mín y el Máx, separados por un
/// espacio.
fn valores(d: &mut Dashboard, sensor: &str) -> String {
    let filas = tabla(d, 20);
    let fila = filas.iter().find(|f| nombre(f) == sensor);
    let fila = fila.unwrap_or_else(|| panic!("no está el Sensor {sensor}: {filas:#?}"));
    let columnas: Vec<_> = fila.split_whitespace().collect();
    let columnas = columnas.strip_prefix(&["►"]).unwrap_or(&columnas);
    columnas[1..].join(" ")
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

    let filas = tabla(&mut d, 20);
    let de_corrido = |fila: &String| fila.split_whitespace().collect::<Vec<_>>().join(" ");
    assert_eq!(
        filas.iter().map(de_corrido).collect::<Vec<_>>(),
        [
            "Placa",
            "► Zona 43.0 °C ↓ 41.0 45.5",
            "Placa › Chip",
            "Zona 65.0 °C ↑ 60.0 70.0",
        ]
    );
}

#[test]
fn r_reinicia_min_y_max_desde_ese_momento() {
    let mut d = dashboard([41.0, 45.5, 43.0, 44.0].map(con_temperatura));
    refrescar(&mut d, 3);

    apretar(&mut d, [KeyCode::Enter, KeyCode::Char('r')]);
    assert!(valores(&mut d, "CPU").ends_with("43.0 43.0"), "al apretar");

    let filas = refrescar(&mut d, 1);
    assert!(filas[0].ends_with("43.0 44.0"), "{filas:?}");
}

#[test]
fn la_flecha_dice_como_cambio_la_lectura_desde_el_refresco_anterior() {
    let mut d = dashboard([41.0, 45.5, 45.5, 38.0].map(con_temperatura));

    assert_eq!(
        refrescar(&mut d, 4),
        [
            "41.0 °C 41.0 41.0",
            "45.5 °C ↑ 41.0 45.5",
            "45.5 °C = 41.0 45.5",
            "38.0 °C ↓ 38.0 45.5",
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
            "— sin Lectura",
            "41.0 °C 41.0 41.0",
            "— 41.0 41.0",
            // La anterior no tenía Lectura: no hay con qué comparar.
            "45.5 °C 41.0 45.5",
            "44.0 °C ↓ 41.0 45.5",
        ]
    );
}

#[test]
fn r_sin_lectura_deja_min_y_max_vacios_hasta_la_proxima() {
    let lecturas = [Some(41.0), None, Some(45.5)];
    let mut d = dashboard(lecturas.map(|l| con_sensores_de_pc(cpu(l))));
    refrescar(&mut d, 2);

    apretar(&mut d, [KeyCode::Enter, KeyCode::Char('r')]);
    assert_eq!(valores(&mut d, "CPU"), "— sin Lectura");

    assert_eq!(refrescar(&mut d, 1), ["45.5 °C 45.5 45.5"]);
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
    assert_eq!(valores(&mut d, "CPU"), "41.0 °C 41.0 41.0");

    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    let nombres: Vec<_> = tabla(&mut d, 10).iter().map(|f| nombre(f)).collect();
    assert_eq!(nombres, ["PC", "Fijo"]);

    d.avanzar(inicio + Duration::from_secs(2)).unwrap();
    assert_eq!(valores(&mut d, "CPU"), "38.0 °C 38.0 41.0");
}

#[test]
fn r_tambien_reinicia_los_sensores_que_no_estan() {
    let mut d = intermitente();
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    d.avanzar(inicio + Duration::from_secs(1)).unwrap();

    apretar(&mut d, [KeyCode::Enter, KeyCode::Char('r')]);

    d.avanzar(inicio + Duration::from_secs(2)).unwrap();
    assert_eq!(valores(&mut d, "CPU"), "38.0 °C 38.0 38.0");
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
    let visible = |d: &mut Dashboard, valor: &str| valores(d, "CPU").starts_with(valor);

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
        Some(con_sensores_de_pc(cpu(Some(41.0)))),
        None,
        None,
        Some(con_sensores_de_pc(cpu(Some(42.0)))),
        Some(con_sensores_de_pc(cpu(Some(43.0)))),
    ]);
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    d.avanzar(inicio + ms(1000)).unwrap();

    // Sigue con lo último que leyó, y las teclas andan.
    assert_eq!(valores(&mut d, "CPU"), "41.0 °C 41.0 41.0");
    apretar(&mut d, [KeyCode::Enter, KeyCode::Down]);
    assert_eq!(seleccion(&mut d, 20), "Fijo");
    assert_eq!(d.tecla(tecla(KeyCode::Char('q'))), Orden::Salir);
    // Vuelve pronto a ver si llegó, sin acaparar el procesador.
    let espera = d.espera(inicio + ms(1000));
    assert!((ms(10)..=ms(100)).contains(&espera), "{espera:?}");

    d.avanzar(inicio + ms(1050)).unwrap();
    d.avanzar(inicio + ms(1200)).unwrap();
    assert_eq!(valores(&mut d, "CPU"), "42.0 °C ↑ 41.0 42.0");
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
    let en_pantalla = |d: &mut Dashboard| pantalla(d, 80, 24).join("\n");

    d.avanzar(inicio).unwrap();
    assert!(en_pantalla(&mut d).contains(aviso));
    apretar(&mut d, [KeyCode::Esc]);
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
    let mut d = Dashboard::new(Box::new(fuente), None, || HORA.into(), true, None);

    d.avanzar(Instant::now()).unwrap();

    let filas = pantalla(&mut d, 60, 5);
    assert!(filas[0].starts_with(" PCMonitor"), "{filas:#?}");
    assert!(!filas.join("\n").contains("DATOS FALSOS"), "{filas:#?}");
}

#[test]
fn q_y_ctrl_c_cierran_la_app_desde_cualquier_vista() {
    let mut en_el_tablero = comun::dashboard([]);
    let mut en_grande = comun::abrir([comun::pc(NORMAL, NORMAL)]);
    apretar(&mut en_grande, [KeyCode::Enter]);
    // Con el filtro a medio escribir, `q` es una letra (`tests/explorador.rs`).
    let mut explorando = comun::abrir([comun::pc(NORMAL, NORMAL)]);
    apretar(&mut explorando, [KeyCode::Char('/'), KeyCode::Enter]);
    let ctrl = |codigo| KeyEvent::new(codigo, KeyModifiers::CONTROL);
    let soltar_q = KeyEvent::new_with_kind(
        KeyCode::Char('q'),
        KeyModifiers::NONE,
        KeyEventKind::Release,
    );

    for d in [&mut en_el_tablero, &mut en_grande, &mut explorando] {
        for salir in [
            tecla(KeyCode::Char('q')),
            ctrl(KeyCode::Char('c')),
            // Así llega con Bloq Mayús.
            ctrl(KeyCode::Char('C')),
        ] {
            assert_eq!(d.tecla(salir), Orden::Salir, "{salir:?}");
        }
        for seguir in [
            tecla(KeyCode::Char('c')),
            tecla(KeyCode::Char('x')),
            soltar_q,
            // Vuelve al tablero, y ahí no hace nada.
            tecla(KeyCode::Esc),
            tecla(KeyCode::Esc),
        ] {
            assert_eq!(d.tecla(seguir), Orden::Seguir, "{seguir:?}");
        }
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
        ..con_temperatura(41.0)?
    })
}

/// Una Limitación como se ve cuando entra en un renglón.
fn con_marca(texto: &str) -> String {
    format!("  Limitación  {texto}")
}

/// Las filas en un solo texto, sin la sangría de los renglones que siguen.
fn de_corrido(filas: &[String]) -> String {
    let palabras: Vec<_> = filas.iter().flat_map(|f| f.split_whitespace()).collect();
    palabras.join(" ")
}

/// Lo que hay entre la cabecera y lo propio de la vista.
fn banner(d: &mut Dashboard, ancho: u16, alto: u16) -> Vec<String> {
    let filas = pantalla(d, ancho, alto);
    let vista = filas.iter().position(|f| f.starts_with('┏'));
    filas[1..vista.expect("falta la tabla")].to_vec()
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

        let esperado: Vec<_> = textos.iter().map(|texto| con_marca(texto)).collect();
        assert_eq!(banner(&mut d, 200, 24), esperado);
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
    for (ancho, marca) in [
        (20, "!"),
        (40, "!"),
        (80, "Limitación"),
        (120, "Limitación"),
    ] {
        let mut d = dashboard([con_limitaciones(todas())]);
        d.avanzar(Instant::now()).unwrap();

        let filas = pantalla(&mut d, ancho, 50);
        for texto in [SIN_ADMIN, DRIVER_NO_INSTALADO, DRIVER_NO_RESPONDE] {
            let texto = format!("{marca} {texto}");
            assert!(
                de_corrido(&filas).contains(&texto),
                "ancho {ancho}: {filas:#?}"
            );
        }
        let comienzos = filas
            .iter()
            .filter(|fila| fila.trim_start().starts_with(marca));
        assert_eq!(comienzos.count(), 3, "cada una empieza en su propia fila");
    }
}

#[test]
fn si_falta_alto_la_vista_cede_lugar_y_el_titulo_sigue() {
    let mut d = dashboard([con_limitaciones(todas())]);
    d.avanzar(Instant::now()).unwrap();

    let filas = pantalla(&mut d, 80, 9);
    assert!(filas[0].contains("DATOS FALSOS: prueba"), "{filas:#?}");
    assert_eq!(
        de_corrido(&filas[1..8]),
        format!(
            "Limitación {SIN_ADMIN} Limitación {DRIVER_NO_INSTALADO} Limitación \
             {DRIVER_NO_RESPONDE}"
        )
    );

    // Ni siquiera entra el banner: el título sigue y nada se rompe.
    let filas = pantalla(&mut d, 80, 3);
    assert!(filas[0].contains("DATOS FALSOS: prueba"), "{filas:#?}");
    assert!(
        filas[1].starts_with("  Limitación  Sin permisos"),
        "{filas:#?}"
    );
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
    let visible = [con_marca(SIN_ADMIN)];
    d.avanzar(segundo(0)).unwrap();

    apretar(
        &mut d,
        [
            KeyCode::Char(' '),
            KeyCode::Backspace,
            KeyCode::Enter,
            KeyCode::Char('x'),
            KeyCode::Char('r'),
            KeyCode::Delete,
            KeyCode::End,
        ],
    );
    assert_eq!(banner(&mut d, 200, 24), visible);
    d.avanzar(segundo(1)).unwrap();
    assert_eq!(banner(&mut d, 200, 24), visible);
    d.avanzar(segundo(2)).unwrap();
    assert_eq!(banner(&mut d, 200, 24), [""; 0]);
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
        banner(&mut d, 80, 24),
        [con_marca("Un texto que solo conoce la Fuente.")]
    );
}
