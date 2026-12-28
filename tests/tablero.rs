//! Primer punto de prueba de la spec, para el tablero: Instantáneas y teclas adentro,
//! pantalla afuera.

mod comun;

use comun::{
    HORA, Momento, NORMAL, abrir, apretar, cpu, dibujar, disco, gpu, pantalla, pc, ram, recorrer,
};
use pcmonitor::dashboard::Dashboard;
use pcmonitor::fuente::{Componente, Id, Instantanea, Limitacion, Papel};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::KeyCode;
use ratatui::style::Color;

/// Los cinco Componentes del diseño. Lo último son la RAM y el disco.
fn todo(de_la_gpu: Momento, del_cpu: Momento, [memoria, temperatura]: [f64; 2]) -> Vec<Componente> {
    let mut componentes = pc(de_la_gpu, del_cpu);
    componentes.extend(ram(memoria));
    componentes.push(disco("NVMe 1 TB", temperatura));
    componentes
}

/// Los valores de la captura del diseño, después de haber pasado por sus Mín y Máx.
fn como_en_el_diseno() -> Dashboard {
    abrir([
        todo(
            [38.0, 4.0, 0.0, 11.2, 0.6],
            [39.4, 6.2, 980.0, 21.0, 3600.0],
            [42.5, 31.0],
        ),
        todo(
            [68.5, 96.0, 1940.0, 73.4, 3.1],
            [71.0, 88.4, 1620.0, 76.5, 4650.0],
            [61.2, 42.0],
        ),
        todo(
            [61.8, 73.0, 1600.0, 64.8, 2.8],
            [58.8, 36.0, 1390.0, 54.3, 4400.0],
            [53.0, 37.0],
        ),
        todo(
            [62.4, 74.2, 1680.0, 64.8, 2.8],
            [58.2, 34.6, 1340.0, 54.3, 4425.0],
            [54.0, 37.0],
        ),
    ])
}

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
// de las Lecturas anteriores, y las teclas de otros tickets.
const CAPTURA: &str = "
┏━ 1 NVIDIA GeForce GTX 1650 ━━━━━━━━━━━━━━━ GPU ━┳━►2 AMD Ryzen 7 5700X ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ CPU ━┳━━━━━━━━━━━━━━━━━━━━━━━━┓
┃                                                 ┃                                                                         ┃                        ┃
┃  Temperatura Núcleo                             ┃  Temperatura Tctl/Tdie                                      ▄▄▀▀▀▀▄▄    ┃                        ┃
┃  ▄████▄ ▄████▄    ██  ██                        ┃  ▄████▄ ▄████▄    ▄████▄                                   █▀▀██   ▀█   ┃                        ┃
┃  ██         ██    ██  ██                        ┃  ██     ██  ██        ██                                  █   ▀▀▄█████  ┃                        ┃
┃  ██████ ██████    ██████                        ┃  ██████ ██████    ██████                                  █████▀▀▄   █  ┃                        ┃
┃  ██  ██ ██            ██ °C                     ┃      ██ ██  ██    ██     °C                                █▀   ██▄▄█   ┃                        ┃
┃  ▀████▀ ▀████▀ ██     ██ ↑ 0.6                  ┃  ▀████▀ ▀████▀ ██ ▀████▀ ↓ 0.6                              ▀▀▄▄▀▀▀▀    ┃                        ┃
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

