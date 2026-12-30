//! La ayuda de la tecla `?`: todas las teclas y qué dicen los colores.

mod comun;

use std::time::{Duration, Instant};

use pcmonitor::dashboard::{Dashboard, Orden};
use pcmonitor::fuente::{Componente, Instantanea, Limitacion, TipoDeSensor};
use ratatui::crossterm::event::KeyCode::{self, *};
use ratatui::crossterm::event::{KeyEvent, KeyModifiers};
use ratatui::style::Color;

use comun::{
    NORMAL, abrir, apretar, dashboard_con_demoras, dibujar, disco, pantalla, pc, ram, recorrer,
    tecla,
};

const TAMANOS: [(u16, u16); 5] = [(150, 40), (120, 34), (120, 30), (80, 40), (80, 24)];

/// Donde `?` abre la ayuda: el tablero, en grande, su lista y la lista del explorador.
const VISTAS: [&[KeyCode]; 6] = [
    &[],
    &[Char('d'), Char('d')],
    &[Enter],
    &[Enter, Char('s'), Down, Down, Enter],
    &[Enter, Char('s')],
    &[Char('/'), Enter],
];

fn cinco() -> Vec<Componente> {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes.extend(ram(54.0));
    componentes.push(disco("NVMe 1 TB", 37.0));
    componentes
}

fn limitado() -> Dashboard {
    recorrer(vec![Instantanea {
        componentes: cinco(),
        limitaciones: vec![
            Limitacion::sin_admin(),
            Limitacion::driver_no_instalado(),
            Limitacion::driver_no_responde(),
        ],
    }])
}

/// Con la ventana ya medida, en esa vista.
fn en(mut d: Dashboard, teclas: &[KeyCode], (ancho, alto): (u16, u16)) -> Dashboard {
    dibujar(&mut d, ancho, alto);
    apretar(&mut d, teclas.iter().copied());
    d
}

fn abierta(d: &mut Dashboard) -> bool {
    pantalla(d, 150, 40).join("\n").contains(" Teclas ")
}

/// Sin la cabecera, que puede tener un aviso.
fn vista(d: &mut Dashboard) -> Vec<String> {
    pantalla(d, 150, 40).split_off(1)
}

/// Cada grupo con sus teclas y qué hacen, como se leen en la pantalla.
const GRUPOS: [(&str, &[&str]); 5] = [
    (
        "Tablero (se acomoda desde 120x34)",
        &[
            "1 a 9       traer, elegir o agrandar",
            "Tab flechas elegir un panel",
            "Enter       ponerlo en grande",
            "< >         moverlo; o Alt y flechas",
            "+ -         cambiar su ancho",
            "n           sumar un Componente",
            "d           quitarlo",
            "u           deshacer el último cambio",
            "R           volver al acomodo inicial",
            "v           frenar el ventilador",
        ],
    ),
    (
        "En todas las vistas",
        &[
            "/           buscar entre los Sensores",
            "r           borrar Mín/Máx/historial",
            "g           cambiar los caracteres",
            "Esc         volver o borrar el filtro",
            "q Ctrl+C    salir",
        ],
    ),
    (
        "En grande",
        &[
            "otro Componente (flechas)",
            "abrir la lista de Sensores",
            "Enter       en la lista, a la cifra",
            "0           datos por defecto",
            "p           fijar en su panel o soltar",
            "v           frenar el ventilador",
        ],
    ),
    (
        "Explorador",
        &[
            "A-Z 0-9     son texto en el filtro",
            "1 a 9 Tab   filtrar por Componente",
            "Enter       a la lista; ahí, en grande",
            "p           fijar en su panel o soltar",
        ],
    ),
    (
        "Listas de Sensores, además de flechas",
        &["Inicio Fin  ir al principio o al final"],
    ),
];

