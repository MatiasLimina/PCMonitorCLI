//! La app se adapta a cualquier tamaño: por debajo de 80x24 suelta lo secundario y la Lectura
//! queda.

mod comun;

use pcmonitor::dashboard::{Dashboard, Orden};
use pcmonitor::fuente::{Componente, Instantanea, Limitacion};
use ratatui::crossterm::event::KeyCode::{self, *};
use ratatui::crossterm::event::{KeyEvent, KeyModifiers};

use comun::{Momento, apretar, con_muchos, disco, paneles, pantalla, pc, ram, recorrer, tecla};

const DE_LA_GPU: Momento = [73.4, 21.0, 1234.0, 40.0, 2.0];
const DEL_CPU: Momento = [88.7, 32.0, 987.0, 55.0, 4650.0];

/// Las tarjetas quedan: 1 GPU, 2 CPU, 3 placa, 4 RAM y 5 disco.
fn cinco() -> Vec<Componente> {
    let mut componentes = pc(DE_LA_GPU, DEL_CPU);
    componentes.extend(ram(54.0));
    componentes.push(disco("NVMe 1 TB", 37.2));
    componentes
}

fn todas() -> Vec<Limitacion> {
    vec![
        Limitacion::sin_admin(),
        Limitacion::driver_no_instalado(),
        Limitacion::driver_no_responde(),
    ]
}

fn con(componentes: Vec<Componente>, limitaciones: Vec<Limitacion>) -> Dashboard {
    recorrer(vec![Instantanea {
        componentes,
        limitaciones,
    }])
}

/// En esa ventana, en la vista a la que llevan esas teclas.
fn en(limitaciones: Vec<Limitacion>, teclas: &[KeyCode], (ancho, alto): (u16, u16)) -> Dashboard {
    let mut d = con(cinco(), limitaciones);
    pantalla(&mut d, ancho, alto);
    apretar(&mut d, teclas.iter().copied());
    d
}

fn texto(d: &mut Dashboard, (ancho, alto): (u16, u16)) -> String {
    pantalla(d, ancho, alto).join("\n")
}

const TABLERO: &[KeyCode] = &[Char('1')];
const EN_GRANDE: &[KeyCode] = &[Char('1'), Enter];
const LISTA: &[KeyCode] = &[Char('1'), Enter, Char('s')];
const EXPLORADOR: &[KeyCode] = &[Char('/')];
const VISTAS: [&[KeyCode]; 4] = [TABLERO, EN_GRANDE, LISTA, EXPLORADOR];

#[test]
fn en_71x34_los_paneles_van_con_su_cifra_y_las_tarjetas_muestran_los_demas() {
    let mut d = en(vec![], TABLERO, (71, 34));
    let filas = pantalla(&mut d, 71, 34);
    assert!(filas[1].starts_with("┏━►1 NVIDIA GeForce GTX 1650 ━"));
    assert!(filas[1].contains("┳━ 2 AMD Ryzen 7 5700X ━"));
    let texto = filas.join("\n");
    assert!(texto.contains('█') && texto.contains("73.4 ├"), "{texto}");
    for tarjeta in ["►1 GPU", "2 CPU 89 °C", "3 Placa 987 RPM", "4 RAM 54 %"] {
        assert!(filas[32].contains(tarjeta), "falta {tarjeta}: {texto}");
    }
}

#[test]
fn una_ventana_angosta_y_alta_aprovecha_el_alto() {
    // Los dos paneles, uno debajo del otro, con la cifra más grande y todos sus datos.
    let mut d = en(vec![], TABLERO, (50, 40));
    let angosta = texto(&mut d, (50, 40));
    for dato in [
        "▄████▄",
        "VRAM usada",
        "Mín 73.4",
        "Mín 88.7",
        "Reloj Núcleo #1",
    ] {
        assert!(angosta.contains(dato), "falta {dato}: {angosta}");
    }
    // En grande, los instrumentos van debajo de la cifra.
    let mut d = en(vec![], EN_GRANDE, (60, 40));
    let angosta = texto(&mut d, (60, 40));
    for dato in ["Ventilador #1", "RPM", "Carga Núcleo", "21.0 %", "ahora"] {
        assert!(angosta.contains(dato), "falta {dato}: {angosta}");
    }
}

