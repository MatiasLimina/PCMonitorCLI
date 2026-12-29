//! La ventana chica: entre 80x24 y 120x34, y lo que se ve por debajo.

mod comun;

use std::time::{Duration, Instant};

use pcmonitor::dashboard::{Dashboard, Orden};
use pcmonitor::fuente::{Componente, Instantanea, Limitacion};
use ratatui::crossterm::event::KeyCode::{self, *};
use ratatui::crossterm::event::{KeyEvent, KeyModifiers};

use comun::{
    NORMAL, abrir, apretar, con_muchos, cpu, disco, gpu, paneles, pantalla, pc, ram, recorrer,
    tecla,
};

/// Las tarjetas quedan: 1 GPU, 2 CPU, 3 placa, 4 RAM y 5 disco.
fn cinco() -> Vec<Componente> {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes.extend(ram(54.0));
    componentes.push(disco("NVMe 1 TB", 37.0));
    componentes
}

fn todas() -> Vec<Limitacion> {
    vec![
        Limitacion::sin_admin(),
        Limitacion::driver_no_instalado(),
        Limitacion::driver_no_responde(),
    ]
}

fn limitado(componentes: Vec<Componente>) -> Dashboard {
    recorrer(vec![Instantanea {
        componentes,
        limitaciones: todas(),
    }])
}

fn texto(d: &mut Dashboard) -> String {
    pantalla(d, 80, 24).join("\n")
}

/// El Componente de arriba.
fn arriba(d: &mut Dashboard) -> String {
    let filas = pantalla(d, 80, 24);
    let titulo = filas.iter().find(|fila| fila.starts_with("┏━►")).unwrap();
    let titulo = titulo.trim_start_matches("┏━►");
    titulo.split('━').next().unwrap().trim().into()
}

/// Los números de las tiras.
fn tiras(d: &mut Dashboard) -> Vec<usize> {
    let filas = pantalla(d, 80, 24);
    let abajo = filas.iter().skip_while(|fila| !fila.starts_with('┗'));
    let numeros = abajo.filter_map(|fila| fila.get(1..5)?.trim().parse().ok());
    numeros.collect()
}

#[test]
fn se_ve_un_componente_arriba_y_los_demas_en_tiras() {
    let mut d = abrir([cinco(), cinco()]);
    apretar(&mut d, [Char('1')]);
    for (ancho, alto) in [(80, 24), (100, 30), (119, 33), (119, 60), (200, 33)] {
        let filas = pantalla(&mut d, ancho, alto);
        assert!(
            filas[1].starts_with("┏━►1 NVIDIA GeForce GTX 1650 ━"),
            "{filas:#?}"
        );
        assert!(filas[1].ends_with("━ GPU ━┓"), "{}", filas[1]);
        assert!(filas[12].starts_with('┗'), "{filas:#?}");
        let panel = filas[2..12].join("\n");
        for dato in [
            "Temperatura Núcleo",
            "Carga Núcleo",
            "1000",
            "VRAM usada",
            "Mín 50.0 ├",
        ] {
            assert!(panel.contains(dato), "falta {dato}: {panel}");
        }
        assert!(panel.contains("▄████▄"), "sin cifra: {panel}");

        // Dos renglones por Componente, con el mismo orden que las tarjetas.
        for (i, (numero, datos)) in [
            ("2", ["Temperatura Tctl/Tdie", "Carga Total"]),
            ("3", ["CPU Fan", "Control del CPU"]),
            ("4", ["Carga Memoria", "Usada"]),
            ("5", ["Temperatura Compuesta", "Leído"]),
        ]
        .iter()
        .enumerate()
        {
            let y = 14 + 2 * i;
            assert_eq!(filas[y].trim_start().split(' ').next(), Some(*numero));
            assert!(filas[y].contains(datos[0]), "{}", filas[y]);
            assert!(filas[y + 1].contains(datos[1]), "{}", filas[y + 1]);
        }
        assert!(filas[14].contains("Ryzen 7 5700X"), "{}", filas[14]);
    }
}

