//! Primer punto de prueba de la spec, para la lista de Sensores de la vista En grande:
//! Instantáneas y teclas adentro, pantalla afuera.

mod comun;

use comun::{
    NORMAL, abrir, apretar, componente, de_clase, dibujar, disco, pantalla, pc, ram, sensor,
};
use pcmonitor::dashboard::Dashboard;
use pcmonitor::fuente::{ClaseDeComponente, Componente, Sensor, TipoDeSensor};
use ratatui::crossterm::event::KeyCode::{
    self, BackTab, Char, Down, End, Enter, Esc, Home, Left, PageDown, Right, Tab, Up,
};

/// Una por clase: 1 GPU, 2 CPU, 3 placa, 4 RAM y 5 disco.
fn cinco() -> Vec<Componente> {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes.extend(ram(54.0));
    componentes.push(disco("Disco A", 31.0));
    componentes
}

/// El Componente con ese número, en grande.
fn en_grande(guion: impl IntoIterator<Item = Vec<Componente>>, numero: char) -> Dashboard {
    let mut d = abrir(guion);
    apretar(&mut d, [Enter, Char(numero)]);
    d
}

fn texto(d: &mut Dashboard) -> String {
    pantalla(d, 150, 40).join("\n")
}

/// Sin la cabecera, que avisa lo que se eligió.
fn cuerpo(d: &mut Dashboard) -> String {
    pantalla(d, 150, 40)[1..].join("\n")
}

#[test]
fn empieza_cerrada_y_el_renglon_dice_cuantos_mas_hay() {
    // La GPU tiene seis y se ven tres; la RAM, cinco, y se ven tres.
    for (numero, renglon) in [('1', "▸ 3 Sensores más"), ('4', "▸ 2 Sensores más")] {
        let mut d = en_grande([cinco()], numero);
        for (ancho, alto) in [(150, 40), (120, 34), (80, 24)] {
            let filas = pantalla(&mut d, ancho, alto).join("\n");
            assert!(!filas.contains("Datos por defecto"), "{filas}");
            if ancho >= 120 {
                assert!(filas.contains(renglon), "{filas}");
                assert!(filas.contains(" s  elegir"), "{filas}");
            } else {
                // Sin instrumentos a la vista, son todos menos el de la cifra.
                assert!(filas.contains("Sensores más"), "{filas}");
            }
        }
    }
}

/// Los renglones de la lista abierta, sin lo que hay a la izquierda. El primero es el
/// título.
fn lista(d: &mut Dashboard) -> Vec<String> {
    let filas = pantalla(d, 150, 40);
    let titulo = filas.iter().position(|f| f.contains("►▾ "));
    let titulo = titulo.unwrap_or_else(|| panic!("está cerrada: {filas:#?}"));
    let columna = filas[titulo].chars().position(|c| c == '┳').unwrap();
    let derecha = filas[titulo..]
        .iter()
        .take_while(|fila| !fila.starts_with('┗'));
    let derecha = derecha.map(|fila| fila.chars().skip(columna + 1).collect::<String>());
    // Tampoco la marca de los que están en su panel, ni la nota que la explica.
    let sin_marcas = |fila: String| {
        let fila = fila.replace("■ en su panel", "").replace('■', " ");
        let fila = fila.trim_matches(['┃', '█', '━', '┓', ' ']);
        fila.replace("►   ", "► ").replace("►  ", "► ")
    };
    let filas = derecha.map(sin_marcas);
    filas.filter(|fila| !fila.is_empty()).collect()
}

/// Lo mismo, sin las Lecturas: hasta donde hay dos espacios seguidos.
fn nombres(d: &mut Dashboard) -> Vec<String> {
    let filas = lista(d);
    let nombre = |fila: &String| fila.split("  ").next().unwrap().to_string();
    filas.iter().map(nombre).collect()
}

/// El renglón elegido.
fn elegido(d: &mut Dashboard) -> String {
    let filas = nombres(d).split_off(1);
    let elegidos: Vec<_> = filas.iter().filter(|f| f.starts_with('►')).collect();
    assert_eq!(elegidos.len(), 1, "{filas:#?}");
    elegidos[0].trim_start_matches('►').trim().into()
}

