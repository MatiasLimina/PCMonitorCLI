//! Primer punto de prueba de la spec, para el tablero: Instantáneas y teclas adentro,
//! pantalla afuera.

mod comun;

use std::time::{Duration, Instant};

use comun::{HORA, apretar, componente, dashboard, dibujar, instantanea, pantalla, sensor};
use pcmonitor::dashboard::Dashboard;
use pcmonitor::fuente::{
    ClaseDeComponente, Componente, ErrorFatal, Id, Instantanea, Limitacion, Papel, Sensor,
    TipoDeSensor,
};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::style::Color;

fn principal(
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

fn de_clase(clase: ClaseDeComponente, componente: Componente) -> Componente {
    Componente {
        clase,
        ..componente
    }
}

/// Las Lecturas de un momento: temperatura, uso, ventilador, consumo y el quinto dato.
type Momento = [f64; 5];

fn gpu([temperatura, uso, ventilador, consumo, memoria]: Momento) -> Componente {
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
fn cpu([temperatura, uso, ventilador, consumo, reloj]: Momento) -> [Componente; 2] {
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

fn pc(de_la_gpu: Momento, del_cpu: Momento) -> Vec<Componente> {
    // La Fuente no entrega la GPU primero.
    let mut componentes: Vec<_> = cpu(del_cpu).into();
    componentes.push(gpu(de_la_gpu));
    componentes
}

/// Los valores de la captura del diseño, después de haber pasado por sus Mín y Máx.
fn como_en_el_diseno() -> Dashboard {
    abrir([
        pc(
            [38.0, 4.0, 0.0, 11.2, 0.6],
            [39.4, 6.2, 980.0, 21.0, 3600.0],
        ),
        pc(
            [68.5, 96.0, 1940.0, 73.4, 3.1],
            [71.0, 88.4, 1620.0, 76.5, 4650.0],
        ),
        pc(
            [61.8, 73.0, 1600.0, 64.8, 2.8],
            [58.8, 36.0, 1390.0, 54.3, 4400.0],
        ),
        pc(
            [62.4, 74.2, 1680.0, 64.8, 2.8],
            [58.2, 34.6, 1340.0, 54.3, 4425.0],
        ),
    ])
}

/// Un dashboard que ya mostró todas esas Instantáneas, una por segundo.
fn abrir(guion: impl IntoIterator<Item = Vec<Componente>>) -> Dashboard {
    recorrer(guion.into_iter().map(instantanea).collect())
}

fn recorrer(guion: Vec<Instantanea>) -> Dashboard {
    let cantidad = guion.len() as u64;
    let mut d = dashboard(guion.into_iter().map(Ok::<_, ErrorFatal>));
    let inicio = Instant::now();
    for segundo in 0..cantidad {
        d.avanzar(inicio + Duration::from_secs(segundo)).unwrap();
    }
    d
}

const NORMAL: Momento = [50.0, 20.0, 1000.0, 40.0, 2.0];

fn con_limitaciones(componentes: Vec<Componente>, limitaciones: Vec<Limitacion>) -> Dashboard {
    recorrer(vec![Instantanea {
        componentes,
        limitaciones,
    }])
}

/// Las filas del panel del CPU a 150x40, sin los bordes.
fn panel_del_cpu(d: &mut Dashboard) -> Vec<String> {
    let filas = pantalla(d, 150, 40);
    let de_la_fila = |fila: &String| {
        let celdas: Vec<char> = fila.chars().collect();
        let inicio = celdas.iter().position(|c| *c == '┃')? + 1;
        let segunda = celdas[inicio..].iter().position(|c| *c == '┃')?;
        Some(celdas[inicio..inicio + segunda].iter().collect::<String>())
    };
    let paneles = filas.iter().filter_map(de_la_fila);
    paneles
        .map(|fila| fila.trim().to_string())
        .filter(|fila| !fila.is_empty())
        .collect()
}

/// El CPU solo con su Carga, como lo entrega la Fuente si no puede usar PawnIO.
fn cpu_sin_driver() -> Vec<Componente> {
    let recortar = |c: Componente| Componente {
        sensores: c
            .sensores
            .into_iter()
            .filter(|s| s.papel == Some(Papel::Uso))
            .collect(),
        subcomponentes: vec![],
        ..c
    };
    cpu(NORMAL).map(recortar).into()
}

// Leída de `docs/design/tablero-nave/desktop-1280.png`. Cambian la estela, que depende
// de las Lecturas anteriores, y lo que todavía no existe: el ventilador dibujado, las
// tarjetas y las teclas que las usan.
const CAPTURA: &str = "
┏━ 1 NVIDIA GeForce GTX 1650 ━━━━━━━━━━━━━━━ GPU ━┳━►2 AMD Ryzen 7 5700X ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ CPU ━┳━━━━━━━━━━━━━━━━━━━━━━━━┓
┃                                                 ┃                                                                         ┃                        ┃
┃  Temperatura Núcleo                             ┃  Temperatura Tctl/Tdie                                                  ┃                        ┃
┃  ▄████▄ ▄████▄    ██  ██                        ┃  ▄████▄ ▄████▄    ▄████▄                                                ┃                        ┃
┃  ██         ██    ██  ██                        ┃  ██     ██  ██        ██                                                ┃                        ┃
┃  ██████ ██████    ██████                        ┃  ██████ ██████    ██████                                                ┃                        ┃
┃  ██  ██ ██            ██ °C                     ┃      ██ ██  ██    ██     °C                                             ┃                        ┃
┃  ▀████▀ ▀████▀ ██     ██ ↑ 0.6                  ┃  ▀████▀ ▀████▀ ██ ▀████▀ ↓ 0.6                                          ┃                        ┃
┃                                                 ┃                                                                         ┃                        ┃
┃  Mín 38.0 ├···················█·····┤ Máx 68.5  ┃  Mín 39.4 ├·····························█···················┤ Máx 71.0  ┃                        ┃
┃                                                 ┃                                                                         ┃                        ┃
┃  Carga Núcleo     74.2 %    ↑ ├··········█···┤  ┃  Carga Total               34.6 %    ↓ ├··········█··················┤  ┃                        ┃
┃  Ventilador #1    1680 RPM  ↑ ├···········█··┤  ┃  Ventilador (Super I/O)    1340 RPM  ↓ ├················█············┤  ┃                        ┃
┃  Consumo Total    64.8 W    = ├···········█··┤  ┃  Consumo Paquete           54.3 W    = ├·················█···········┤  ┃                        ┃
┃  VRAM usada        2.8 GB   = ├···········█··┤  ┃  Reloj Núcleo #1           4425 MHz  ↑ ├······················█······┤  ┃                        ┃
┃                                                 ┃                                                                         ┃                        ┃
┃                                                 ┃                                                                         ┃                        ┃
┃                                                 ┃                                                                         ┃                        ┃
┃                                                 ┃                                                                         ┃                        ┃
┣━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┻━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛                        ┃";

#[test]
fn al_abrir_se_ve_el_tablero_del_diseno_con_la_gpu_y_el_cpu() {
    let mut d = como_en_el_diseno();

    let filas = pantalla(&mut d, 150, 40);

    let sin_estela: Vec<_> = filas
        .iter()
        .map(|fila| fila.replace(['░', '▒', '▓'], "·"))
        .collect();
    assert_eq!(sin_estela[1..21].join("\n"), CAPTURA.trim_start());
    assert!(filas[0].contains("►Tablero"), "{}", filas[0]);
    assert!(
        filas[0].ends_with(&format!(
            "11 Sensores    Mín/Máx desde {HORA}    Instantánea {HORA}"
        )),
        "{}",
        filas[0]
    );
    assert_eq!(filas[26].trim_matches(['┃', ' ']), "Espacio libre");
    assert!(filas[33].starts_with('┗') && filas[33].ends_with('┛'));
    // El lugar de las tarjetas.
    assert_eq!(filas[34..39], [""; 5]);
    assert_eq!(
        filas[39].trim(),
        "Tab  panel   /  Sensores   r  Mín/Máx   q  salir"
    );
}

/// Dónde está el título del panel enfocado.
fn enfocado(d: &mut Dashboard) -> String {
    let filas = pantalla(d, 150, 40);
    let (_, desde) = filas[1]
        .split_once('►')
        .expect("ningún panel tiene el foco");
    assert!(!desde.contains('►'), "hay dos con el foco");
    desde.split(" ━").next().unwrap().into()
}

#[test]
fn tab_y_las_flechas_cambian_el_foco() {
    use KeyCode::*;
    let (gpu, cpu) = ("1 NVIDIA GeForce GTX 1650", "2 AMD Ryzen 7 5700X");
    let mut d = como_en_el_diseno();
    assert_eq!(enfocado(&mut d), cpu, "al abrir");

    for (tecla, esperado) in [
        (Tab, gpu),
        (Tab, cpu),
        (BackTab, gpu),
        (BackTab, cpu),
        // Las flechas no dan la vuelta.
        (Right, cpu),
        (Left, gpu),
        (Left, gpu),
        (Right, cpu),
        (Up, gpu),
        (Down, cpu),
    ] {
        apretar(&mut d, [tecla]);
        assert_eq!(enfocado(&mut d), esperado, "{tecla:?}");
    }
}

#[test]
fn al_cambiar_el_foco_ninguna_fila_se_mueve() {
    for (ancho, alto) in [(150, 40), (120, 34), (100, 30), (80, 24)] {
        let mut d = como_en_el_diseno();
        let sin_marca = |d: &mut Dashboard| {
            let filas = pantalla(d, ancho, alto);
            assert!(filas[1].contains('►'), "sin color no se nota el foco");
            filas[1..].join("\n").replace('►', " ")
        };

        let antes = sin_marca(&mut d);
        apretar(&mut d, [KeyCode::Tab]);

        assert_eq!(sin_marca(&mut d), antes, "{ancho}x{alto}");
    }
}

/// El color de un token de `tokens.css`, que es la fuente de los valores.
fn token(nombre: &str) -> Color {
    let tokens = include_str!("../docs/design/tablero-nave/tokens.css");
    let declaracion = format!("--{nombre}: #");
    let (_, valor) = tokens.split_once(&declaracion).expect("no está el token");
    Color::from_u32(u32::from_str_radix(&valor[..6], 16).unwrap())
}

/// El color de la primera celda de `texto` en la fila que tiene `rotulo`.
fn color_de(pantalla: &Buffer, rotulo: &str, texto: &str) -> Color {
    let ancho = pantalla.area.width as usize;
    let fila = pantalla
        .content
        .chunks(ancho)
        .find(|fila| {
            let fila: String = fila.iter().map(|c| c.symbol()).collect();
            fila.contains(rotulo)
        })
        .expect("no está la fila");
    let buscado: Vec<_> = texto.chars().map(String::from).collect();
    let celdas = fila
        .windows(buscado.len())
        .find(|celdas| celdas.iter().zip(&buscado).all(|(c, b)| c.symbol() == b));
    celdas.expect("no está el texto")[0].fg
}

#[test]
fn el_color_de_cada_dato_sale_de_los_tokens_segun_su_tipo_de_sensor() {
    let mut d = como_en_el_diseno();
    let pantalla = dibujar(&mut d, 150, 40);

    for (rotulo, lectura, color) in [
        ("Carga Núcleo", "74.2", "ambar-calor"),
        ("Consumo Total", "64.8", "ambar-calor"),
        ("Ventilador #1", "1680", "cian-vivo"),
        ("VRAM usada", "2.8", "cian-vivo"),
        ("Ventilador (Super I/O)", "1340", "cian-vivo"),
        ("Reloj Núcleo #1", "4425", "cian-vivo"),
    ] {
        assert_eq!(
            color_de(&pantalla, rotulo, lectura),
            token(color),
            "{rotulo}"
        );
    }
    assert_eq!(pantalla[(60, 25)].bg, token("grafito"));
    assert_eq!(pantalla[(60, 0)].bg, token("chapa"));
}

#[test]
fn hay_una_sola_cifra_encendida_y_es_la_del_foco() {
    let mut d = como_en_el_diseno();
    // El primer bloque de la cifra de cada panel.
    let mut cifras = || {
        let pantalla = dibujar(&mut d, 150, 40);
        let colores = [(4, 4), (54, 4)].map(|celda| {
            assert_eq!(pantalla[celda].symbol(), "█");
            pantalla[celda].fg
        });
        apretar(&mut d, [KeyCode::Tab]);
        colores
    };

    let (encendida, apagada) = (token("fosforo-vivo"), token("ambar-trazo"));
    assert_eq!(cifras(), [apagada, encendida]);
    assert_eq!(cifras(), [encendida, apagada]);
}

#[test]
fn sin_una_limitacion_que_lo_explique_dice_sin_lectura() {
    let mut del_cpu = cpu(NORMAL);
    for sensor in &mut del_cpu[1].sensores {
        if sensor.papel == Some(Papel::Consumo) {
            sensor.lectura = None;
        }
    }
    del_cpu[0].subcomponentes.clear();
    let mut d = abrir([del_cpu.into()]);

    let filas = panel_del_cpu(&mut d);

    // Uno está sin Lectura y el otro no está en la Instantánea.
    assert!(filas.contains(&"Consumo Paquete              — sin Lectura".into()));
    assert!(filas.contains(&"Ventilador (Super I/O)       — sin Lectura".into()));
}

#[test]
fn la_causa_de_un_dato_ausente_sale_de_la_limitacion_vigente() {
    let admin = Limitacion::sin_admin;
    let falta = Limitacion::driver_no_instalado;
    let casos = [
        (vec![], "sin Lectura"),
        (vec![admin()], "sin permisos"),
        (vec![falta()], "falta PawnIO"),
        (vec![falta(), admin()], "sin permisos"),
        (vec![Limitacion::driver_no_responde()], "PawnIO no responde"),
        (
            vec![Limitacion {
                codigo: "otra_causa".into(),
                texto: "Otra".into(),
            }],
            "sin Lectura",
        ),
    ];
    for (limitaciones, motivo) in casos {
        let mut d = con_limitaciones(cpu_sin_driver(), limitaciones);

        let filas = panel_del_cpu(&mut d);

        for dato in ["Temperatura", "Ventilador (Super I/O)", "Consumo", "Reloj"] {
            let fila = format!("{dato:<29}— {motivo}");
            assert!(filas.contains(&fila), "falta {fila:?}: {filas:#?}");
        }
    }
}

#[test]
fn las_limitaciones_no_explican_lo_que_falta_de_la_gpu() {
    let mut gpu = gpu(NORMAL);
    gpu.sensores.retain(|s| s.papel != Some(Papel::Ventilador));
    let mut d = con_limitaciones(
        vec![gpu],
        vec![Limitacion::sin_admin(), Limitacion::driver_no_instalado()],
    );

    let filas = pantalla(&mut d, 150, 40).join("\n");

    assert!(
        filas.contains("Ventilador          — sin Lectura"),
        "{filas}"
    );
}

#[test]
fn sin_temperatura_del_cpu_la_cifra_pasa_a_la_carga_y_lo_dice() {
    let mut d = con_limitaciones(cpu_sin_driver(), vec![Limitacion::driver_no_instalado()]);

    let filas = panel_del_cpu(&mut d);

    assert_eq!(filas[0], "Carga Total, falta la temperatura");
    // 20.0
    assert_eq!(filas[1], "▄████▄ ▄████▄    ▄████▄");
    assert_eq!(filas[4], "██     ██  ██    ██  ██ %");
    assert!(filas[6].starts_with("Mín 20.0 ├"), "{filas:#?}");
    // La Carga no se repite abajo.
    assert_eq!(filas.iter().filter(|f| f.starts_with("Carga")).count(), 1);
}

#[test]
fn si_la_temperatura_vuelve_recupera_la_cifra() {
    let mut d = abrir([cpu_sin_driver(), cpu(NORMAL).into()]);

    assert_eq!(panel_del_cpu(&mut d)[0], "Temperatura Tctl/Tdie");
}

#[test]
fn si_un_componente_desaparece_su_panel_queda_con_rayas() {
    let sin_cpu = vec![gpu(NORMAL)];
    let mut d = abrir([pc(NORMAL, NORMAL), sin_cpu]);

    assert_eq!(enfocado(&mut d), "2 AMD Ryzen 7 5700X");
    let filas = pantalla(&mut d, 150, 40).join("\n");
    assert!(filas.contains("┃  Temperatura                  — sin Lectura"));
    assert!(filas.contains("Carga                        — sin Lectura"));
}

#[test]
fn la_barra_abre_la_exploracion_y_esc_vuelve_al_tablero() {
    let mut d = como_en_el_diseno();
    apretar(&mut d, [KeyCode::Tab]);
    let tablero = pantalla(&mut d, 150, 40);

    apretar(&mut d, [KeyCode::Char('/')]);
    let arbol = pantalla(&mut d, 150, 40);
    assert!(arbol[0].contains("►Explorador"), "{}", arbol[0]);
    assert!(arbol[0].contains("Esc vuelve al tablero"), "{}", arbol[0]);
    assert!(arbol[1].starts_with("  Sensor"), "{}", arbol[1]);
    assert!(arbol[2].starts_with("> ► Placa madre B550"), "{}", arbol[2]);

    apretar(&mut d, [KeyCode::Char('v')]);
    assert!(pantalla(&mut d, 150, 40)[1].contains("Componentes"));

    apretar(&mut d, [KeyCode::Esc]);
    assert_eq!(pantalla(&mut d, 150, 40), tablero);
    // En el tablero, ni `Esc` ni `v` hacen nada.
    apretar(&mut d, [KeyCode::Esc, KeyCode::Char('v')]);
    assert_eq!(pantalla(&mut d, 150, 40), tablero);
}

#[test]
fn r_reinicia_min_y_max_desde_el_tablero() {
    let mut d = como_en_el_diseno();

    apretar(&mut d, [KeyCode::Char('r')]);

    let filas = pantalla(&mut d, 150, 40).join("\n");
    assert!(filas.contains("Mín 58.2 ├"), "{filas}");
    assert!(filas.contains("┤ Máx 58.2"), "{filas}");
}

#[test]
fn la_estela_y_el_cambio_salen_de_las_lecturas_anteriores() {
    let con = |temperatura| {
        let mut momento = NORMAL;
        momento[0] = temperatura;
        Vec::from(cpu(momento))
    };
    // La última diferencia no llega a verse con un decimal.
    let mut d = abrir([con(40.0), con(60.0), con(50.0), con(50.01)]);

    let filas = panel_del_cpu(&mut d);

    assert!(filas[5].ends_with("= igual"), "{filas:#?}");
    let regla = &filas[6];
    let marcas: String = regla.chars().filter(|c| "░▒▓█".contains(*c)).collect();
    // De izquierda a derecha: 40 (la más vieja), 50.01 encima de 50, y 60.
    assert_eq!(marcas, "▒█▓", "{regla}");
}

#[test]
fn si_falta_la_gpu_el_cpu_o_los_dos_nada_se_rompe() {
    let titulos = |componentes| {
        let mut d = abrir([componentes]);
        apretar(&mut d, [KeyCode::Tab, KeyCode::Left, KeyCode::Down]);
        let filas = pantalla(&mut d, 150, 40);
        (filas[1].clone(), filas.join("\n"))
    };

    let (titulo, _) = titulos(vec![gpu(NORMAL)]);
    assert!(titulo.starts_with("┏━►1 NVIDIA"), "{titulo}");
    let (titulo, _) = titulos(cpu(NORMAL).into());
    assert!(titulo.starts_with("┏━►1 AMD Ryzen"), "{titulo}");
    let (_, todo) = titulos(vec![]);
    assert!(todo.contains("El tablero está vacío"), "{todo}");
}

#[test]
fn un_componente_que_llega_tarde_entra_sin_mover_a_los_que_estaban() {
    let mut d = abrir([vec![gpu(NORMAL)], pc(NORMAL, NORMAL)]);

    assert_eq!(enfocado(&mut d), "1 NVIDIA GeForce GTX 1650");
    assert!(pantalla(&mut d, 150, 40)[1].contains(" 2 AMD Ryzen 7 5700X "));
}

#[test]
fn con_dos_gpu_se_ve_la_primera() {
    let mut segunda = gpu([99.0; 5]);
    segunda.id = Id::new("otra");
    segunda.nombre = "Otra GPU".into();
    let mut d = abrir([vec![gpu(NORMAL), segunda]]);

    assert_eq!(enfocado(&mut d), "1 NVIDIA GeForce GTX 1650");
    assert!(!pantalla(&mut d, 150, 40).join("\n").contains("Otra GPU"));
}

#[test]
fn en_ningun_tamano_se_rompe() {
    let todas = || {
        vec![
            Limitacion::sin_admin(),
            Limitacion::driver_no_instalado(),
            Limitacion::driver_no_responde(),
        ]
    };
    let extremo = [-12.5, 100.0, 123456.0, 0.0, 0.0];
    let casos = [
        con_limitaciones(pc(NORMAL, extremo), todas()),
        con_limitaciones(cpu_sin_driver(), todas()),
        con_limitaciones(vec![], vec![]),
        como_en_el_diseno(),
    ];
    for mut d in casos {
        // Los bordes de cada cambio de diseño, y lo que hay a sus costados.
        for ancho in [
            1, 2, 3, 13, 35, 36, 37, 59, 60, 80, 100, 119, 120, 121, 150, 300,
        ] {
            for alto in [1, 2, 3, 5, 6, 7, 8, 12, 17, 24, 33, 34, 35, 40, 100] {
                pantalla(&mut d, ancho, alto);
            }
        }
    }
}

#[test]
fn en_80x24_con_todas_las_limitaciones_se_siguen_leyendo_los_datos() {
    let mut d = con_limitaciones(
        pc(NORMAL, NORMAL),
        vec![
            Limitacion::sin_admin(),
            Limitacion::driver_no_instalado(),
            Limitacion::driver_no_responde(),
        ],
    );

    let filas = pantalla(&mut d, 80, 24).join("\n");

    for texto in ["Limitación", "anti-cheat.", "NVIDIA", "AMD", "1000 RPM"] {
        assert!(filas.contains(texto), "falta {texto}: {filas}");
    }
}
