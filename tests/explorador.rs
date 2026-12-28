//! Primer punto de prueba de la spec, para el explorador: Instantáneas y teclas adentro,
//! pantalla afuera.

mod comun;

use std::time::{Duration, Instant};

use comun::{
    NORMAL, abrir, apretar, componente, con_muchos, de_clase, disco, instantanea, paneles,
    pantalla, pc, principal, ram, sensor, tecla,
};
use pcmonitor::dashboard::{Dashboard, Orden};
use pcmonitor::fuente::{
    ClaseDeComponente, Componente, ErrorFatal, Id, Papel, Sensor, TipoDeSensor,
};
use ratatui::crossterm::event::KeyCode::{
    BackTab, Backspace, Char, Down, End, Enter, Esc, Home, Left, PageDown, Right, Tab, Up,
};
use ratatui::crossterm::event::{KeyEvent, KeyModifiers};

/// Una por clase, y una red, que no tiene tarjeta: 21 Sensores.
fn todo() -> Vec<Componente> {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes.extend(ram(54.0));
    componentes.push(disco("Disco A", 31.0));
    let red = vec![
        sensor("Bajada", TipoDeSensor::Throughput, Some(3.2)),
        sensor("Subida", TipoDeSensor::Throughput, None),
    ];
    componentes.push(componente("Ethernet", red, vec![]));
    componentes
}

/// El explorador abierto, con el filtro listo para escribir.
fn explorar(guion: impl IntoIterator<Item = Vec<Componente>>) -> Dashboard {
    let mut d = abrir(guion);
    apretar(&mut d, [Char('/')]);
    d
}

fn escribir(d: &mut Dashboard, texto: &str) {
    apretar(d, texto.chars().map(Char));
}

fn texto(d: &mut Dashboard) -> String {
    pantalla(d, 150, 40).join("\n")
}

/// Los renglones de la tabla, con los títulos de los Componentes.
fn tabla(d: &mut Dashboard) -> Vec<String> {
    let filas = pantalla(d, 150, 40);
    let encabezado = filas
        .iter()
        .position(|f| f.contains("Lectura") && f.contains("Mín"));
    let encabezado = encabezado.unwrap_or_else(|| panic!("no hay tabla: {filas:#?}"));
    let filas = filas[encabezado + 1..].iter();
    let filas = filas.take_while(|fila| !fila.starts_with('┗'));
    let derecha = filas.map(|fila| fila.chars().skip(33).collect::<String>());
    let sin_borde = |fila: String| fila.trim_end_matches(['┃', '█', ' ']).to_string();
    derecha
        .map(sin_borde)
        .filter(|fila| !fila.trim().is_empty())
        .collect()
}

/// Los nombres de los Sensores a la vista, sin marcas ni títulos.
fn nombres(d: &mut Dashboard) -> Vec<String> {
    let filas = tabla(d);
    // Un título empieza en la segunda columna.
    let de_sensores = filas
        .iter()
        .filter(|f| f.chars().nth(1) == Some(' ') || f.starts_with('►'));
    de_sensores.map(|fila| nombre(fila)).collect()
}

fn nombre(fila: &str) -> String {
    let nombre = fila.trim_start_matches([' ', '►', '■']);
    nombre.split("  ").next().unwrap().to_string()
}

/// El Sensor elegido en la lista.
fn elegido(d: &mut Dashboard) -> String {
    let filas = tabla(d);
    let elegidos: Vec<_> = filas.iter().filter(|f| f.starts_with('►')).collect();
    assert_eq!(elegidos.len(), 1, "{filas:#?}");
    nombre(elegidos[0])
}

/// Lo que dice la cabecera a la derecha.
fn aviso(d: &mut Dashboard) -> String {
    let cabecera = &pantalla(d, 150, 40)[0];
    cabecera.rsplit("  ").next().unwrap().trim().into()
}