/// El renglón que dice qué mide la cifra.
fn rotulo(d: &mut Dashboard) -> String {
    let filas = pantalla(d, 150, 40);
    let dentro = filas[3].split('┃').nth(1).unwrap();
    dentro.trim().into()
}

fn esta_cerrada(d: &mut Dashboard) -> bool {
    !texto(d).contains("▾")
}

#[test]
fn s_y_abajo_la_abren_sobre_los_instrumentos() {
    for tecla in [Char('s'), Down] {
        let mut d = en_grande([cinco()], '1');
        assert!(texto(&mut d).contains(" Carga Núcleo ━"));

        apretar(&mut d, [tecla]);

        assert_eq!(
            nombres(&mut d),
            [
                "►▾ 6 Sensores",
                "Datos por defecto",
                "► Temperatura Núcleo",
                "Ventilador #1",
                "Carga Núcleo",
                "Temperatura",
                "Punto caliente",
                "Consumo",
                "Total",
                "Datos",
                "VRAM usada",
            ]
        );
        let texto = texto(&mut d);
        assert!(!texto.contains("más "), "{texto}");
        assert!(!texto.contains(" Carga Núcleo ━"), "{texto}");
        // La cifra sigue a la vista, y las teclas son las de la lista.
        assert_eq!(rotulo(&mut d), "Temperatura  Núcleo");
        assert!(texto.contains("Enter  poner en la cifra"), "{texto}");
    }
}

#[test]
fn cada_renglon_dice_la_lectura_y_cual_esta_en_la_cifra() {
    let mut antes = NORMAL;
    antes[2] = 900.0;
    let mut d = en_grande([pc(antes, NORMAL), cinco()], '1');
    apretar(&mut d, [Char('s')]);
    let filas = lista(&mut d);
    let palabras = |nombre: &str| -> Vec<String> {
        let fila = filas.iter().find(|f| f.contains(nombre)).unwrap();
        let resto = fila.split(nombre).nth(1).unwrap();
        resto.split_whitespace().map(String::from).collect()
    };

    assert_eq!(palabras("Temperatura Núcleo"), ["cifra", "50.0", "°C", "="]);
    assert_eq!(palabras("Ventilador #1"), ["1000", "RPM", "↑"]);
    assert_eq!(palabras("Punto caliente"), ["—"]);
}

#[test]
fn enter_pone_el_sensor_en_la_cifra_y_cierra() {
    let mut d = en_grande([cinco()], '1');
    apretar(&mut d, [Char('s'), Down, Down, Down, Down]);
    assert_eq!(elegido(&mut d), "Total");

    apretar(&mut d, [Enter]);

    assert!(esta_cerrada(&mut d));
    assert_eq!(rotulo(&mut d), "Consumo  Total");
    let filas = texto(&mut d);
    assert!(filas.contains("Máx 40.0"), "{filas}");
    assert!(!filas.contains("Falta la temperatura"), "{filas}");
    // Al abrirla otra vez, empieza en el de la cifra.
    apretar(&mut d, [Char('s')]);
    assert_eq!(elegido(&mut d), "Total");
}

#[test]
fn esc_y_s_cierran_sin_cambiar_nada() {
    for tecla in [Esc, Char('s')] {
        let mut d = en_grande([cinco()], '1');
        let antes = texto(&mut d);

        apretar(&mut d, [Char('s'), Down, Down, tecla]);

        assert_eq!(texto(&mut d), antes);
    }
    // El siguiente Esc sí sale de la vista.
    let mut d = en_grande([cinco()], '1');
    apretar(&mut d, [Char('s'), Esc, Esc]);
    assert!(texto(&mut d).contains("►Tablero"));
}