#[test]
fn las_teclas_eligen_cual_va_arriba_sin_tocar_el_acomodo() {
    let mut d = abrir([cinco()]);
    let acomodo = paneles(&mut d);
    assert_eq!(arriba(&mut d), "2 AMD Ryzen 7 5700X");
    for (codigo, esperado) in [
        (Down, "3 Placa madre B550"),
        (Right, "4 DDR4 32 GB"),
        (Tab, "5 NVMe 1 TB"),
        (Down, "1 NVIDIA GeForce GTX 1650"),
        (Up, "5 NVMe 1 TB"),
        (Left, "4 DDR4 32 GB"),
        (BackTab, "3 Placa madre B550"),
        (Char('5'), "5 NVMe 1 TB"),
        (Char('9'), "5 NVMe 1 TB"),
    ] {
        apretar(&mut d, [codigo]);
        assert_eq!(arriba(&mut d), esperado, "{codigo:?}");
    }
    // Solo la GPU y el CPU están en el tablero, como al abrir. El foco sigue a los que se
    // eligieron.
    assert_eq!(
        acomodo,
        ["1 NVIDIA GeForce GTX 1650", "►2 AMD Ryzen 7 5700X"]
    );
    let ahora = ["►1 NVIDIA GeForce GTX 1650", "2 AMD Ryzen 7 5700X"];
    assert_eq!(paneles(&mut d), ahora);

    // Al volver a achicarla, sigue el mismo.
    assert_eq!(arriba(&mut d), "5 NVMe 1 TB");
}

#[test]
fn enter_y_repetir_el_numero_agrandan_el_de_arriba_y_esc_vuelve_a_el() {
    for codigo in [Enter, Char('5')] {
        let mut d = abrir([cinco()]);
        pantalla(&mut d, 80, 24);
        apretar(&mut d, [Char('5'), codigo]);
        assert!(texto(&mut d).contains("►En grande"));
        assert_eq!(arriba(&mut d), "5 NVMe 1 TB");

        apretar(&mut d, [Left, Esc]);
        assert!(texto(&mut d).contains("►Tablero"));
        assert_eq!(arriba(&mut d), "4 DDR4 32 GB");
    }
}

#[test]
fn el_panel_que_se_enfoca_con_la_ventana_grande_es_el_que_va_arriba() {
    let mut d = abrir([cinco()]);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Char('5')]);
    pantalla(&mut d, 150, 40);
    apretar(&mut d, [Tab]);
    assert!(arriba(&mut d).starts_with("1 NVIDIA"));

    apretar(&mut d, [Char('2')]);
    assert_eq!(paneles(&mut d)[1], "►2 AMD Ryzen 7 5700X");
}

#[test]
fn con_muchos_componentes_el_elegido_siempre_se_ve_y_dice_cuantos_faltan() {
    let mut d = abrir([con_muchos(10)]);
    pantalla(&mut d, 80, 24);
    // Entran todos, con un solo renglón cada uno.
    assert_eq!(tiras(&mut d), [1, 3, 4, 5, 6, 7, 8, 9, 10]);
    assert!(!texto(&mut d).contains("más"));

    let mut d = abrir([con_muchos(25)]);
    pantalla(&mut d, 80, 24);
    for elegido in (3..=25).chain([1, 2]) {
        apretar(&mut d, [Down]);
        assert!(arriba(&mut d).starts_with(&format!("{elegido} ")));
        let tiras = tiras(&mut d);
        assert!(!tiras.is_empty() && !tiras.contains(&elegido));
        // Los que no se ven, a cada lado de los que sí.
        let otros: Vec<_> = (1..=25).filter(|n| *n != elegido).collect();
        let antes = otros.iter().filter(|n| **n < tiras[0]).count();
        let despues = otros.iter().filter(|n| *n > tiras.last().unwrap()).count();
        assert_eq!(antes + tiras.len() + despues, 24);
        let filas = texto(&mut d);
        for (marca, cuantos) in [('↑', antes), ('↓', despues)] {
            let aviso = format!("{marca} {cuantos} más");
            assert_eq!(filas.contains(&aviso), cuantos > 0, "{aviso}: {filas}");
        }
    }
}