/// Primero se va la regla, después los otros datos y al final la cifra.
#[test]
fn el_tablero_suelta_primero_lo_secundario() {
    let se_ve = |tamano| {
        let mut d = en(vec![], TABLERO, tamano);
        let texto = texto(&mut d, tamano);
        assert!(texto.contains("1650"), "{texto}");
        [
            texto.contains("Mín 73.4") || texto.contains("73.4 ├"),
            texto.contains("Ventilador #1"),
            texto.contains("▀▀▀") || texto.contains("████"),
        ]
    };
    for ancho in [40, 71, 79] {
        let por_alto: Vec<_> = (3..=40).rev().map(|alto| se_ve((ancho, alto))).collect();
        for [regla, datos, cifra] in &por_alto {
            assert!(!regla || *cifra, "ancho {ancho}: {por_alto:?}");
            assert!(!datos || *cifra, "ancho {ancho}: {por_alto:?}");
        }
        assert_eq!(por_alto[0], [true; 3], "{ancho}");
        assert_eq!(por_alto.last(), Some(&[false; 3]), "{ancho}");
        assert!(por_alto.contains(&[false, false, true]) || ancho > 70);
    }
}

#[test]
fn sin_lugar_para_un_recuadro_queda_un_renglon_por_panel() {
    let mut d = en(vec![], TABLERO, (30, 12));
    apretar(&mut d, ('3'..='5').map(Char));
    let filas = pantalla(&mut d, 30, 12);
    for (fila, datos) in filas[1..6].iter().zip([
        [" 1 ", "GTX 1650", "73.4 °C"],
        [" 2 ", "Ryzen 7 5700X", "88.7 °C"],
        [" 3 ", "Placa madre B550", "987 RPM"],
        [" 4 ", "DDR4 32 GB", "54.0 %"],
        ["►5 ", "NVMe 1 TB", "37.2 °C"],
    ]) {
        assert!(datos.iter().all(|dato| fila.contains(dato)), "{filas:#?}");
    }
    // Las teclas siguen andando, y `Enter` lo pone en grande.
    apretar(&mut d, [Char('<'), Up, Char('d')]);
    let filas = pantalla(&mut d, 30, 12);
    assert!(filas[3].starts_with("►5 "), "{filas:#?}");
    assert!(filas[4].starts_with(" 4 "), "{filas:#?}");
    apretar(&mut d, [Enter]);
    assert!(texto(&mut d, (30, 12)).contains("NVMe 1 TB"));
}

#[test]
fn si_la_lista_no_entra_dice_cuantos_faltan() {
    let mut d = con(con_muchos(25), vec![]);
    pantalla(&mut d, 30, 10);
    apretar(&mut d, [Char('n'), Enter].repeat(23));
    for elegido in (1..=25).chain([1, 2]) {
        apretar(&mut d, [Tab]);
        let filas = pantalla(&mut d, 30, 10);
        let numero = |fila: &String| {
            let numero = fila.trim_start_matches('►').split_whitespace().next()?;
            numero.parse::<usize>().ok()
        };
        let visibles: Vec<_> = filas[1..].iter().filter_map(numero).collect();
        assert!(visibles.contains(&elegido), "{elegido}: {filas:#?}");
        let (antes, despues) = (visibles[0] - 1, 25 - visibles.last().unwrap());
        assert_eq!(antes + visibles.len() + despues, 25);
        for (marca, cuantos) in [('↑', antes), ('↓', despues)] {
            let aviso = format!("{marca} {cuantos} más");
            let esta = filas.join("\n").contains(&aviso);
            assert_eq!(esta, cuantos > 0, "{aviso}: {filas:#?}");
        }
    }
}

#[test]
fn las_listas_y_la_ayuda_dicen_cuanto_falta_aunque_quede_un_renglon() {
    for (vista, cuenta) in [(LISTA, "/6"), (EXPLORADOR, "/19"), (&[Char('?')][..], "↓")] {
        for tamano in [(12, 3), (20, 3), (30, 3)] {
            let mut d = en(vec![], vista, tamano);
            let filas = texto(&mut d, tamano);
            assert!(filas.contains(cuenta), "{tamano:?} {vista:?}: {filas}");
        }
    }
}

/// Primero se va la línea o la regla, y después la cifra.
#[test]
fn en_grande_la_regla_no_queda_con_la_cifra_en_texto() {
    for ancho in 6..80 {
        for alto in 3..24 {
            let mut d = en(vec![], EN_GRANDE, (ancho, alto));
            let filas = texto(&mut d, (ancho, alto));
            let en_texto = filas.contains("73.4 °C");
            let con_regla = filas.contains("├") || filas.matches("73.4").count() > 1;
            assert!(!(en_texto && con_regla), "{ancho}x{alto}: {filas}");
        }
    }
}