#[test]
fn se_abre_desde_todas_las_vistas_y_muestra_todo_en_todos_los_tamanos_y_niveles() {
    for guion in [|| abrir([cinco(), cinco()]), limitado] {
        for tamano in TAMANOS {
            for teclas in VISTAS {
                for nivel in 0..3 {
                    let mut d = en(guion(), teclas, tamano);
                    apretar(&mut d, vec![Char('g'); nivel]);
                    apretar(&mut d, [Char('?')]);
                    let filas = pantalla(&mut d, tamano.0, tamano.1);
                    let texto = filas.join("\n");
                    let caso = format!("{tamano:?} {teclas:?} nivel {nivel}:\n{texto}");
                    for (grupo, renglones) in GRUPOS {
                        assert!(texto.contains(grupo), "falta {grupo} en {caso}");
                        for renglon in renglones {
                            assert!(texto.contains(renglon), "falta {renglon:?} en {caso}");
                        }
                    }
                    assert!(texto.contains("Nunca indica peligro"), "{caso}");
                    // La cabecera sigue a la vista: ahí van los avisos.
                    assert!(filas[0].contains("PCMonitor"), "{caso}");
                    // Los cuatro bordes, enteros.
                    let esquinas = [["╔", "╗", "╚", "╝"], ["#"; 4]][nivel / 2];
                    for esquina in esquinas {
                        assert!(texto.contains(esquina), "sin {esquina} en {caso}");
                    }
                }
            }
        }
    }
}

#[test]
fn no_figuran_las_teclas_que_eran_solo_de_la_maqueta() {
    let mut d = en(abrir([cinco()]), &[Char('?')], (80, 24));
    let teclas: Vec<String> = pantalla(&mut d, 80, 24)
        .iter()
        .flat_map(|fila| {
            let letras: Vec<char> = fila.chars().collect();
            let columna = |desde: usize| letras.iter().skip(desde).take(12).collect::<String>();
            [columna(2), columna(40)]
        })
        .map(|columna| columna.trim().to_string())
        .collect();
    assert!(teclas.contains(&"g".into()), "{teclas:?}");
    for maqueta in ["t", "f", "w"] {
        assert!(!teclas.contains(&maqueta.into()), "{maqueta}: {teclas:?}");
    }
}

#[test]
fn explica_cada_color_con_el_que_se_usa() {
    let mut d = en(abrir([cinco()]), &[Char('?')], (80, 24));
    let filas = pantalla(&mut d, 80, 24);
    let buffer = dibujar(&mut d, 80, 24);
    let color = |muestra: &str| -> Color {
        let (y, fila) = filas
            .iter()
            .enumerate()
            .find(|(_, fila)| fila.contains(muestra))
            .unwrap_or_else(|| panic!("falta {muestra:?}: {filas:#?}"));
        let x = fila[..fila.find(muestra).unwrap()].chars().count();
        buffer[(x as u16, y as u16)].fg
    };
    // Los de `tokens.css`.
    let muestras = [
        ("█ ámbar  Temperatura, Carga y Consumo", 0xd9822b),
        ("█ cian  los demás Tipos de sensor", 0x1bdcdf),
        ("█ amarillo  la cifra elegida y las Limitaciones", 0xf0b445),
    ];
    for (muestra, esperado) in muestras {
        assert_eq!(color(muestra), Color::from_u32(esperado), "{muestra}");
    }
    let texto = filas.join("\n");
    assert!(texto.contains("El color dice qué mide un Sensor. Nunca indica peligro."));
}

#[test]
fn se_cierra_con_esc_enter_o_la_misma_tecla_y_queda_todo_como_estaba() {
    for teclas in VISTAS {
        for cierra in [Esc, Enter, Char('?')] {
            let mut d = en(abrir([cinco()]), teclas, (150, 40));
            let antes = vista(&mut d);
            apretar(&mut d, [Char('?')]);
            assert!(abierta(&mut d), "{teclas:?}");
            // Lo que quedó atrás no cambia.
            apretar(
                &mut d,
                [Char('d'), Char('R'), Char('/'), Char('3'), Char('r'), Tab],
            );
            assert!(abierta(&mut d), "{teclas:?}");
            apretar(&mut d, [cierra]);
            assert_eq!(vista(&mut d), antes, "{teclas:?} {cierra:?}");
        }
    }
}