#[test]
fn sin_temperatura_la_tira_dice_la_causa_y_la_carga() {
    let [placa, mut del_cpu] = cpu(NORMAL);
    del_cpu.sensores.pop();
    let mut d = recorrer(vec![Instantanea {
        componentes: vec![gpu(NORMAL), placa, del_cpu],
        limitaciones: vec![Limitacion::driver_no_instalado()],
    }]);
    apretar(&mut d, [Char('1')]);
    let filas = pantalla(&mut d, 80, 24);
    let tira = filas.iter().position(|f| f.contains("Ryzen")).unwrap();
    assert!(filas[tira].contains("— falta PawnIO"), "{filas:#?}");
    assert!(filas[tira + 1].contains("Carga Total"), "{filas:#?}");
}

#[test]
fn un_componente_que_se_fue_sigue_arriba_y_lo_dice() {
    let mut d = abrir([cinco(), pc(NORMAL, NORMAL)]);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Char('5')]);
    assert!(texto(&mut d).contains("Este Componente no está"));
    apretar(&mut d, [Char('1')]);
    let filas = pantalla(&mut d, 80, 24);
    let tira = filas.iter().find(|fila| fila.contains("NVMe")).unwrap();
    assert!(tira.contains("— no está"), "{tira}");
}

#[test]
fn sin_componentes_no_se_rompe_y_lo_dice() {
    let mut d = abrir([vec![]]);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Down, Up, Tab, Char('1'), Enter]);
    assert!(texto(&mut d).contains("No hay Componentes"));
}

#[test]
fn p_fija_en_el_de_arriba_sin_sumar_paneles() {
    let mut d = abrir([cinco()]);
    let acomodo = paneles(&mut d);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Char('4'), Enter, Char('s'), End, Char('p')]);
    let aviso = pantalla(&mut d, 80, 24)[0].clone();
    assert!(aviso.contains("quedó en el panel DDR4 32 GB"), "{aviso}");
    apretar(&mut d, [Esc, Esc]);
    assert!(texto(&mut d).contains("Memoria (Memoria virtual)"));
    assert_eq!(paneles(&mut d), acomodo);

    // Y lo suelta.
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Enter, Char('s'), End, Char('p'), Esc, Esc]);
    assert!(!texto(&mut d).contains("Memoria (Memoria virtual)"));
}

#[test]
fn si_no_entran_todos_los_datos_dice_cuantos_faltan() {
    let mut componentes = cinco();
    for i in 0..4 {
        componentes[2].sensores.push(comun::sensor(
            &format!("Extra {i}"),
            pcmonitor::fuente::TipoDeSensor::Otro,
            Some(1.0),
        ));
    }
    let mut d = abrir([componentes]);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Char('/')]);
    apretar(&mut d, "Extra".chars().map(Char));
    apretar(&mut d, [Enter, Char('p'), Down, Char('p'), Down, Char('p')]);
    apretar(&mut d, [Down, Char('p'), Esc, Char('1')]);
    // Cuatro principales y cuatro fijados, en seis renglones.
    let filas = texto(&mut d);
    assert!(
        filas.contains("Extra 0") && filas.contains("3 más: Enter"),
        "{filas}"
    );
}

const VISTAS: [&[KeyCode]; 4] = [&[], &[Enter], &[Enter, Char('s')], &[Char('/')]];