#[test]
fn estan_todos_los_sensores_tambien_los_de_otro_y_los_de_subcomponentes() {
    let mut d = explorar([todo()]);

    let filas = tabla(&mut d);
    let titulos: Vec<_> = filas
        .iter()
        .filter(|f| f.chars().nth(1) != Some(' ') && !f.starts_with('►'))
        .map(|f| f.trim())
        .collect();
    assert_eq!(
        titulos,
        [
            "1 NVIDIA GeForce GTX 1650",
            "2 AMD Ryzen 7 5700X",
            "3 Placa madre B550 › Super I/O",
            "4 Memoria virtual",
            "4 DDR4 32 GB",
            "4 Módulo #1",
            "5 Disco A",
            "Ethernet",
        ]
    );
    assert!(texto(&mut d).contains("21 de 21 Sensores"));
    let nombres = nombres(&mut d);
    assert_eq!(nombres.len(), 21, "{nombres:#?}");
    for nombre in ["CPU Fan", "DIMM #1", "Bajada", "Subida"] {
        assert!(
            nombres.iter().any(|n| n == nombre),
            "{nombre}: {nombres:#?}"
        );
    }
}

#[test]
fn cada_fila_dice_lectura_unidad_cambio_min_y_max() {
    let guion = [50.0, 62.4].map(|temperatura| {
        let [_, uso, ventilador, consumo, memoria] = NORMAL;
        pc([temperatura, uso, ventilador, consumo, memoria], NORMAL)
    });
    let mut d = explorar(guion);

    let filas = tabla(&mut d);
    let columnas: Vec<_> = filas[1].split_whitespace().collect();
    assert_eq!(
        columnas[..8],
        ["►", "■", "Núcleo", "Temperatura", "62.4", "°C", "↑", "50.0"]
    );
    assert_eq!(columnas.last(), Some(&"62.4"));
    // Dentro de un Componente van por Tipo, y el que no tiene Lectura lo dice.
    assert_eq!(
        filas[2].split_whitespace().collect::<Vec<_>>(),
        ["Punto", "caliente", "Temperatura", "—", "sin", "Lectura"]
    );
}

#[test]
fn se_filtra_escribiendo_sin_importar_tildes_ni_mayusculas() {
    for (filtro, esperados) in [
        ("nucleo TEMP", vec!["Núcleo"]),
        ("super i/o", vec!["CPU Fan"]),
        ("MB/s", vec!["Leído", "Escrito", "Bajada", "Subida"]),
        ("disco °c", vec!["Compuesta"]),
    ] {
        let mut d = explorar([todo()]);
        escribir(&mut d, filtro);
        assert_eq!(nombres(&mut d), esperados, "{filtro}");
        let cuantos = format!("{} de 21 Sensores", esperados.len());
        assert!(texto(&mut d).contains(&cuantos));
        assert!(texto(&mut d).contains(filtro), "se ve lo escrito");
    }
}

#[test]
fn al_escribir_las_letras_y_los_numeros_son_texto() {
    let mut d = explorar([todo()]);
    for letra in "qrv/ps0159gRdnu+".chars() {
        assert_eq!(d.tecla(tecla(Char(letra))), Orden::Seguir, "{letra}");
    }
    assert!(texto(&mut d).contains("qrv/ps0159gRdnu+"));

    let ctrl_c = KeyEvent::new(Char('c'), KeyModifiers::CONTROL);
    assert_eq!(d.tecla(ctrl_c), Orden::Salir);
    // Otra con Ctrl no es texto. Con AltGr, que Windows informa como Ctrl y Alt, sí.
    d.tecla(KeyEvent::new(Char('x'), KeyModifiers::CONTROL));
    assert!(!texto(&mut d).contains("gRdnu+x"));
    let alt_gr = KeyModifiers::CONTROL | KeyModifiers::ALT;
    d.tecla(KeyEvent::new(Char('@'), alt_gr));
    assert!(texto(&mut d).contains("gRdnu+@"));

    apretar(&mut d, [Backspace; 17]);
    assert!(texto(&mut d).contains("21 de 21 Sensores"));
}

#[test]
fn con_la_lista_elegida_las_teclas_vuelven_a_ser_ordenes() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "temp");
    apretar(&mut d, [Enter]);
    assert_eq!(d.tecla(tecla(Char('q'))), Orden::Salir);
    apretar(&mut d, [Char('x')]);
    assert!(!texto(&mut d).contains("tempx"));

    // `/` sigue con el filtro, y ↑ desde el primero también.
    apretar(&mut d, [Char('/'), Char('e')]);
    assert!(texto(&mut d).contains("tempe"));
    apretar(&mut d, [Down, Down, Up, Up, Char('r')]);
    assert!(texto(&mut d).contains("temper"));
}