/// Una Lectura larga pasa a texto en anchos en los que el gráfico todavía entraría.
#[test]
fn en_grande_el_grafico_no_queda_con_la_cifra_en_texto() {
    for ancho in 20..60 {
        let mut d = comun::abrir([comun::ram(100.0).into()]);
        pantalla(&mut d, ancho, 40);
        apretar(&mut d, [Enter]);
        let filas = texto(&mut d, (ancho, 40));
        let en_texto = filas.contains("100.0 %");
        assert!(!(en_texto && filas.contains("ahora")), "{ancho}: {filas}");
    }
}

#[test]
fn una_ventana_muy_angosta_y_alta_muestra_dos_datos_por_componente() {
    let mut d = en(vec![], &[Char('5')], (30, 45));
    let filas = texto(&mut d, (30, 45));
    for dato in ["73.4 °C", "Carga Total", "37.2 °C", "Leído"] {
        assert!(filas.contains(dato), "falta {dato}: {filas}");
    }
}

#[test]
fn con_un_renglon_y_poco_ancho_las_limitaciones_dejan_su_marca() {
    for vista in VISTAS {
        for ancho in [12, 19, 25] {
            let mut d = Dashboard::new(
                Box::new(comun::FuenteGuionada(
                    [Some(Ok(Instantanea {
                        componentes: cinco(),
                        limitaciones: todas(),
                    }))]
                    .into(),
                )),
                None,
                || comun::HORA.into(),
                true,
                None,
            );
            d.avanzar(std::time::Instant::now()).unwrap();
            pantalla(&mut d, ancho, 1);
            apretar(&mut d, vista.iter().copied());
            let fila = pantalla(&mut d, ancho, 1)[0].clone();
            assert!(fila.starts_with('!'), "{ancho} {vista:?}: {fila}");
            assert!(fila.contains("°C"), "{ancho} {vista:?}: {fila}");
        }
    }
}

#[test]
fn en_40x12_en_grande_se_ve_la_lectura_elegida() {
    for limitaciones in [vec![], todas()] {
        let mut d = en(limitaciones, EN_GRANDE, (40, 12));
        let filas = texto(&mut d, (40, 12));
        assert!(filas.contains("1650") && filas.contains("°C"), "{filas}");

        // Con la lista se elige otra.
        apretar(&mut d, [Char('s')]);
        assert!(texto(&mut d, (40, 12)).contains("73.4 °C"));
        apretar(&mut d, [End]);
        let filas = texto(&mut d, (40, 12));
        let elegida = filas.lines().find(|fila| fila.contains("┃►")).unwrap();
        assert!(elegida.contains("VRAM usada"), "{filas}");
        apretar(&mut d, [Enter]);
        let filas = texto(&mut d, (40, 12));
        assert!(filas.contains("VRAM") && filas.contains("GB"), "{filas}");
        apretar(&mut d, [Char('2')]);
        assert!(texto(&mut d, (40, 12)).contains("2 AMD Ryzen 7 5700X"));
        apretar(&mut d, [Esc]);
        assert!(texto(&mut d, (40, 12)).contains("987 RPM"));
    }
}

#[test]
fn en_40x12_el_explorador_muestra_el_filtro_y_al_menos_una_fila() {
    for limitaciones in [vec![], todas()] {
        let mut d = en(limitaciones, EXPLORADOR, (40, 12));
        apretar(&mut d, "ventil".chars().map(Char));
        let filas = texto(&mut d, (40, 12));
        assert!(filas.contains("/ ventil"), "{filas}");
        assert!(filas.contains("Ventilador #1"), "{filas}");
        assert!(filas.contains("1234 RPM"), "{filas}");
        // El Tipo y el Componente del filtro también se saben.
        apretar(&mut d, [Esc, Right, Tab]);
        let filas = texto(&mut d, (40, 12));
        assert!(filas.contains("Temperatura, GTX 1650"), "{filas}");
        assert!(filas.contains("— sin Lectura"), "{filas}");
        apretar(&mut d, [Enter, Enter]);
        let filas = texto(&mut d, (40, 12));
        assert!(filas.contains("1 NVIDIA") && filas.contains("°C"));
    }
}

#[test]
fn en_20x5_se_ve_una_lectura_con_su_unidad_en_todas_las_vistas() {
    for limitaciones in [vec![], todas()] {
        for vista in VISTAS {
            let mut d = en(limitaciones.clone(), vista, (20, 5));
            let filas = texto(&mut d, (20, 5));
            assert!(filas.contains("73.4 °C"), "{vista:?}: {filas}");
        }
    }
}