#[test]
fn todas_las_limitaciones_se_leen_completas_en_80x24_y_la_vista_tambien() {
    for componentes in [cinco(), con_muchos(12)] {
        for vista in VISTAS {
            let mut d = limitado(componentes.clone());
            pantalla(&mut d, 80, 24);
            apretar(&mut d, vista.iter().copied());
            let filas = pantalla(&mut d, 80, 24);
            let banda = filas[1..].iter().take_while(|fila| !fila.starts_with('┏'));
            let palabras: Vec<_> = banda.flat_map(|fila| fila.split_whitespace()).collect();
            let banda = palabras.join(" ");
            for limitacion in todas() {
                assert!(banda.contains(&limitacion.texto), "{banda}");
            }
            let todo = filas.join("\n");
            assert!(!todo.contains("Falta lugar"), "{vista:?}: {todo}");
            assert!(todo.contains("AMD Ryzen 7 5700X"), "{vista:?}: {todo}");
        }
    }
}

/// Lo que no tiene que aparecer: un texto que no entró.
fn sin_cortes(d: &mut Dashboard, que: &str) {
    let filas = texto(d);
    assert!(!filas.contains('…'), "{que}: {filas}");
    assert!(!filas.contains("Falta lugar"), "{que}: {filas}");
}

#[test]
fn en_grande_entra_con_la_linea_y_los_instrumentos() {
    let mut d = abrir(vec![cinco(); 3]);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Enter]);
    for (numero, datos) in [
        (
            '1',
            &[
                "Ventilador #1",
                "Carga Núcleo",
                "últimos 2 s",
                "▸ 3 Sensores más",
            ][..],
        ),
        ('2', &["CPU Fan", "Carga Total", "ahora"]),
        ('3', &["Ventilador del CPU"]),
        (
            '4',
            &[
                "Memoria ocupada y libre",
                "Ocupados GB",
                "Cada bloque es 1 GB de 32",
            ],
        ),
        ('5', &["Leído", "Escrito", "Mín 37.0", "Máx 37.0"]),
    ] {
        apretar(&mut d, [Char(numero)]);
        sin_cortes(&mut d, &numero.to_string());
        let filas = texto(&mut d);
        for dato in datos.iter().filter(|_| numero != '3') {
            assert!(filas.contains(dato), "{numero}, falta {dato}: {filas}");
        }
    }
}

#[test]
fn en_grande_un_renglon_muestra_las_demas_tarjetas() {
    let mut d = abrir([cinco(), cinco()]);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Enter, Char('1')]);
    let filas = pantalla(&mut d, 80, 24);
    let tarjetas = " ►1 GPU   2 CPU 50 °C=   3 Placa 1000 RPM=   4 RAM 54 %=   5 Disco 37 °C=";
    assert_eq!(filas[22], tarjetas);

    // Con muchas, siempre se ve la elegida.
    let mut d = abrir([con_muchos(25)]);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Enter]);
    for elegido in (3..=25).chain([1, 2]) {
        apretar(&mut d, [Tab]);
        let fila = pantalla(&mut d, 80, 24)[22].clone();
        assert!(fila.contains(&format!("►{elegido} ")), "{fila}");
        let vistas = ["Disco", "GPU", "CPU", "Placa"].map(|clase| fila.matches(clase).count());
        let vistas: usize = vistas.iter().sum();
        let numero = |texto: &str| texto.trim().parse::<usize>().unwrap_or(0);
        let antes = fila.split_once('←').map_or(0, |(_, resto)| {
            numero(resto.trim_start().split(' ').next().unwrap())
        });
        let despues = fila.rsplit_once('→').map_or(0, |(resto, _)| {
            numero(resto.trim_end().rsplit(' ').next().unwrap())
        });
        assert_eq!(antes + vistas + despues, 25, "{fila}");
    }
}