#[test]
fn se_filtra_por_tipo_con_las_flechas() {
    let mut d = explorar([todo()]);
    apretar(&mut d, [Right]);
    assert_eq!(
        nombres(&mut d),
        [
            "Núcleo",
            "Punto caliente",
            "Tctl/Tdie",
            "DIMM #1",
            "Compuesta"
        ]
    );
    apretar(&mut d, [Right]);
    assert_eq!(nombres(&mut d), ["Total", "Paquete"]);
    apretar(&mut d, [Left, Left]);
    assert_eq!(nombres(&mut d).len(), 21);

    // También desde la lista, y junto con el texto.
    escribir(&mut d, "nucleo");
    apretar(&mut d, [Enter, Right]);
    assert_eq!(nombres(&mut d), ["Núcleo"]);
}

#[test]
fn se_filtra_por_componente_con_tab_y_con_su_numero() {
    let mut d = explorar([todo()]);
    apretar(&mut d, [Tab, Tab]);
    assert_eq!(nombres(&mut d).len(), 4);
    assert!(tabla(&mut d)[0].contains("2 AMD Ryzen"));
    // La placa y la RAM reúnen a los suyos.
    apretar(&mut d, [Tab]);
    assert_eq!(nombres(&mut d), ["CPU Fan"]);
    apretar(&mut d, [Tab]);
    assert_eq!(nombres(&mut d).len(), 5);
    // Los que no tienen número van al final; después, todos otra vez.
    apretar(&mut d, [BackTab, BackTab, BackTab, BackTab, BackTab]);
    assert_eq!(nombres(&mut d), ["Bajada", "Subida"]);
    apretar(&mut d, [Tab]);
    assert_eq!(nombres(&mut d).len(), 21);

    apretar(&mut d, [Down, Char('5')]);
    assert_eq!(nombres(&mut d), ["Compuesta", "Leído", "Escrito"]);
    apretar(&mut d, [Char('5')]);
    assert_eq!(nombres(&mut d).len(), 21, "repetido, lo saca");
}

#[test]
fn al_costado_dice_cuantos_hay_de_cada_componente_y_de_cada_tipo() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "nucleo");
    let izquierda = |d: &mut Dashboard| -> Vec<String> {
        let filas = pantalla(d, 150, 40);
        let filas = filas[1..33].iter();
        let filas = filas.map(|f| f.chars().take(32).collect::<String>());
        let palabras = filas.map(|f| f.replace(['┃', '▌', '►'], " "));
        palabras
            .map(|f| f.split_whitespace().collect::<Vec<_>>().join(" "))
            .collect()
    };
    let filas = izquierda(&mut d);
    for esperada in [
        "Todos 3",
        "2 AMD Ryzen 7 5700X 1",
        "Ethernet 0",
        "Temperatura 1",
        "Reloj 1",
    ] {
        assert!(
            filas.iter().any(|f| f == esperada),
            "{esperada}: {filas:#?}"
        );
    }
    // Cada columna cuenta lo que daría elegir ahí, con el resto del filtro.
    apretar(&mut d, [Tab]);
    let filas = izquierda(&mut d);
    assert!(filas.iter().any(|f| f == "Reloj 0"), "{filas:#?}");
    assert!(
        filas.iter().any(|f| f == "2 AMD Ryzen 7 5700X 1"),
        "{filas:#?}"
    );
}

#[test]
fn si_nada_coincide_lo_dice_y_explica_como_borrar_el_filtro() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "zzz");
    apretar(&mut d, [Right, Tab]);
    for (ancho, alto) in [(150, 40), (120, 34), (80, 24)] {
        let filas = pantalla(&mut d, ancho, alto).join("\n");
        assert!(filas.contains("Ningún Sensor coincide"), "{filas}");
        assert!(filas.contains("\"zzz\""), "{filas}");
        assert!(filas.contains("Esc borra el filtro"), "{filas}");
    }
    assert!(texto(&mut d).contains("en Temperatura de NVIDIA GeForce GTX 1650"));
    // No hay adónde ir: se sigue escribiendo.
    apretar(&mut d, [Enter, Char('q')]);
    assert!(texto(&mut d).contains("zzzq"));

    apretar(&mut d, [Esc]);
    assert!(texto(&mut d).contains("21 de 21 Sensores"));
    apretar(&mut d, [Esc]);
    assert!(texto(&mut d).contains("►Tablero"));
}