#[test]
fn todas_las_teclas_andan_en_una_ventana_minima() {
    for tamano in [(60, 12), (20, 5), (1, 1)] {
        let mut d = en(vec![], &[Char('3'), Char('<'), Char('+')], tamano);
        assert_eq!(paneles(&mut d).len(), 3);
        assert!(paneles(&mut d)[1].starts_with("►3 "));
        pantalla(&mut d, tamano.0, tamano.1);
        apretar(
            &mut d,
            [Char('g'), Char('5'), Enter, Char('s'), End, Char('p')],
        );
        apretar(&mut d, [Enter]);
        let grande = pantalla(&mut d, 150, 40).join("\n");
        assert!(grande.contains("5 NVMe 1 TB"), "{tamano:?}: {grande}");
        assert!(grande.contains("0 vuelve a los datos"), "{tamano:?}");
        assert!(!grande.contains('━'), "g cambió los caracteres");
        for codigo in [Char('q'), Esc, Char('/'), Down] {
            pantalla(&mut d, tamano.0, tamano.1);
            let espera = [Orden::Seguir, Orden::Salir][usize::from(codigo == Char('q'))];
            assert_eq!(d.tecla(tecla(codigo)), espera, "{codigo:?}");
        }
        let ctrl_c = KeyEvent::new(Char('c'), KeyModifiers::CONTROL);
        assert_eq!(d.tecla(ctrl_c), Orden::Salir);
    }
}

#[test]
fn los_avisos_dicen_que_paso_aunque_la_ventana_sea_angosta() {
    let mut d = en(vec![], &[Char('4'), Enter, Char('s'), End], (40, 12));
    for (codigo, aviso) in [
        (Char('p'), "\"Memoria (Memoria …\" quedó en su panel"),
        (Char('p'), "\" salió de su panel"),
        (Home, ""),
        (Char('p'), "\" siempre está en su panel"),
    ] {
        apretar(&mut d, [codigo]);
        let cabecera = pantalla(&mut d, 40, 12)[0].clone();
        assert!(cabecera.contains(aviso), "{cabecera}");
    }
    apretar(&mut d, [Esc, Esc]);
    for (codigo, aviso) in [
        (Char('<'), "Lugar 2 de 3. u deshace"),
        (Char('+'), "Queda en la mitad. u deshace"),
        (Char('d'), "Salió del tablero. u deshace"),
        (Char('u'), "Último cambio deshecho"),
    ] {
        pantalla(&mut d, 30, 12);
        apretar(&mut d, [codigo]);
        let cabecera = pantalla(&mut d, 30, 12)[0].clone();
        assert!(cabecera.contains(aviso), "{cabecera}");
    }
}

#[test]
fn se_fijan_mas_de_los_que_entran_y_el_panel_lo_dice() {
    let mut componentes = cinco();
    for i in 0..60 {
        let extra = comun::sensor(
            &format!("Extra {i}"),
            pcmonitor::fuente::TipoDeSensor::Otro,
            Some(1.0),
        );
        componentes[2].sensores.push(extra);
    }
    let mut d = con(componentes, vec![]);
    pantalla(&mut d, 60, 12);
    apretar(&mut d, [Char('/')]);
    apretar(&mut d, "Extra".chars().map(Char));
    apretar(&mut d, [Enter]);
    apretar(&mut d, [Char('p'), Down].repeat(59));
    apretar(&mut d, [Char('p')]);
    let cabecera = pantalla(&mut d, 60, 12)[0].clone();
    assert!(cabecera.contains("quedó en su panel"), "{cabecera}");
    apretar(&mut d, [Esc, Char('1')]);
    for tamano in [(60, 12), (80, 24), (71, 34), (119, 20), (120, 34), (40, 8)] {
        let filas = texto(&mut d, tamano);
        assert!(filas.contains("más: Enter"), "{tamano:?}: {filas}");
    }
}