#[test]
fn la_lista_y_el_explorador_entran_sin_textos_cortados() {
    use pcmonitor::fuente::TipoDeSensor::*;
    let mut componentes = cinco();
    // Los nombres más largos de la PC de referencia.
    let disco = componentes.last_mut().unwrap();
    let limite = "Thermal Sensor Critical Limit";
    disco
        .sensores
        .push(comun::sensor(limite, Temperatura, Some(70.0)));
    let largo = "tRC (Active to Active/Refresh Delay Time)";
    componentes[3]
        .sensores
        .push(comun::sensor(largo, Timing, Some(45.8)));
    let mut d = abrir([componentes]);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Enter]);
    for numero in '1'..='5' {
        apretar(&mut d, [Char(numero), Char('s')]);
        sin_cortes(&mut d, &format!("lista {numero}"));
        apretar(&mut d, [End]);
        sin_cortes(&mut d, &format!("lista {numero}, al final"));
        // Al lado, la cifra sigue a la vista. La RAM necesita todo el ancho.
        let titulo = &pantalla(&mut d, 80, 24)[1];
        let al_lado = titulo.starts_with(&format!("┏━ {numero} "));
        assert_eq!(al_lado, numero != '4', "{titulo}");
    }
    assert!(texto(&mut d).contains(limite));

    apretar(&mut d, [Char('/')]);
    sin_cortes(&mut d, "explorador");
    assert!(texto(&mut d).contains(" 1 GPU   2 CPU   3 Placa   4 RAM   5 Disco"));
    apretar(&mut d, "tRC".chars().map(Char));
    assert!(texto(&mut d).contains(largo), "{}", texto(&mut d));
    apretar(&mut d, [Esc]);
    for _ in 0..13 {
        apretar(&mut d, [Right]);
        for _ in 0..6 {
            apretar(&mut d, [Tab]);
            sin_cortes(&mut d, "filtro");
        }
    }
}

#[test]
fn si_falta_la_temperatura_el_aviso_en_grande_no_se_corta() {
    let casos = [
        (
            vec![Limitacion::driver_no_instalado()],
            "Falta la temperatura (falta PawnIO)",
        ),
        (
            vec![Limitacion::driver_no_responde()],
            "Falta la temperatura: va la carga",
        ),
    ];
    for (limitaciones, aviso) in casos {
        let [placa, mut del_cpu] = cpu(NORMAL);
        del_cpu.sensores.pop();
        let mut d = recorrer(vec![Instantanea {
            componentes: vec![placa, del_cpu],
            limitaciones,
        }]);
        pantalla(&mut d, 80, 24);
        apretar(&mut d, [Enter]);
        assert!(texto(&mut d).contains(aviso), "{}", texto(&mut d));
    }
}

#[test]
fn por_debajo_de_80x24_dice_que_tamano_necesita() {
    for vista in VISTAS {
        for (ancho, alto) in [(79, 24), (80, 23), (60, 12), (30, 8), (20, 6), (200, 10)] {
            for mut d in [abrir([cinco()]), limitado(cinco())] {
                apretar(&mut d, vista.iter().copied());
                let filas = pantalla(&mut d, ancho, alto);
                let palabras: Vec<_> = filas.iter().flat_map(|f| f.split_whitespace()).collect();
                let texto = palabras.join(" ");
                assert!(texto.contains("80x24"), "{ancho}x{alto}: {filas:#?}");
                assert!(!texto.contains("GPU"), "{ancho}x{alto}: {filas:#?}");
            }
        }
    }
    // En el borde ya se ve la app.
    assert!(!texto(&mut abrir([cinco()])).contains("80x24"));
}

#[test]
fn con_la_vista_tapada_las_teclas_no_cambian_nada_y_q_cierra() {
    for vista in VISTAS {
        let mut d = abrir([cinco()]);
        apretar(&mut d, vista.iter().copied());
        let antes = pantalla(&mut d, 150, 40);
        pantalla(&mut d, 60, 12);
        apretar(&mut d, "1234dnuR<>+-rsp0/v".chars().map(Char));
        apretar(&mut d, [Enter, Esc, Tab, Up, Down, Left, Right, Backspace]);
        assert_eq!(pantalla(&mut d, 150, 40), antes, "{vista:?}");

        pantalla(&mut d, 60, 12);
        assert_eq!(d.tecla(tecla(Char('q'))), Orden::Salir, "{vista:?}");
        let ctrl_c = KeyEvent::new(Char('c'), KeyModifiers::CONTROL);
        assert_eq!(d.tecla(ctrl_c), Orden::Salir);
    }
}