// De la misma captura. Las que están en el tablero también dicen su Lectura, como pide
// la spec, y los nombres son los que da la Fuente.
const TARJETAS: &str = "
 ▗▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▖  ▗▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▖  ▗▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▖  ▗▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▖  ▗▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▄▖
    1  GeForce GTX 1650 GPU      ►2  Ryzen 7 5700X    CPU       3  madre B550     Placa       4  DDR4 32 GB       RAM       5  NVMe 1 TB      Disco
       62.4 °C ↑  ├·····█·┤          58.2 °C ↓  ├····█··┤          1340 RPM ↓  ├···█··┤          54.0 % ↑  ├····█···┤          37.0 °C =  ├···█···┤
       en el tablero                 en el tablero                 fuera del tablero             fuera del tablero             fuera del tablero
 ▝▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▘  ▝▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▘  ▝▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▘  ▝▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▘  ▝▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▘";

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
            "19 Sensores    Mín/Máx desde {HORA}    Instantánea {HORA}"
        )),
        "{}",
        filas[0]
    );
    assert_eq!(filas[26].trim_matches(['┃', ' ']), "Espacio libre");
    assert!(filas[33].starts_with('┗') && filas[33].ends_with('┛'));
    assert_eq!(
        filas[27].trim_matches(['┃', ' ']),
        "3, 4 o 5 trae un Componente"
    );
    assert_eq!(
        sin_estela[34..39].join("\n"),
        TARJETAS.trim_start_matches('\n')
    );
    assert_eq!(
        filas[39].trim(),
        "1-5  traer   Tab  panel   Enter  agrandar   < >  mover   + -  ancho   n  sumar   \
         d  quitar   u  deshacer   /  Sensores   r  Mín/Máx   q  salir"
    );
    // En la ventana más angosta que se acomoda, salen las menos usadas.
    assert_eq!(
        pantalla(&mut d, 120, 34)[33].trim(),
        "1-5  traer   Tab  panel   Enter  agrandar   < >  mover   + -  ancho   n  sumar   \
         d  quitar   /  Sensores   q  salir"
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
        let celdas = |d: &mut Dashboard| -> Vec<String> {
            let filas = pantalla(d, ancho, alto);
            assert!(filas[1].contains('►'), "sin color no se nota el foco");
            let celdas = dibujar(d, ancho, alto).content;
            let de_los_paneles = celdas.iter().skip(ancho.into());
            de_los_paneles
                .map(|celda| celda.symbol().replace('►', " "))
                .collect()
        };

        let antes = celdas(&mut d);
        apretar(&mut d, [KeyCode::Tab]);

        // Lo único que aparece o se va es el ventilador chico, en un lugar vacío.
        for (i, (antes, ahora)) in antes.iter().zip(celdas(&mut d)).enumerate() {
            let es_del_ventilador = |celda: &str| [" ", "█", "▀", "▄"].contains(&celda);
            let vacia = antes == " " || ahora == " ";
            assert!(
                *antes == ahora || (vacia && es_del_ventilador(antes) && es_del_ventilador(&ahora)),
                "{ancho}x{alto}, celda {i}: {antes:?} y {ahora:?}"
            );
        }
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

/// Los paneles en los que se ve el ventilador chico: los de la GPU y el CPU.
fn con_ventilador(d: &mut Dashboard, ancho: u16, alto: u16) -> [bool; 2] {
    let pantalla = dibujar(d, ancho, alto);
    let borde = (1..ancho)
        .find(|x| pantalla[(*x, 1)].symbol() == "┳")
        .unwrap();
    let aro = token("cian-riel");
    let hay = |desde: u16, hasta: u16| {
        let mut celdas = pantalla.area.positions().filter(|p| p.y < alto - 6);
        celdas.any(|p| (desde..hasta).contains(&p.x) && pantalla[p].fg == aro)
    };
    [hay(0, borde), hay(borde, ancho)]
}

#[test]
fn el_panel_enfocado_muestra_su_ventilador_si_hay_lugar() {
    let mut d = como_en_el_diseno();
    assert_eq!(con_ventilador(&mut d, 150, 40), [false, true]);
    apretar(&mut d, [KeyCode::Tab]);
    assert_eq!(con_ventilador(&mut d, 150, 40), [true, false]);
    // Más angosto no entra al lado de la cifra.
    assert_eq!(con_ventilador(&mut d, 120, 34), [false, false]);
}

#[test]
fn sin_lectura_del_ventilador_el_panel_no_lo_dibuja() {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes[0].subcomponentes[0].sensores[0].lectura = None;
    let mut d = abrir([componentes]);
    assert_eq!(con_ventilador(&mut d, 150, 40), [false, false]);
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

    assert!(panel_del_cpu(&mut d)[0].starts_with("Temperatura Tctl/Tdie "));
}

#[test]
fn si_un_componente_desaparece_su_panel_queda_con_rayas_y_lo_dice() {
    let sin_cpu = vec![gpu(NORMAL)];
    let mut d = abrir([pc(NORMAL, NORMAL), sin_cpu]);

    assert_eq!(enfocado(&mut d), "2 AMD Ryzen 7 5700X");
    let filas = pantalla(&mut d, 150, 40).join("\n");
    assert!(filas.contains("┃  Temperatura                  — no está"));
    assert!(filas.contains("Carga                        — no está"));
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

    assert!(filas[5].contains("= igual "), "{filas:#?}");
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
fn con_dos_gpu_abre_con_la_primera() {
    let mut segunda = gpu([99.0; 5]);
    segunda.id = Id::new("otra");
    segunda.nombre = "Otra GPU".into();
    let mut d = abrir([vec![gpu(NORMAL), segunda]]);

    assert_eq!(enfocado(&mut d), "1 NVIDIA GeForce GTX 1650");
    assert!(!pantalla(&mut d, 150, 40)[1].contains("Otra GPU"));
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