#[test]
fn con_la_ayuda_abierta_g_cambia_los_caracteres_y_q_cierra_la_app() {
    let mut d = en(abrir([cinco()]), &[Char('?'), Char('g')], (80, 24));
    let filas = pantalla(&mut d, 80, 24);
    assert!(filas[0].contains("en bloques"), "{}", filas[0]);
    assert!(filas.join("\n").contains(" Teclas "), "{filas:#?}");

    assert_eq!(d.tecla(tecla(Char('q'))), Orden::Salir);
    let ctrl_c = KeyEvent::new(Char('c'), KeyModifiers::CONTROL);
    assert_eq!(d.tecla(ctrl_c), Orden::Salir);
}

#[test]
fn al_escribir_el_filtro_o_con_el_menu_abierto_no_se_abre() {
    let mut d = en(abrir([cinco()]), &[Char('/'), Char('?')], (150, 40));
    assert!(!abierta(&mut d));
    assert!(pantalla(&mut d, 150, 40)[2].contains("/ ?"));

    let mut d = en(abrir([cinco()]), &[Char('n'), Char('?')], (150, 40));
    assert!(!abierta(&mut d));
}

#[test]
fn por_debajo_de_80x24_tambien_se_abre() {
    let mut d = en(abrir([cinco()]), &[], (79, 23));
    apretar(&mut d, [Char('?')]);
    assert!(abierta(&mut d));
}

#[test]
fn se_abre_mientras_lee_los_sensores() {
    let mut d = dashboard_con_demoras([None]);
    d.avanzar(Instant::now()).unwrap();
    let mut d = en(d, &[Char('?')], (80, 24));
    assert!(abierta(&mut d));
}

#[test]
fn si_hay_lugar_no_tapa_las_limitaciones() {
    let mut d = en(limitado(), &[Char('?')], (150, 40));
    let filas = pantalla(&mut d, 150, 40);
    let limitaciones = filas.iter().filter(|f| f.starts_with("  Limitación "));
    assert_eq!(limitaciones.count(), 3, "{filas:#?}");
}

#[test]
fn con_la_ayuda_abierta_no_se_anima() {
    let inicio = Instant::now();
    let mut d = en(abrir([cinco()]), &[], (150, 40));
    // Un cuadro son 100 ms; un pedido, 1 s.
    let cuadro = Duration::from_millis(500);
    assert!(d.espera(inicio) <= cuadro, "{:?}", d.espera(inicio));
    apretar(&mut d, [Char('?')]);
    dibujar(&mut d, 150, 40);
    assert!(d.espera(inicio) > cuadro, "{:?}", d.espera(inicio));
}

/// El renglón de abajo.
fn barra(d: &mut Dashboard, (ancho, alto): (u16, u16)) -> String {
    pantalla(d, ancho, alto).last().unwrap().clone()
}

#[test]
fn la_barra_siempre_nombra_la_ayuda_y_no_corta_ninguna_tecla() {
    let con_tipo = [Char('/'), Right, Enter];
    let desde_el_explorador = [
        Char('/'),
        Char('v'),
        Char('r'),
        Char('a'),
        Char('m'),
        Enter,
        Enter,
    ];
    for guion in [|| abrir([cinco()]), limitado] {
        for tamano in TAMANOS {
            for teclas in VISTAS
                .into_iter()
                .chain([&con_tipo[..], &desde_el_explorador])
            {
                let mut d = en(guion(), teclas, tamano);
                let barra = barra(&mut d, tamano);
                assert!(
                    barra.contains(" ?  ayuda"),
                    "{tamano:?} {teclas:?}: {barra}"
                );
                let ultima = if teclas.is_empty() || teclas == VISTAS[1] {
                    "ayuda"
                } else {
                    "Esc  "
                };
                assert!(barra.contains(ultima), "{tamano:?} {teclas:?}: {barra}");
            }
        }
    }
}