#[test]
fn cambiar_el_tamano_no_pierde_el_acomodo_ni_la_vista() {
    for vista in VISTAS {
        let mut d = recorrer(vec![Instantanea {
            componentes: con_muchos(9),
            limitaciones: vec![],
        }]);
        pantalla(&mut d, 150, 60);
        apretar(&mut d, ('3'..='9').map(Char));
        apretar(&mut d, [Char('+'), Char('<')]);
        apretar(&mut d, vista.iter().copied());
        let antes = pantalla(&mut d, 150, 60);
        for (ancho, alto) in [(80, 24), (100, 30), (40, 10), (120, 34), (119, 60), (1, 1)] {
            pantalla(&mut d, ancho, alto);
        }
        assert_eq!(pantalla(&mut d, 150, 60), antes, "{vista:?}");
    }
}

#[test]
fn lo_que_se_fija_en_una_ventana_chica_entra_en_una_completa() {
    let mut componentes = cinco();
    for i in 0..40 {
        componentes[2].sensores.push(comun::sensor(
            &format!("Extra {i}"),
            pcmonitor::fuente::TipoDeSensor::Otro,
            Some(1.0),
        ));
    }
    let mut d = limitado(componentes);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Char('/')]);
    apretar(&mut d, "Extra".chars().map(Char));
    apretar(&mut d, [Enter]);
    for _ in 0..40 {
        apretar(&mut d, [Char('p'), Down]);
    }
    apretar(&mut d, [Char('p')]);
    assert!(pantalla(&mut d, 80, 24)[0].contains("agrandá la ventana"));
    apretar(&mut d, [Esc]);
    let filas = pantalla(&mut d, 120, 34).join("\n");
    assert!(
        !filas.contains("Falta lugar") && filas.contains("Extra 0"),
        "{filas}"
    );
}

#[test]
fn lo_que_se_fija_en_uno_sin_panel_lo_deja_entrar_despues() {
    let mut componentes = cinco();
    let el_disco = componentes.last_mut().unwrap();
    for i in 0..40 {
        el_disco.sensores.push(comun::sensor(
            &format!("Extra {i}"),
            pcmonitor::fuente::TipoDeSensor::Otro,
            Some(1.0),
        ));
    }
    let mut d = abrir([componentes]);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Char('/')]);
    apretar(&mut d, "Extra".chars().map(Char));
    apretar(&mut d, [Enter]);
    for _ in 0..40 {
        apretar(&mut d, [Char('p'), Down]);
    }
    apretar(&mut d, [Char('p')]);
    assert!(pantalla(&mut d, 80, 24)[0].contains("agrandá la ventana"));

    // Con el tablero vacío, tiene lugar.
    apretar(&mut d, [Esc]);
    pantalla(&mut d, 120, 34);
    apretar(&mut d, [Char('d'), Char('d'), Char('5')]);
    let filas = pantalla(&mut d, 120, 34).join("\n");
    assert!(filas.contains("Extra 0"), "{filas}");
}

#[test]
fn con_todas_las_limitaciones_en_grande_se_sabe_que_mas_hay() {
    let mut d = limitado(con_muchos(12));
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Char('7'), Enter]);
    let filas = texto(&mut d);
    assert!(filas.contains("►7 "), "{filas}");
    assert!(filas.contains("← ") && filas.contains(" →"), "{filas}");
    assert!(filas.contains("Sensores más"), "{filas}");
}