#[test]
fn sin_lugar_las_limitaciones_se_resumen_en_un_renglon() {
    for vista in VISTAS {
        for (tamano, resumen) in [
            ((79, 14), "sin permisos, falta PawnIO, PawnIO no responde"),
            ((40, 12), "3 Limitaciones"),
            ((20, 5), "3 Limitaciones"),
            ((30, 2), "3 Limitaciones"),
        ] {
            let mut d = Dashboard::new(
                Box::new(comun::FuenteGuionada(
                    [Some(Ok(Instantanea {
                        componentes: cinco(),
                        limitaciones: todas(),
                    }))]
                    .into(),
                )),
                None,
                || comun::HORA.into(),
                true,
                None,
            );
            d.avanzar(std::time::Instant::now()).unwrap();
            pantalla(&mut d, tamano.0, tamano.1);
            apretar(&mut d, vista.iter().copied());
            let filas = texto(&mut d, tamano);
            assert!(filas.contains(resumen), "{tamano:?} {vista:?}: {filas}");
            assert!(filas.contains("°C"), "{tamano:?} {vista:?}: {filas}");
            let con_marca = filas.lines().filter(|fila| fila.starts_with(" !"));
            assert_eq!(con_marca.count(), 1, "{filas}");
        }
    }
    // Una que la app no conoce.
    let otra = Limitacion {
        codigo: "otra".into(),
        texto: "Un texto que solo conoce la Fuente. ".repeat(20),
    };
    let mut d = en(vec![otra], TABLERO, (40, 12));
    assert!(texto(&mut d, (40, 12)).contains("1 Limitación"));
}

#[test]
fn con_lugar_las_limitaciones_se_leen_completas() {
    let mut d = en(todas(), TABLERO, (71, 34));
    let filas = texto(&mut d, (71, 34));
    let palabras: Vec<_> = filas.split_whitespace().collect();
    for limitacion in todas() {
        assert!(palabras.join(" ").contains(&limitacion.texto), "{filas}");
    }
    assert!(filas.contains("73.4") || filas.contains('█'), "{filas}");
}

/// Los renglones de la ayuda que se juntan al recorrerla hasta el final.
fn recorrer_la_ayuda(d: &mut Dashboard, (ancho, alto): (u16, u16)) -> String {
    let mut todo = Vec::new();
    loop {
        let filas = pantalla(d, ancho, alto);
        todo.push(filas.join("\n"));
        apretar(d, [Down]);
        if pantalla(d, ancho, alto) == filas {
            let palabras: Vec<_> = todo.iter().flat_map(|t| t.split_whitespace()).collect();
            return palabras.join(" ");
        }
    }
}

#[test]
fn la_ayuda_se_lee_y_se_recorre_en_cualquier_tamano() {
    for tamano in [(79, 24), (80, 23), (40, 12), (30, 8), (20, 5), (200, 10)] {
        for vista in [TABLERO, EN_GRANDE] {
            let mut d = en(todas(), vista, tamano);
            apretar(&mut d, [Char('?')]);
            let primera = pantalla(&mut d, tamano.0, tamano.1);
            let titulo = |filas: &[String]| {
                let titulo = filas.iter().find(|fila| fila.contains(" Teclas "));
                titulo.unwrap().clone()
            };
            assert!(titulo(&primera).contains('↓'), "{primera:#?}");
            let todo = recorrer_la_ayuda(&mut d, tamano);
            for palabra in [
                "Tablero",
                "Inicio",
                "Alt",
                "amarillo",
                "Limitaciones",
                "peligro.",
            ] {
                assert!(
                    todo.contains(palabra),
                    "{tamano:?}, falta {palabra}: {todo}"
                );
            }
            // Desde el final, una sola flecha ya la mueve.
            let final_ = pantalla(&mut d, tamano.0, tamano.1);
            assert!(!titulo(&final_).contains('↓'), "{final_:#?}");
            apretar(&mut d, [Up]);
            assert_ne!(pantalla(&mut d, tamano.0, tamano.1), final_);
            apretar(&mut d, [End]);
            assert_eq!(pantalla(&mut d, tamano.0, tamano.1), final_);
            apretar(&mut d, [Home]);
            assert_eq!(pantalla(&mut d, tamano.0, tamano.1), primera);
            apretar(&mut d, [PageDown]);
            assert_ne!(pantalla(&mut d, tamano.0, tamano.1), primera);
            // Al cerrarla está la vista, y vuelve a abrir por el principio.
            apretar(&mut d, [Esc]);
            assert!(texto(&mut d, tamano).contains("73.4") || tamano.0 > 20);
            apretar(&mut d, [Char('?')]);
            assert_eq!(pantalla(&mut d, tamano.0, tamano.1), primera);
        }
    }
}