#[test]
fn cero_vuelve_a_los_datos_por_defecto_y_se_ve_como() {
    // La placa tiene uno solo.
    for numero in ['1', '2', '4', '5'] {
        let mut d = en_grande([cinco()], numero);
        for (ancho, alto) in [(150, 40), (120, 34), (80, 24)] {
            assert!(
                !pantalla(&mut d, ancho, alto)
                    .join("\n")
                    .contains("por defecto")
            );
        }
        let antes = cuerpo(&mut d);

        apretar(&mut d, [Char('s'), End, Enter]);
        assert_ne!(cuerpo(&mut d), antes);
        assert!(texto(&mut d).contains("0 vuelve a los datos por defecto"));
        for (ancho, alto) in [(120, 34), (80, 24)] {
            let filas = pantalla(&mut d, ancho, alto);
            let teclas = filas.last().unwrap();
            assert!(teclas.contains("0  por defecto"), "{teclas}");
            assert!(teclas.contains("Esc  volver al tablero"), "{teclas}");
        }

        apretar(&mut d, [Char('0')]);
        assert_eq!(cuerpo(&mut d), antes);

        // También con la lista abierta.
        apretar(&mut d, [Char('s'), End, Enter, Char('s'), Char('0')]);
        assert_eq!(cuerpo(&mut d), antes);
    }
}

#[test]
fn elegir_el_principal_es_volver_a_los_datos_por_defecto() {
    let mut d = en_grande([cinco()], '1');
    let antes = cuerpo(&mut d);
    apretar(&mut d, [Char('s'), End, Enter, Char('s'), Home, Enter]);
    assert_eq!(cuerpo(&mut d), antes);
}

#[test]
fn se_puede_elegir_el_principal_aunque_otro_este_en_su_lugar() {
    let mut componentes = cinco();
    // La GPU, sin la Lectura de temperatura: la cifra pasa a la Carga.
    componentes[2].sensores[0].lectura = None;
    let mut d = en_grande([componentes], '1');
    assert_eq!(rotulo(&mut d), "Carga  Núcleo");

    apretar(&mut d, [Char('s'), Home, Enter]);

    assert_eq!(rotulo(&mut d), "Temperatura  Núcleo");
    assert!(texto(&mut d).contains("—  sin Lectura"));
}

#[test]
fn el_lugar_del_que_paso_a_la_cifra_lo_toma_el_principal() {
    let mut d = en_grande([cinco()], '1');
    apretar(&mut d, [Char('s'), Down, Down, Enter]);
    assert_eq!(rotulo(&mut d), "Carga  Núcleo");
    let filas = texto(&mut d);
    assert!(filas.contains(" Temperatura Núcleo ━"), "{filas}");
    assert!(!filas.contains(" Carga Núcleo ━"), "{filas}");
}

#[test]
fn en_la_placa_el_ventilador_del_cpu_toma_el_lugar_del_elegido() {
    let mut componentes = cinco();
    let fan = Sensor {
        papel: Some(pcmonitor::fuente::Papel::Ventilador),
        ..sensor("System Fan #1", TipoDeSensor::Ventilador, Some(870.0))
    };
    componentes[0].subcomponentes[0].sensores.push(fan);
    let mut d = en_grande([componentes], '3');
    apretar(&mut d, [Char('s'), Down, Enter]);

    assert_eq!(rotulo(&mut d), "Ventilador  System Fan #1");
    let filas = texto(&mut d);
    let ventiladores: Vec<_> = filas.lines().filter(|f| f.contains("CPU Fan")).collect();
    assert_eq!(ventiladores.len(), 1, "{filas}");
    assert!(ventiladores[0].contains("1000 RPM"), "{filas}");
}

#[test]
fn los_datos_por_defecto_encabezan_y_el_resto_va_por_tipo() {
    use TipoDeSensor::*;
    let mut componentes = cinco();
    // La Fuente los entrega mezclados y en otro orden.
    componentes[2].sensores.extend([
        sensor("Bus", Reloj, Some(1.0)),
        sensor("Memoria", Temperatura, Some(1.0)),
        sensor("Video", Carga, Some(1.0)),
        sensor("Memoria", Reloj, Some(1.0)),
    ]);
    let mut d = en_grande([componentes], '1');
    apretar(&mut d, [Char('s')]);

    assert_eq!(
        nombres(&mut d)[5..],
        [
            "Temperatura",
            "Punto caliente",
            "Memoria",
            "Consumo",
            "Total",
            "Carga",
            "Video",
            "Reloj",
            "Bus",
            "Memoria",
            "Datos",
            "VRAM usada",
        ]
    );
}