#[test]
fn en_ningun_tamano_se_rompe() {
    for componentes in [vec![], cinco(), con_muchos(120)] {
        for vista in VISTAS {
            for renglones in [0, 1, 6, 9, 12, 14, 18, 40] {
                let limitacion = Limitacion {
                    codigo: "larga".into(),
                    texto: format!("{} ", "palabra-".repeat(8)).repeat(renglones),
                };
                let limitaciones = Vec::from_iter((renglones > 0).then_some(limitacion));
                let instantanea = |componentes| Instantanea {
                    componentes,
                    limitaciones: limitaciones.clone(),
                };
                let mut d = comun::dashboard([
                    Ok(instantanea(componentes.clone())),
                    Ok(instantanea(vec![])),
                ]);
                let inicio = Instant::now();
                d.avanzar(inicio).unwrap();
                pantalla(&mut d, 80, 24);
                apretar(&mut d, vista.iter().copied());
                for segundo in 1..=2 {
                    for (ancho, alto) in
                        [(1, 1), (79, 23), (80, 24), (119, 33), (300, 24), (80, 100)]
                    {
                        pantalla(&mut d, ancho, alto);
                        apretar(&mut d, [Down]);
                    }
                    if segundo == 1 {
                        d.avanzar(inicio + Duration::from_secs(1)).unwrap();
                    }
                }
            }
        }
    }
}

#[test]
fn en_la_tira_un_rotulo_largo_no_pisa_la_lectura() {
    let mut componentes = cinco();
    componentes.last_mut().unwrap().sensores[0].nombre = "Composite Temperature".into();
    let mut d = abrir([componentes]);
    let filas = pantalla(&mut d, 80, 24);
    let tira = filas.iter().find(|fila| fila.contains("NVMe")).unwrap();
    // Sale el Tipo, que ya lo dice la unidad.
    assert!(tira.contains("  Composite Temperature "), "{tira}");
    assert!(tira.contains(" 37.0 °C"), "{tira}");
    // Con lugar, va entero.
    let filas = pantalla(&mut d, 110, 24);
    let tira = filas.iter().find(|fila| fila.contains("NVMe")).unwrap();
    let entero = "Temperatura Composite Temperature ";
    assert!(tira.contains(entero), "{tira}");
}

#[test]
fn al_achicar_la_ventana_va_arriba_el_panel_enfocado() {
    for (teclas, esperado) in [
        (
            &[Char('1'), Enter, Esc, Char('d')][..],
            "2 AMD Ryzen 7 5700X",
        ),
        (
            &[Char('1'), Enter, Esc, Char('n'), Char('5')],
            "5 NVMe 1 TB",
        ),
    ] {
        let mut d = abrir([cinco()]);
        pantalla(&mut d, 150, 40);
        apretar(&mut d, teclas.iter().copied());
        let enfocado = paneles(&mut d).into_iter().find(|p| p.starts_with('►'));
        assert_eq!(enfocado.unwrap(), format!("►{esperado}"));
        assert_eq!(arriba(&mut d), esperado);
    }
}

#[test]
fn en_grande_se_distinguen_los_ventiladores_de_la_placa() {
    use pcmonitor::fuente::{Papel, TipoDeSensor};
    let mut componentes = cinco();
    let super_io = &mut componentes[0].subcomponentes[0].sensores;
    for (nombre, rpm) in [("System Fan #1", 1090.0), ("Chassis Fan #2", 1210.0)] {
        super_io.push(comun::principal(
            "placa",
            nombre,
            TipoDeSensor::Ventilador,
            Papel::Ventilador,
            rpm,
        ));
    }
    let mut d = abrir([componentes]);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Char('3'), Enter]);
    let filas = texto(&mut d);
    assert!(filas.contains("System Fan #1"), "{filas}");
    // Del más largo salen las primeras palabras.
    assert!(filas.contains(" Fan #2 "), "{filas}");
}

/// Dos módulos con los mismos Sensores, como los entrega la Fuente.
fn con_dos_modulos() -> Vec<Componente> {
    use pcmonitor::fuente::{ClaseDeComponente, Id, TipoDeSensor::Timing};
    let mut componentes = cinco();
    for numero in [2, 3] {
        let nombre = format!("Kingston KF3200C16D4/16GX (#{numero})");
        let mut trc = comun::sensor(
            "tRC (Active to Active/Refresh Delay Time)",
            Timing,
            Some(45.8),
        );
        trc.id = Id::new(format!("{nombre}/tRC"));
        let modulo = comun::componente(&nombre, vec![trc], vec![]);
        componentes.push(comun::de_clase(ClaseDeComponente::Ram, modulo));
    }
    componentes
}