/// Las Lecturas no se cortan: donde empieza una, sigue con sus decimales o con su unidad.
fn no_corta(texto: &str, caso: &str) {
    for (entera, formas) in [
        ("73", ["73.4", "73 °C"]),
        ("88", ["88.7", "88 °C"]),
        ("37", ["37.2", "37 °C"]),
        ("1234", ["1234 RPM", "1234"]),
    ] {
        for (i, _) in texto.match_indices(entera) {
            let sigue = &texto[i..];
            // Solo, es un Mín, un Máx o el encabezado de otra cosa.
            let bien = formas.iter().any(|forma| sigue.starts_with(forma));
            assert!(bien, "{caso}:\n{texto}");
        }
    }
    for (i, _) in texto.match_indices("73.4 ") {
        let sigue = texto[i + 5..].trim_start_matches(' ');
        // Después del número va la unidad entera o, en una regla, otra cosa.
        assert!(!sigue.starts_with("°\n"), "{caso}:\n{texto}");
    }
}

/// Todos los tamaños por debajo de 80x24, y algunos de ventanas anchas y bajas o angostas y
/// altas, con los tres niveles de caracteres.
fn en_todos_los_tamanos(vista: &[KeyCode], limitaciones: Vec<Limitacion>) {
    let bajas = (1..=81).flat_map(|ancho| (1..=25).map(move |alto| (ancho, alto)));
    let anchas = (1..=23).flat_map(|alto| [(119, alto), (200, alto)]);
    let altas = (1..=79).map(|ancho| (ancho, 45));
    let tamanos: Vec<_> = bajas.chain(anchas).chain(altas).collect();
    let mut d = en(limitaciones, vista, (80, 24));
    for nivel in 0..3 {
        for (ancho, alto) in &tamanos {
            // Alcanza con todos en un nivel; en los otros, uno de cada tres.
            if nivel > 0 && (ancho + alto) % 3 != nivel {
                continue;
            }
            let texto = texto(&mut d, (*ancho, *alto));
            let caso = format!("{ancho}x{alto} {vista:?} nivel {nivel}");
            assert!(!texto.contains("agrandá"), "{caso}:\n{texto}");
            assert!(!texto.contains("Agrandá"), "{caso}:\n{texto}");
            no_corta(&texto, &caso);
            if *ancho >= 20 && *alto >= 5 && vista != EXPLORADOR {
                let hay = ["73.4", "█", "°C"].iter().any(|dato| texto.contains(dato));
                assert!(hay, "{caso}:\n{texto}");
            }
        }
        // Con el filtro a medio escribir es una letra.
        if vista != EXPLORADOR {
            apretar(&mut d, [Char('g')]);
        }
    }
}

#[test]
fn el_tablero_no_se_corta_ni_pide_agrandar_en_ningun_tamano() {
    en_todos_los_tamanos(TABLERO, vec![]);
}

#[test]
fn el_tablero_con_limitaciones_tampoco() {
    en_todos_los_tamanos(TABLERO, todas());
}

#[test]
fn en_grande_no_se_corta_ni_pide_agrandar_en_ningun_tamano() {
    en_todos_los_tamanos(EN_GRANDE, vec![]);
}

#[test]
fn en_grande_con_limitaciones_tampoco() {
    en_todos_los_tamanos(EN_GRANDE, todas());
}

#[test]
fn la_lista_no_se_corta_ni_pide_agrandar_en_ningun_tamano() {
    en_todos_los_tamanos(LISTA, todas());
}

#[test]
fn el_explorador_no_se_corta_ni_pide_agrandar_en_ningun_tamano() {
    en_todos_los_tamanos(EXPLORADOR, vec![]);
}

#[test]
fn la_lista_del_explorador_tampoco() {
    en_todos_los_tamanos(&[Char('/'), Enter], todas());
}

#[test]
fn la_ayuda_no_se_rompe_en_ningun_tamano() {
    let mut d = en(todas(), &[Char('?'), End], (30, 10));
    for (ancho, alto) in (1..=81).flat_map(|ancho| (1..=25).map(move |alto| (ancho, alto))) {
        pantalla(&mut d, ancho, alto);
    }
}

#[test]
fn sin_componentes_o_con_uno_que_se_fue_no_se_rompe() {
    for guion in [vec![vec![]], vec![cinco(), vec![]]] {
        for vista in VISTAS {
            let mut d = comun::abrir(guion.clone());
            pantalla(&mut d, 80, 24);
            apretar(&mut d, vista.iter().copied());
            for (ancho, alto) in (1..=81)
                .step_by(5)
                .flat_map(|ancho| (1..=25).map(move |alto| (ancho, alto)))
            {
                pantalla(&mut d, ancho, alto);
                apretar(&mut d, [Down]);
            }
        }
    }
}