#[test]
fn con_la_ayuda_abierta_la_barra_muestra_solo_lo_que_anda() {
    let mut d = en(abrir([cinco()]), &[Char('?')], (150, 40));
    let barra = barra(&mut d, (150, 40));
    for ayuda in ["Esc  cerrar", "g  caracteres", "q  salir"] {
        assert!(barra.contains(ayuda), "{barra}");
    }
    assert!(!barra.contains("quitar"), "{barra}");
}

#[test]
fn las_teclas_de_paginas_de_la_ayuda_andan_en_las_dos_listas() {
    let muchos = (0..60).map(|n| {
        let nombre = format!("Dato {n:02}");
        comun::sensor(&nombre, TipoDeSensor::Voltaje, Some(1.0))
    });
    let mut componentes = cinco();
    componentes[0].sensores.extend(muchos);
    // La placa.
    for teclas in [&[Char('3'), Char('3'), Char('s')][..], &[Char('/'), Enter]] {
        let mut d = en(abrir([componentes.clone()]), teclas, (150, 40));
        let mut antes = pantalla(&mut d, 150, 40);
        for codigo in [PageDown, End, PageUp, Home] {
            apretar(&mut d, [codigo]);
            let ahora = pantalla(&mut d, 150, 40);
            assert_ne!(ahora, antes, "{teclas:?} {codigo:?}");
            antes = ahora;
        }
    }
}

#[test]
fn no_hereda_la_negrita_de_lo_que_tapa() {
    for teclas in VISTAS {
        // Los mismos textos en el mismo lugar, sin nada detrás.
        let mut vacia = dashboard_con_demoras([None]);
        vacia.avanzar(Instant::now()).unwrap();
        let mut vacia = en(vacia, &[Char('?')], (80, 24));
        let limpia = dibujar(&mut vacia, 80, 24);
        let mut d = en(abrir([cinco()]), teclas, (80, 24));
        apretar(&mut d, [Char('?')]);
        let buffer = dibujar(&mut d, 80, 24);
        // Sin la cabecera.
        assert_eq!(buffer.content[80..], limpia.content[80..], "{teclas:?}");

        let mut d = en(abrir([cinco()]), teclas, (150, 40));
        let mut vacia = en(vacia, &[], (150, 40));
        apretar(&mut d, [Char('?')]);
        let abajo = 39 * 150;
        let buffer = dibujar(&mut d, 150, 40);
        let limpia = dibujar(&mut vacia, 150, 40);
        assert_eq!(
            buffer.content[abajo..],
            limpia.content[abajo..],
            "{teclas:?}"
        );
    }
}

#[test]
fn la_ayuda_nunca_deja_la_barra_a_medias() {
    let mut con_barra = 0;
    for guion in [|| abrir([cinco()]), limitado] {
        for ancho in [80, 100, 120, 150] {
            for alto in 24..42 {
                let mut d = en(guion(), &[Char('?')], (ancho, alto));
                let filas = pantalla(&mut d, ancho, alto);
                let abajo = filas.last().unwrap();
                let caja = abajo.contains('╚');
                let entera = ["Esc  cerrar", "g  caracteres", "q  salir"]
                    .iter()
                    .all(|ayuda| abajo.contains(ayuda));
                let caso = format!("{ancho}x{alto}:\n{}", filas.join("\n"));
                assert!(caja != entera, "{caso}");
                if caja {
                    // A los costados no queda nada de lo que tapa.
                    let resto = abajo.trim().trim_matches(['╚', '╝', '═']);
                    assert_eq!(resto, "", "{caso}");
                    assert_eq!(alto, 24, "{caso}");
                }
                con_barra += u32::from(entera);
            }
        }
    }
    assert!(con_barra > 0);
}