#[test]
fn en_la_lista_dos_modulos_iguales_se_distinguen() {
    let mut d = abrir([con_dos_modulos()]);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Char('4'), Enter, Char('s'), End]);
    let filas = texto(&mut d);
    for numero in ["(#2)", "(#3)"] {
        let renglon = filas.lines().find(|fila| fila.contains(numero));
        let renglon = renglon.unwrap_or_else(|| panic!("falta {numero}: {filas}"));
        assert!(renglon.contains("tRC (Active"), "{renglon}");
    }
    // Y la cifra dice de cuál es.
    apretar(&mut d, [Enter]);
    let filas = texto(&mut d);
    assert!(
        filas.contains("tRC (Active") && filas.contains("(#3)"),
        "{filas}"
    );
}

#[test]
fn el_aviso_de_fijar_dice_el_resultado_aunque_el_nombre_sea_largo() {
    let mut d = abrir([con_dos_modulos()]);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Char('4'), Enter, Char('s'), End]);
    for resultado in ["quedó en el panel DDR4 32 GB", "salió del panel DDR4 32 GB"] {
        apretar(&mut d, [Char('p')]);
        let aviso = pantalla(&mut d, 80, 24)[0].clone();
        assert!(aviso.contains(resultado), "{aviso}");
        assert!(aviso.contains("tRC") && aviso.contains("(#3)"), "{aviso}");
    }
}

#[test]
fn el_explorador_dice_entero_por_que_falta_una_lectura() {
    let mut componentes = cinco();
    // La temperatura del CPU.
    let temperatura = &mut componentes[1].sensores[3];
    temperatura.lectura = None;
    temperatura.nombre = "Tctl/Tdie, con un nombre de los más largos".into();
    let mut d = recorrer(vec![Instantanea {
        componentes,
        limitaciones: vec![Limitacion::driver_no_responde()],
    }]);
    pantalla(&mut d, 80, 24);
    apretar(&mut d, [Char('/')]);
    apretar(&mut d, "tctl".chars().map(Char));
    let filas = texto(&mut d);
    assert!(filas.contains("PawnIO no responde"), "{filas}");
    assert!(!filas.contains("PawnIO no respon…"), "{filas}");
}

/// La memoria física y la virtual, con los nombres que les pone LibreHardwareMonitor.
#[test]
fn en_la_lista_se_distinguen_la_memoria_fisica_y_la_virtual() {
    let mut componentes = cinco();
    for componente in &mut componentes {
        let nombre = match componente.nombre.as_str() {
            "DDR4 32 GB" => "Total Memory",
            "Memoria virtual" => "Virtual Memory",
            _ => continue,
        };
        componente.nombre = nombre.into();
        let id = pcmonitor::fuente::Id::new(format!("{nombre}/usada"));
        let usada = comun::sensor(
            "Memory Used",
            pcmonitor::fuente::TipoDeSensor::Datos,
            Some(9.0),
        );
        componente
            .sensores
            .push(pcmonitor::fuente::Sensor { id, ..usada });
    }
    let mut d = abrir([componentes]);
    pantalla(&mut d, 120, 34);
    apretar(&mut d, [Char('4'), Char('4'), Char('s'), End]);
    let filas = pantalla(&mut d, 120, 34).join("\n");
    for nombre in ["Memory Used (Tot", "Memory Used (Vir"] {
        assert!(filas.contains(nombre), "falta {nombre}: {filas}");
    }
}

#[test]
fn al_achicar_despues_de_mirar_en_grande_uno_sin_panel_va_el_enfocado() {
    let mut d = abrir([cinco()]);
    pantalla(&mut d, 150, 40);
    apretar(&mut d, [Char('1'), Enter, Char('5'), Esc]);
    assert_eq!(paneles(&mut d)[0], "►1 NVIDIA GeForce GTX 1650");
    assert_eq!(arriba(&mut d), "1 NVIDIA GeForce GTX 1650");
}