#[test]
fn desde_la_lista_un_filtro_sin_resultados_tambien_se_borra_con_esc() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "ethernet");
    apretar(&mut d, [Down, Right]);
    assert!(texto(&mut d).contains("Ningún Sensor coincide"));
    apretar(&mut d, [Esc]);
    assert!(texto(&mut d).contains("21 de 21 Sensores"));
}

#[test]
fn salir_olvida_el_filtro() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "fan");
    apretar(&mut d, [Enter, Esc]);
    assert!(texto(&mut d).contains("►Tablero"));
    apretar(&mut d, [Char('/')]);
    assert!(texto(&mut d).contains("21 de 21 Sensores"));
}

#[test]
fn enter_lo_abre_en_grande_en_la_cifra_y_esc_vuelve_a_donde_estaba() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "nucleo mhz");
    apretar(&mut d, [Enter]);
    let antes = texto(&mut d);

    apretar(&mut d, [Enter]);
    let grande = texto(&mut d);
    assert!(grande.contains("►En grande"), "{grande}");
    assert!(grande.contains("2 AMD Ryzen 7 5700X"), "{grande}");
    assert!(grande.contains("Reloj  Núcleo #1"), "{grande}");
    assert!(
        grande.contains("0 vuelve a los datos por defecto"),
        "{grande}"
    );
    assert!(grande.contains("volver al explorador"), "{grande}");

    apretar(&mut d, [Esc]);
    assert_eq!(texto(&mut d), antes);
}

#[test]
fn un_sensor_de_un_componente_sin_tarjeta_tambien_se_ve_en_grande() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "bajada");
    apretar(&mut d, [Enter, Enter]);
    let grande = texto(&mut d);
    assert!(grande.contains("►Ethernet"), "{grande}");
    assert!(grande.contains("Throughput  Bajada"), "{grande}");
    assert!(grande.contains("MB/s"), "{grande}");

    // Su lista también anda. No tiene datos por defecto adonde volver.
    apretar(&mut d, [Char('s'), Down, Enter]);
    assert!(texto(&mut d).contains("Throughput  Subida"));
    apretar(&mut d, [Char('0')]);
    assert!(texto(&mut d).contains("Throughput  Subida"));
    // De ahí se pasa a los que tienen tarjeta.
    apretar(&mut d, [Tab]);
    assert!(texto(&mut d).contains("►1 NVIDIA"));
}

#[test]
fn sin_ninguna_tarjeta_un_sensor_en_grande_no_rompe_nada() {
    let red = vec![sensor("Bajada", TipoDeSensor::Throughput, Some(3.2))];
    let mut d = explorar([vec![componente("Ethernet", red, vec![])]]);
    apretar(&mut d, [Enter, Enter]);
    let teclas = [
        Tab,
        BackTab,
        Left,
        Right,
        Char('1'),
        Char('s'),
        Tab,
        Char('p'),
        Char('0'),
    ];
    for tecla in teclas {
        apretar(&mut d, [tecla]);
        assert!(texto(&mut d).contains("Throughput  Bajada"), "{tecla:?}");
    }
}

#[test]
fn si_se_va_el_componente_sin_tarjeta_la_vista_en_grande_lo_dice() {
    let mut d =
        comun::dashboard([todo(), pc(NORMAL, NORMAL)].map(|c| Ok::<_, ErrorFatal>(instantanea(c))));
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    apretar(&mut d, [Char('/')]);
    escribir(&mut d, "bajada");
    apretar(&mut d, [Enter, Enter]);
    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    let grande = texto(&mut d);
    assert!(grande.contains("Throughput  Bajada"), "{grande}");
    assert!(grande.contains("Este Componente no está"), "{grande}");
}

/// Un dashboard que mostró solo la primera Instantánea.
fn con_lo_que_viene(guion: Vec<Vec<Componente>>) -> (Dashboard, Instant) {
    let guion = guion
        .into_iter()
        .map(|c| Ok::<_, ErrorFatal>(instantanea(c)));
    let mut d = comun::dashboard(guion);
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    apretar(&mut d, [Char('/')]);
    (d, inicio)
}