#[test]
fn el_cpu_incluye_su_ventilador_y_la_placa_los_del_super_io() {
    let mut d = en_grande([cinco()], '2');
    apretar(&mut d, [Char('s')]);
    assert_eq!(
        nombres(&mut d)[..5],
        [
            "►▾ 5 Sensores",
            "Datos por defecto",
            "► Temperatura Tctl/Tdie",
            "Ventilador (Super I/O)",
            "Carga Total",
        ]
    );
    apretar(&mut d, [Down, Enter]);
    let rotulo = rotulo(&mut d);
    assert!(rotulo.starts_with("Ventilador  CPU Fan"), "{rotulo}");
    assert!(rotulo.ends_with("lo mide el Super I/O"), "{rotulo}");

    apretar(&mut d, [Char('3'), Char('s')]);
    assert_eq!(
        nombres(&mut d),
        ["►▾ 1 Sensor", "Datos por defecto", "► CPU Fan"]
    );
}

#[test]
fn la_ram_incluye_los_modulos_y_la_memoria_virtual() {
    let mut d = en_grande([cinco()], '4');
    apretar(&mut d, [Char('s')]);
    assert_eq!(
        nombres(&mut d),
        [
            "►▾ 5 Sensores",
            "Datos por defecto",
            "► Carga Memoria (DDR4 32 GB)",
            "Usada",
            "Disponible",
            "Temperatura",
            "DIMM #1",
            "Carga",
            "Memoria (Memoria virtual)",
        ]
    );

    // En la cifra también se distingue de la física.
    apretar(&mut d, [End, Enter]);
    assert_eq!(rotulo(&mut d), "Carga  Memoria (Memoria virtual)");
    assert!(texto(&mut d).contains("Máx 99.0"));
}

#[test]
fn la_eleccion_dura_al_cambiar_de_componente_y_al_salir() {
    let mut d = en_grande([cinco()], '1');
    apretar(&mut d, [Char('s'), End, Enter]);

    apretar(&mut d, [Tab]);
    assert_eq!(rotulo(&mut d), "Temperatura  Tctl/Tdie");
    apretar(&mut d, [BackTab]);
    assert_eq!(rotulo(&mut d), "Datos  VRAM usada");

    for salida in [&[Esc][..], &[Char('/'), Esc]] {
        apretar(&mut d, salida.iter().copied());
        apretar(&mut d, [Enter, Char('1')]);
        assert_eq!(rotulo(&mut d), "Datos  VRAM usada");
    }
}

#[test]
fn con_la_lista_abierta_cambiar_de_componente_la_cierra() {
    for tecla in [Tab, Char('2')] {
        let mut d = en_grande([cinco()], '1');
        apretar(&mut d, [Char('s'), tecla]);
        assert!(esta_cerrada(&mut d));
        assert_eq!(rotulo(&mut d), "Temperatura  Tctl/Tdie");
    }
    // Las flechas de costado son para cambiar solo con la lista cerrada.
    let mut d = en_grande([cinco()], '1');
    apretar(&mut d, [Char('s'), Left, Right, Right]);
    assert_eq!(elegido(&mut d), "Temperatura Núcleo");
}

/// Deja pasar una Instantánea más de las que ya se vieron.
fn avanzar(d: &mut Dashboard, segundos: u64) {
    let despues = std::time::Instant::now() + std::time::Duration::from_secs(segundos);
    d.avanzar(despues).unwrap();
}

/// Un dashboard que ya mostró la primera, con las otras por venir.
fn con_lo_que_viene(guion: Vec<Vec<Componente>>) -> Dashboard {
    let guion = guion.into_iter().map(|c| Ok(comun::instantanea(c)));
    let mut d = comun::dashboard(guion);
    avanzar(&mut d, 0);
    d
}

fn sin_consumo() -> Vec<Componente> {
    let mut componentes = cinco();
    let es_consumo = |s: &Sensor| s.tipo == TipoDeSensor::Consumo;
    componentes[2].sensores.retain(|s| !es_consumo(s));
    componentes
}