#[test]
fn un_refresco_no_mueve_la_seleccion_ni_borra_el_filtro() {
    // Aparece un disco con otro Sensor que coincide, arriba del elegido.
    let mut despues = todo();
    let nuevo = sensor("Otra", TipoDeSensor::Temperatura, Some(20.0));
    despues[2].sensores.insert(0, nuevo);
    let (mut d, inicio) = con_lo_que_viene(vec![todo(), todo(), despues]);
    escribir(&mut d, "°c");
    apretar(&mut d, [Down, Down, Down]);
    let elegido_antes = elegido(&mut d);
    assert_eq!(elegido_antes, "Tctl/Tdie");
    let antes = tabla(&mut d);

    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    let sin_cambio = |fila: String| fila.replace(" = ", "   ");
    let despues: Vec<_> = tabla(&mut d).into_iter().map(sin_cambio).collect();
    assert_eq!(despues, antes);
    d.avanzar(inicio + Duration::from_secs(2)).unwrap();
    assert_eq!(elegido(&mut d), elegido_antes);
    assert!(texto(&mut d).contains("6 de 22 Sensores"));
}

#[test]
fn escribiendo_un_refresco_tampoco_corta_el_filtro() {
    let (mut d, inicio) = con_lo_que_viene(vec![todo(), todo()]);
    escribir(&mut d, "nu");
    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    escribir(&mut d, "cleo");
    assert_eq!(nombres(&mut d), ["Núcleo", "Núcleo", "Núcleo #1"]);
}

/// Una GPU con cien voltajes más: no entran todos.
fn con_cien() -> Vec<Componente> {
    let mut componentes = todo();
    componentes[2].sensores.extend((1..=100).map(|i| Sensor {
        id: Id::new(format!("extra/{i}")),
        ..sensor(&format!("Riel {i}"), TipoDeSensor::Voltaje, Some(1.0))
    }));
    componentes
}

#[test]
fn una_lista_larga_se_recorre_entera_y_el_elegido_siempre_se_ve() {
    let mut d = explorar([con_cien()]);
    apretar(&mut d, [Down]);
    for _ in 0..120 {
        elegido(&mut d);
        apretar(&mut d, [Down]);
    }
    assert_eq!(elegido(&mut d), "Subida");
    apretar(&mut d, [Home, PageDown]);
    let pagina = elegido(&mut d);
    assert!(pagina.starts_with("Riel"), "{pagina}");
    apretar(&mut d, [End]);
    assert_eq!(elegido(&mut d), "Subida");
}

#[test]
fn el_elegido_encabeza_al_costado_y_las_tarjetas_dicen_cuantos_coinciden() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "nucleo");
    let filas = pantalla(&mut d, 150, 40);
    let pie = filas[34..39].join("\n");
    assert!(pie.contains("coinciden 2"), "{pie}");
    assert!(pie.contains("coinciden 0"), "{pie}");
}

#[test]
fn en_ningun_tamano_se_rompe() {
    for filtro in ["", "nucleo", "zzz"] {
        let mut d = explorar([con_cien()]);
        escribir(&mut d, filtro);
        for ancho in [1, 10, 36, 45, 60, 80, 109, 110, 120, 200] {
            for alto in [1, 2, 6, 8, 12, 24, 34, 60] {
                pantalla(&mut d, ancho, alto);
            }
        }
    }
    let mut vacio = explorar([vec![]]);
    apretar(
        &mut vacio,
        [Down, Enter, Char('p'), Tab, Right, Esc, Char('/')],
    );
    assert!(texto(&mut vacio).contains("0 de 0 Sensores"));
    let mut muchos = explorar([con_muchos(30)]);
    apretar(&mut muchos, [BackTab; 3]);
    assert!(tabla(&mut muchos)[0].contains("28 Disco 28"));
    assert!(
        texto(&mut muchos).contains("► 28 Disco 28"),
        "la elegida se ve"
    );
}

/// Los datos de un panel del tablero, hasta donde hay dos espacios seguidos.
fn panel(d: &mut Dashboard, titulo: &str) -> Vec<String> {
    let filas = pantalla(d, 150, 40);
    let ubicar = |f: &String| f.find(titulo).map(|x| f[..x].chars().count());
    let (y, x) = filas[1..34]
        .iter()
        .enumerate()
        .find_map(|(y, f)| Some((y + 1, ubicar(f)?)))
        .unwrap_or_else(|| panic!("no está {titulo}: {filas:#?}"));
    let filas = filas[y + 1..].iter().map(|f| {
        let dentro: String = f.chars().skip(x - 2).collect();
        dentro.trim_start_matches(['┃', ' ']).to_string()
    });
    filas
        .take_while(|f| !f.contains('━'))
        .map(|f| f.split("  ").next().unwrap().trim().to_string())
        .collect()
}

#[test]
fn p_fija_y_suelta_en_el_panel_de_su_componente() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "caliente");
    apretar(&mut d, [Enter]);
    assert!(!tabla(&mut d)[1].contains('■'));

    apretar(&mut d, [Char('p')]);
    assert_eq!(
        aviso(&mut d),
        "\"Punto caliente\" quedó en el panel NVIDIA GeForce GTX 1650"
    );
    assert!(tabla(&mut d)[1].contains('■'));
    apretar(&mut d, [Esc]);
    let fijado = panel(&mut d, "NVIDIA");
    assert!(fijado.contains(&"Punto caliente".into()), "{fijado:#?}");

    apretar(&mut d, [Char('/')]);
    escribir(&mut d, "caliente");
    apretar(&mut d, [Enter, Char('p')]);
    assert_eq!(
        aviso(&mut d),
        "\"Punto caliente\" salió del panel NVIDIA GeForce GTX 1650"
    );
    assert!(!tabla(&mut d)[1].contains('■'));
    apretar(&mut d, [Esc]);
    assert!(!panel(&mut d, "NVIDIA").contains(&"Punto caliente".into()));
}

#[test]
fn si_el_panel_no_esta_en_el_tablero_p_lo_suma() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "dimm");
    apretar(&mut d, [Enter, Char('p')]);
    assert_eq!(
        aviso(&mut d),
        "\"DIMM #1\" fijado. DDR4 32 GB entró al tablero"
    );
    apretar(&mut d, [Esc]);
    assert!(panel(&mut d, "DDR4 32 GB").contains(&"DIMM #1".into()));
    // El foco del tablero no se mueve, y todo es un solo cambio.
    assert!(texto(&mut d).contains("►2 AMD Ryzen"));
    apretar(&mut d, [Char('u')]);
    assert_eq!(comun::paneles(&mut d).len(), 2);
}

#[test]
fn un_dato_principal_ya_esta_en_su_panel_y_p_no_lo_saca() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "tctl");
    apretar(&mut d, [Enter]);
    assert!(tabla(&mut d)[1].contains('■'));
    let antes = tabla(&mut d);
    apretar(&mut d, [Char('p')]);
    assert_eq!(
        aviso(&mut d),
        "\"Tctl/Tdie\" siempre está en el panel AMD Ryzen 7 5700X"
    );
    assert_eq!(tabla(&mut d), antes);

    // Si el panel no está, lo suma igual.
    apretar(&mut d, [Char('/'), Esc]);
    escribir(&mut d, "compuesta");
    apretar(&mut d, [Enter, Char('p')]);
    assert_eq!(
        aviso(&mut d),
        "\"Compuesta\" ya estaba. Disco A entró al tablero"
    );
}

#[test]
fn sin_panel_posible_p_lo_avisa() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "bajada");
    apretar(&mut d, [Enter, Char('p')]);
    assert_eq!(aviso(&mut d), "Ethernet no tiene panel donde fijarlo");
    apretar(&mut d, [Enter, Char('p')]);
    assert_eq!(aviso(&mut d), "Ethernet no tiene panel donde fijarlo");
}

#[test]
fn en_grande_p_fija_el_de_la_cifra_o_el_elegido_en_la_lista() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "caliente");
    apretar(&mut d, [Enter, Enter, Char('p')]);
    assert_eq!(
        aviso(&mut d),
        "\"Punto caliente\" quedó en el panel NVIDIA GeForce GTX 1650"
    );

    apretar(&mut d, [Char('s')]);
    let fijado = |d: &mut Dashboard| {
        let filas = pantalla(d, 150, 40);
        let fila = filas
            .iter()
            .find(|f| f.contains("cifra") && f.contains("Punto caliente"));
        fila.unwrap().contains('■')
    };
    assert!(fijado(&mut d));
    assert!(texto(&mut d).contains("■ en su panel"));
    // La lista sigue abierta.
    apretar(&mut d, [Char('p')]);
    assert!(!fijado(&mut d));
    assert_eq!(
        aviso(&mut d),
        "\"Punto caliente\" salió del panel NVIDIA GeForce GTX 1650"
    );
}