#[test]
fn si_el_elegido_desaparece_la_cifra_muestra_la_raya() {
    // Sin ese Sensor y, después, sin el Componente.
    let sin_gpu = cinco().into_iter().take(2).collect();
    let mut d = con_lo_que_viene(vec![cinco(), sin_consumo(), sin_gpu, cinco()]);
    apretar(&mut d, [Enter, Char('1'), Char('s')]);
    apretar(&mut d, [Down, Down, Down, Down, Enter]);
    assert_eq!(rotulo(&mut d), "Consumo  Total");

    for (segundo, motivo) in [(2, "—  sin Lectura"), (4, "—  Este Componente no está")] {
        avanzar(&mut d, segundo);
        assert_eq!(rotulo(&mut d), "Consumo  Total");
        let filas = texto(&mut d);
        assert!(filas.contains(motivo), "{filas}");
        assert!(filas.contains("0 vuelve a los datos por defecto"));
    }

    avanzar(&mut d, 6);
    assert_eq!(rotulo(&mut d), "Consumo  Total");
    assert!(!texto(&mut d).contains("—  "));
}

#[test]
fn la_seleccion_no_salta_con_un_refresco() {
    let mut con_uno_antes = cinco();
    let nuevo = sensor("Aparece antes", TipoDeSensor::Temperatura, Some(1.0));
    con_uno_antes[2].sensores.insert(0, nuevo);
    let mut d = con_lo_que_viene(vec![cinco(), con_uno_antes, sin_consumo(), vec![], cinco()]);
    apretar(&mut d, [Enter, Char('1'), Char('s')]);
    apretar(&mut d, [Down, Down, Down, Down]);
    assert_eq!(elegido(&mut d), "Total");

    avanzar(&mut d, 2);
    assert!(nombres(&mut d).contains(&"Aparece antes".into()));
    assert_eq!(elegido(&mut d), "Total");

    // Si el que se va es el elegido, pasa al de al lado.
    avanzar(&mut d, 4);
    assert_eq!(elegido(&mut d), "VRAM usada");

    // Sin ninguno, Enter no cambia nada.
    avanzar(&mut d, 6);
    assert_eq!(
        nombres(&mut d),
        ["►▾ 0 Sensores", "Este Componente no está"]
    );
    apretar(&mut d, [Down, Enter]);
    assert_eq!(rotulo(&mut d), "Temperatura  Núcleo");
    avanzar(&mut d, 8);
    assert!(!texto(&mut d).contains("0 vuelve"));
}

/// Una GPU con cien Sensores más.
fn con_cien() -> Vec<Componente> {
    let hilos = (1..=100).map(|i| {
        let nombre = format!("Motor {i}");
        sensor(&nombre, TipoDeSensor::Carga, Some(f64::from(i)))
    });
    let gpu = componente("Una GPU", hilos.collect(), vec![]);
    vec![de_clase(ClaseDeComponente::Gpu, gpu)]
}

#[test]
fn una_lista_larga_se_recorre_entera_y_el_elegido_siempre_se_ve() {
    let mut d = abrir([con_cien()]);
    apretar(&mut d, [Enter, Char('s')]);
    assert_eq!(elegido(&mut d), "Motor 1");
    for i in 2..=100 {
        apretar(&mut d, [Down]);
        assert_eq!(elegido(&mut d), format!("Motor {i}"));
    }
    apretar(&mut d, [Up]);
    assert_eq!(elegido(&mut d), "Motor 99");
    apretar(&mut d, [Home, PageDown]);
    let motor = elegido(&mut d);
    let numero: u32 = motor.trim_start_matches("Motor ").parse().unwrap();
    assert!((20..=40).contains(&numero), "{motor}");
    // La barra del costado dice que hay más.
    assert!(pantalla(&mut d, 150, 40).iter().any(|f| f.ends_with('█')));
}

#[test]
fn tapado_por_la_lista_el_ventilador_no_pide_redibujar() {
    let ahora = std::time::Instant::now();
    let segundo = std::time::Duration::from_millis(500);
    let mut d = con_lo_que_viene(vec![cinco()]);
    apretar(&mut d, [Enter, Char('1')]);
    for (tecla, anima) in [(None, true), (Some(Char('s')), false), (Some(Esc), true)] {
        apretar(&mut d, tecla);
        dibujar(&mut d, 150, 40);
        d.avanzar(ahora).unwrap();
        assert_eq!(d.espera(ahora) < segundo, anima, "{tecla:?}");
    }
}

#[test]
fn abierta_en_ningun_tamano_se_rompe() {
    let mut raro = cinco();
    raro[2].sensores[1].lectura = Some(-123_456_789.7);
    let casos: [(Vec<Componente>, KeyCode); 4] = [
        (raro, Char('1')),
        (cinco(), Char('4')),
        (con_cien(), Char('1')),
        (vec![disco("Disco A", 1.0)], Char('1')),
    ];
    for (componentes, tecla) in casos {
        // Con el Componente y después de que se fue.
        for guion in [vec![componentes.clone()], vec![componentes, vec![]]] {
            let mut d = abrir(guion);
            apretar(&mut d, [Char('1'), Enter, tecla, Char('s'), Down]);
            for ancho in [1, 3, 35, 36, 37, 45, 60, 71, 72, 73, 80, 119, 120, 150, 300] {
                for alto in [1, 2, 3, 6, 7, 8, 12, 17, 24, 33, 34, 40, 100] {
                    let filas = pantalla(&mut d, ancho, alto).join("\n");
                    if ancho >= 80 && alto >= 24 {
                        assert!(filas.contains("►▾"), "{ancho}x{alto}: {filas}");
                    }
                }
            }
        }
    }
}

#[test]
fn el_origen_solo_se_dice_si_distingue_a_dos_sensores() {
    let mut componentes = cinco();
    for i in 0..2 {
        let id = pcmonitor::fuente::Id::new(format!("copia/{i}"));
        let copia = sensor("D3D Copy", TipoDeSensor::Carga, Some(0.0));
        componentes[2].sensores.push(Sensor { id, ..copia });
    }
    let mut d = en_grande([componentes], '1');
    apretar(&mut d, [Char('s')]);
    let iguales = nombres(&mut d).into_iter().filter(|n| n == "D3D Copy");
    assert_eq!(iguales.count(), 2);
}

#[test]
fn en_120_columnas_el_ventilador_del_cpu_se_lee_entero() {
    let mut d = en_grande([cinco()], '2');
    apretar(&mut d, [Char('s')]);
    let filas = pantalla(&mut d, 120, 34).join("\n");
    assert!(
        filas.contains("Ventilador (Super I/O)  1000 RPM"),
        "{filas}"
    );
}

#[test]
fn elegir_lo_que_ya_estaba_en_la_cifra_no_la_cambia() {
    let mut componentes = cinco();
    // La cifra pasa a la Carga, y lo dice.
    componentes[2].sensores[0].lectura = None;
    let mut d = con_lo_que_viene(vec![componentes, cinco()]);
    apretar(&mut d, [Enter, Char('1')]);
    let antes = texto(&mut d);
    assert!(antes.contains("Falta la temperatura"), "{antes}");

    apretar(&mut d, [Char('s')]);
    assert_eq!(elegido(&mut d), "Carga Núcleo");
    apretar(&mut d, [Enter]);
    assert_eq!(texto(&mut d), antes);

    // Cuando vuelve la temperatura, vuelve a la cifra.
    avanzar(&mut d, 2);
    assert_eq!(rotulo(&mut d), "Temperatura  Núcleo");
}

#[test]
fn la_carga_elegida_no_se_anuncia_como_reemplazo_si_falta_la_temperatura() {
    let mut sin_temperatura = cinco();
    sin_temperatura[2].sensores[0].lectura = None;
    let mut d = con_lo_que_viene(vec![cinco(), sin_temperatura]);
    apretar(&mut d, [Enter, Char('1'), Char('s')]);
    while elegido(&mut d) != "Carga Núcleo" {
        apretar(&mut d, [Down]);
    }
    apretar(&mut d, [Enter]);
    avanzar(&mut d, 1);
    assert_eq!(rotulo(&mut d), "Carga  Núcleo");
    assert!(!texto(&mut d).contains("mientras tanto"));
}