#[test]
fn lo_fijado_sigue_en_su_lugar_aunque_el_sensor_se_vaya_o_se_quite_el_panel() {
    let mut sin_caliente = todo();
    sin_caliente[2].sensores.remove(1);
    let (mut d, inicio) = con_lo_que_viene(vec![todo(), sin_caliente, todo()]);
    escribir(&mut d, "caliente");
    apretar(&mut d, [Enter, Char('p'), Esc]);
    let antes = panel(&mut d, "NVIDIA");
    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    // La Temperatura ya tiene con qué comparar: "= igual".
    let despues = panel(&mut d, "NVIDIA");
    let datos = |panel: &[String]| panel[8..].to_vec();
    assert_eq!(datos(&despues), datos(&antes));
    d.avanzar(inicio + Duration::from_secs(2)).unwrap();

    apretar(&mut d, [Char('1'), Char('d')]);
    assert_eq!(comun::paneles(&mut d).len(), 1);
    apretar(&mut d, [Char('1')]);
    assert!(panel(&mut d, "NVIDIA").contains(&"Punto caliente".into()));
}

#[test]
fn deshacer_y_el_acomodo_inicial_alcanzan_a_los_fijados() {
    let mut d = explorar([todo()]);
    escribir(&mut d, "caliente");
    apretar(&mut d, [Enter, Char('p'), Esc]);
    let caliente = "Punto caliente".to_string();
    assert!(panel(&mut d, "NVIDIA").contains(&caliente));

    apretar(&mut d, [Char('R')]);
    assert!(aviso(&mut d).starts_with("Acomodo inicial"));
    assert!(!panel(&mut d, "NVIDIA").contains(&caliente));
    apretar(&mut d, [Char('u')]);
    assert!(panel(&mut d, "NVIDIA").contains(&caliente));
    apretar(&mut d, [Char('u')]);
    assert!(!panel(&mut d, "NVIDIA").contains(&caliente));
}

#[test]
fn si_no_hay_alto_no_fija_y_lo_avisa() {
    let mut d = explorar([con_cien()]);
    escribir(&mut d, "riel");
    apretar(&mut d, [Enter]);
    let mut fijados = 0;
    loop {
        texto(&mut d);
        apretar(&mut d, [Char('p')]);
        if aviso(&mut d) == "No hay alto para fijarlo: agrandá la ventana" {
            break;
        }
        fijados += 1;
        assert!(fijados < 60, "nunca se llena");
        apretar(&mut d, [Down]);
    }
    assert!(fijados > 10, "{fijados}");
    // Nada quedó cortado: están los cinco principales y todos los fijados.
    apretar(&mut d, [Esc]);
    let filas = panel(&mut d, "NVIDIA");
    let rieles = filas.iter().filter(|f| f.starts_with("Riel")).count();
    assert_eq!(rieles, fijados, "{filas:#?}");
    // Con el tablero lleno tampoco entra otra fila.
    apretar(&mut d, [Char('3'), Char('4')]);
    assert!(aviso(&mut d).starts_with("No entra otro panel"));
}

#[test]
fn con_dos_filas_la_que_tiene_fijados_ocupa_mas() {
    let mut d = explorar([con_cien()]);
    escribir(&mut d, "riel");
    apretar(&mut d, [Enter]);
    for _ in 0..12 {
        apretar(&mut d, [Char('p'), Down]);
    }
    apretar(&mut d, [Esc, Char('3')]);
    let filas = panel(&mut d, "NVIDIA");
    let rieles = filas.iter().filter(|f| f.starts_with("Riel")).count();
    assert_eq!(rieles, 12, "{filas:#?}");
    assert!(panel(&mut d, "Placa madre").len() >= 5);
}

#[test]
fn una_lectura_larguisima_no_rompe_una_ventana_angosta() {
    let enorme = sensor("Raro", TipoDeSensor::Otro, Some(1e30));
    let mut d = explorar([vec![componente("Ethernet", vec![enorme], vec![])]]);
    for ancho in 1..=120 {
        pantalla(&mut d, ancho, 24);
    }
}

#[test]
fn el_sensor_abierto_desde_el_explorador_sigue_en_la_cifra_si_cambia_el_de_por_defecto() {
    let mut sin_temperatura = todo();
    for sensor in sin_temperatura.iter_mut().flat_map(|c| &mut c.sensores) {
        if sensor.nombre == "Tctl/Tdie" {
            sensor.lectura = None;
        }
    }
    let (mut d, inicio) = con_lo_que_viene(vec![sin_temperatura, todo()]);
    escribir(&mut d, "cpu carga");
    // Sin temperatura, la Carga es también la cifra por defecto: no hay a qué volver.
    apretar(&mut d, [Down, Enter]);
    assert!(texto(&mut d).contains("Carga  Total"));
    assert!(!texto(&mut d).contains("por defecto"));
    // La pidió el usuario: no está ahí de reemplazo.
    assert!(!texto(&mut d).contains("mientras tanto"));

    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    let despues = texto(&mut d);
    assert!(despues.contains("Carga  Total"), "{despues}");
    assert!(despues.contains("por defecto"), "{despues}");
}

#[test]
fn si_el_sensor_abierto_desde_el_explorador_desaparece_no_lo_reemplaza_otro() {
    let placa = |ventiladores: &[&str]| {
        let ventiladores = ventiladores.iter().map(|nombre| {
            let (tipo, papel) = (TipoDeSensor::Ventilador, Papel::Ventilador);
            principal("placa", nombre, tipo, papel, 900.0)
        });
        let placa = componente("Placa X", ventiladores.collect(), vec![]);
        vec![de_clase(ClaseDeComponente::PlacaMadre, placa)]
    };
    let antes = placa(&["System Fan #1", "System Fan #2"]);
    let (mut d, inicio) = con_lo_que_viene(vec![antes, placa(&["System Fan #2"])]);
    escribir(&mut d, "#1");
    apretar(&mut d, [Down, Enter]);

    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    let despues = texto(&mut d);
    assert!(despues.contains("Ventilador  System Fan #1"), "{despues}");
    assert!(despues.contains("—  sin Lectura"), "{despues}");
}

#[test]
fn p_no_fija_el_dato_principal_de_un_componente_que_no_esta() {
    let sin_disco = || {
        let mut componentes = todo();
        componentes.retain(|c| c.nombre != "Disco A");
        componentes
    };
    let (mut d, inicio) = con_lo_que_viene(vec![todo(), sin_disco(), todo()]);
    // La quinta tarjeta: GPU, CPU, placa, RAM y el disco.
    apretar(&mut d, [Esc, Char('5'), Char('5')]);
    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    apretar(&mut d, [Char('p')]);
    assert!(aviso(&mut d).contains("siempre está"), "{}", aviso(&mut d));

    apretar(&mut d, [Esc]);
    let ausente = panel(&mut d, "Disco A").join("\n");
    assert!(!ausente.contains("Compuesta"), "{ausente}");
}

#[test]
fn volver_al_tablero_por_el_explorador_enfoca_lo_ultimo_que_se_agrando() {
    let mut d = abrir([todo()]);
    let mut enfocado = |teclas: &[_]| {
        apretar(&mut d, teclas.iter().copied());
        let mut paneles = paneles(&mut d).into_iter();
        paneles.find(|p| p.starts_with('►')).unwrap()
    };
    // Agranda el CPU, pasa a la GPU y sale con la barra.
    let foco = enfocado(&[Char('2'), Enter, Char('1'), Char('/'), Esc]);
    assert!(foco.starts_with("►1 "), "{foco}");
    // Abre un Sensor de la GPU desde el explorador y sale con Esc.
    let foco = enfocado(&[Char('2'), Char('/'), Down, Enter, Esc, Esc]);
    assert!(foco.starts_with("►1 "), "{foco}");
}

#[test]
fn un_aviso_en_una_ventana_sin_ancho_no_cierra_la_app() {
    let mut d = explorar([todo()]);
    apretar(&mut d, [Down, Char('p')]);
    pantalla(&mut d, 1, 10);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::TestBackend::new(0, 10)).unwrap();
    terminal.draw(|frame| d.dibujar(frame)).unwrap();
}
