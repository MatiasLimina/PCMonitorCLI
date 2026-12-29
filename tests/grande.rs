//! Primer punto de prueba de la spec, para la vista En grande: Instantáneas y teclas
//! adentro, pantalla afuera.

mod comun;

use std::time::{Duration, Instant};

use comun::{
    NORMAL, abrir, apretar, con_muchos, cpu, dashboard, disco, instantanea, paneles, pantalla, pc,
    ram, recorrer,
};
use pcmonitor::dashboard::Dashboard;
use pcmonitor::fuente::{
    ClaseDeComponente, Componente, Instantanea, Limitacion, Sensor, TipoDeSensor,
};
use ratatui::crossterm::event::KeyCode::{self, BackTab, Char, Enter, Esc, Left, Right, Tab};

/// Una por clase: 1 GPU, 2 CPU, 3 placa, 4 RAM y 5 disco.
fn cinco() -> Vec<Componente> {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes.extend(ram(54.0));
    componentes.push(disco("Disco A", 31.0));
    componentes
}

/// El título del Componente en grande, o `None` si se ve otra vista.
fn en_grande(d: &mut Dashboard) -> Option<String> {
    let filas = pantalla(d, 150, 40);
    let titulos = paneles(d);
    filas[0].contains("►En grande").then(|| {
        assert_eq!(titulos.len(), 1, "{titulos:?}");
        titulos[0].clone()
    })
}

#[test]
fn enter_y_el_numero_repetido_agrandan_y_esc_vuelve() {
    let mut d = abrir([cinco()]);
    let tablero = pantalla(&mut d, 150, 40);

    apretar(&mut d, [Enter]);
    assert_eq!(en_grande(&mut d).unwrap(), "►2 AMD Ryzen 7 5700X");
    apretar(&mut d, [Esc]);
    assert_eq!(pantalla(&mut d, 150, 40), tablero);

    // La primera vez enfoca; la segunda agranda.
    apretar(&mut d, [Char('1')]);
    assert_eq!(en_grande(&mut d), None);
    apretar(&mut d, [Char('1')]);
    assert_eq!(en_grande(&mut d).unwrap(), "►1 NVIDIA GeForce GTX 1650");

    // Lo mismo si la primera lo trae.
    apretar(&mut d, [Esc, Char('5')]);
    assert_eq!(en_grande(&mut d), None);
    apretar(&mut d, [Char('5')]);
    assert_eq!(en_grande(&mut d).unwrap(), "►5 Disco A");
}

#[test]
fn sin_paneles_enter_no_agranda_nada() {
    let mut d = abrir([cinco()]);
    apretar(&mut d, [Char('d'), Char('d'), Enter]);
    assert_eq!(en_grande(&mut d), None);
}

#[test]
fn se_cambia_de_componente_sin_volver() {
    let mut d = abrir([cinco()]);
    apretar(&mut d, [Enter]);

    for (tecla, numero) in [
        (Right, "3"),
        (Tab, "4"),
        (Tab, "5"),
        (Tab, "1"),
        (Left, "5"),
        (BackTab, "4"),
        (Char('2'), "2"),
        (Char('9'), "2"),
    ] {
        apretar(&mut d, [tecla]);
        let titulo = en_grande(&mut d).unwrap();
        assert!(titulo.starts_with(&format!("►{numero} ")), "{titulo}");
    }

    // Al volver, el foco queda en el último, si tiene panel.
    apretar(&mut d, [Char('1'), Esc]);
    assert!(paneles(&mut d)[0].starts_with("►1 "));
    apretar(&mut d, [Enter, Char('4'), Esc]);
    assert!(paneles(&mut d)[0].starts_with("►1 "));
}

#[test]
fn tab_llega_a_los_que_no_tienen_tecla() {
    let mut d = abrir([con_muchos(12)]);
    apretar(&mut d, [Enter, Char('9'), Tab]);
    assert_eq!(en_grande(&mut d).unwrap(), "►10 Disco 10");
}

/// Los textos de la zona de la vista, sin los dibujos.
fn textos(d: &mut Dashboard) -> String {
    let filas = pantalla(d, 150, 40);
    let dentro = filas[2..33]
        .iter()
        .map(|fila| fila.trim_matches('┃').trim());
    dentro.collect::<Vec<_>>().join("\n")
}

#[test]
fn la_cifra_es_la_de_cada_clase() {
    let mut d = abrir([cinco()]);
    for (numero, rotulo, extremo) in [
        ('1', "Temperatura  Núcleo", "Máx 50.0"),
        ('2', "Temperatura  Tctl/Tdie", "Máx 50.0"),
        ('3', "Ventilador  CPU Fan", "Máx 1000"),
        ('4', "Carga  Memoria", "Máx 54.0"),
        ('5', "Temperatura  Compuesta", "Máx 31.0"),
    ] {
        apretar(&mut d, [Esc, Char(numero), Enter]);
        let textos = textos(&mut d);
        assert!(textos.contains(rotulo), "{textos}");
        assert!(textos.contains(extremo), "{textos}");
        assert_eq!(numero == '3', textos.contains("lo mide el Super I/O"));
    }
}

#[test]
fn la_cifra_es_gigante_y_dice_cuanto_cambio() {
    let mut antes = NORMAL;
    antes[0] = 47.5;
    let mut d = abrir([pc(NORMAL, antes), pc(NORMAL, NORMAL)]);
    apretar(&mut d, [Enter]);

    let filas = pantalla(&mut d, 150, 40);

    // Las once filas de "50.0".
    let alto = filas.iter().skip(5).take_while(|fila| fila.contains("███"));
    assert_eq!(alto.count(), 11, "{filas:#?}");
    assert!(filas[5].contains("°C"), "{}", filas[5]);
    assert!(filas[14].contains("subió"), "{}", filas[14]);
    assert!(filas[15].contains("↑ 2.5"), "{}", filas[15]);
}

/// Un disco solo, en grande, que ya pasó por esas temperaturas. `None` es que el disco
/// no tenía Lectura.
fn con_historia(temperaturas: impl IntoIterator<Item = Option<f64>>) -> Dashboard {
    let guion = temperaturas.into_iter().map(|temperatura| {
        let mut disco = disco("Disco A", 0.0);
        disco.sensores.truncate(1);
        disco.sensores[0].lectura = temperatura;
        vec![disco]
    });
    let mut d = abrir(guion);
    apretar(&mut d, [Char('1'), Char('1')]);
    d
}

/// Dónde está el dibujo de la línea, en columnas, y el renglón del tiempo.
struct Linea {
    /// Por columna, si tiene algún trazo.
    trazos: Vec<bool>,
    tiempo: String,
}

fn linea(d: &mut Dashboard) -> Linea {
    let filas = pantalla(d, 150, 40);
    // La cabecera también dice "Máx".
    let arriba = 1 + filas[1..].iter().position(|f| f.contains("Máx ")).unwrap();
    let abajo = filas.iter().rposition(|f| f.contains("ahora")).unwrap();
    let columna = |fila: &String, texto| fila[..fila.find(texto).unwrap()].chars().count();
    let fin = columna(&filas[arriba], "Máx ") - 1;
    assert!(filas[abajo - 1].contains("Mín "), "{filas:#?}");
    let filas_de_la_linea: Vec<Vec<char>> = filas[arriba..abajo]
        .iter()
        .map(|f| f.chars().collect())
        .collect();
    let con_trazo = |x: usize| {
        let mut columna = filas_de_la_linea.iter().map(|f| f[x]);
        columna.any(|c| "█▀▄".contains(c))
    };
    Linea {
        trazos: (5..fin).map(con_trazo).collect(),
        // A la derecha pueden estar los instrumentos.
        tiempo: filas[abajo]
            .split(['┃', '┣'])
            .nth(1)
            .unwrap()
            .trim()
            .to_string(),
    }
}

impl Linea {
    /// Los tramos seguidos con y sin trazo, de izquierda a derecha.
    fn tramos(&self) -> Vec<(bool, usize)> {
        let tramos = self.trazos.chunk_by(|a, b| a == b);
        tramos.map(|tramo| (tramo[0], tramo.len())).collect()
    }
}

#[test]
fn la_linea_muestra_las_ultimas_sesenta_lecturas() {
    let mut d = con_historia((0..70).map(|i| Some(30.0 + f64::from(i % 7))));
    let linea = linea(&mut d);

    assert!(linea.trazos.iter().all(|trazo| *trazo));
    assert!(linea.tiempo.starts_with("−59 s "), "{}", linea.tiempo);
    assert!(linea.tiempo.ends_with(" ahora"), "{}", linea.tiempo);
}

#[test]
fn va_de_izquierda_a_derecha_entre_el_min_y_el_max() {
    // Sube sin parar: empieza abajo a la izquierda y termina arriba a la derecha.
    let mut d = con_historia((0..60).map(|i| Some(f64::from(i))));
    let filas = pantalla(&mut d, 150, 40);
    let arriba = filas.iter().position(|f| f.contains("Máx 59.0")).unwrap();
    let abajo = filas.iter().position(|f| f.contains("Mín 0.0")).unwrap();
    let trazo = |fila: usize, x: usize| "█▀▄".contains(filas[fila].chars().nth(x).unwrap());

    assert!(trazo(abajo, 5) && !trazo(arriba, 5), "{filas:#?}");
    let fin = filas[arriba].split("Máx").next().unwrap().chars().count() - 2;
    assert!(trazo(arriba, fin) && !trazo(abajo, fin), "{filas:#?}");
}

#[test]
fn con_menos_de_sesenta_ocupa_solo_lo_que_hay_y_dice_el_tiempo_real() {
    let mut d = con_historia((0..13).map(|i| Some(30.0 + f64::from(i))));
    let linea = linea(&mut d);

    // Doce de los 59 segundos, contra la derecha.
    let [(false, vacias), (true, llenas)] = linea.tramos()[..] else {
        panic!("{:?}", linea.tramos());
    };
    let parte = llenas as f64 / (vacias + llenas) as f64;
    assert!((0.18..0.24).contains(&parte), "{parte}");
    assert!(linea.tiempo.starts_with("−12 s "), "{}", linea.tiempo);
}

#[test]
fn si_la_fuente_se_atrasa_el_tiempo_es_el_que_paso() {
    let mut d = dashboard((0..3).map(|_| Ok(instantanea(vec![disco("Disco A", 30.0)]))));
    let inicio = Instant::now();
    for segundo in [0, 4, 10] {
        d.avanzar(inicio + Duration::from_secs(segundo)).unwrap();
    }
    apretar(&mut d, [Char('1'), Char('1')]);

    assert_eq!(linea(&mut d).tiempo, "−10 s ahora");
}

#[test]
fn se_corta_donde_falto_la_lectura() {
    let lectura = |i| (!(20..30).contains(&i)).then_some(30.0 + f64::from(i % 5));
    let mut d = con_historia((0..60).map(lectura));

    let tramos = linea(&mut d).tramos();
    let formas: Vec<_> = tramos.iter().map(|(trazo, _)| *trazo).collect();
    assert_eq!(formas, [true, false, true], "{tramos:?}");
    // Once de los 59 segundos entre las dos Lecturas que la rodean.
    assert!((22..=26).contains(&tramos[1].1), "{tramos:?}");
}

#[test]
fn una_lectura_suelta_entre_dos_ausentes_se_ve() {
    let mut d = con_historia([Some(30.0), None, Some(35.0), None, Some(30.0)]);
    let formas: Vec<_> = linea(&mut d).tramos().iter().map(|t| t.0).collect();
    assert_eq!(formas, [false, true, false, true, false, true]);
}

#[test]
fn los_instantes_en_que_el_sensor_no_estuvo_cuentan_como_ausentes() {
    let guion = (0..60).map(|i| match i {
        20..30 => vec![],
        _ => vec![disco("Disco A", 30.0 + f64::from(i % 5))],
    });
    let mut d = abrir(guion);
    apretar(&mut d, [Char('1'), Char('1')]);
    let linea = linea(&mut d);

    let formas: Vec<_> = linea.tramos().iter().map(|t| t.0).collect();
    assert_eq!(formas, [true, false, true]);
    assert!(linea.tiempo.starts_with("−59 s "), "{}", linea.tiempo);
}

#[test]
fn sin_lectura_ahora_lo_dice_y_la_linea_queda_cortada() {
    let mut d = con_historia([Some(30.0), Some(31.0), Some(32.0), None, None]);

    assert!(textos(&mut d).contains("—  sin Lectura"));
    let formas: Vec<_> = linea(&mut d).tramos().iter().map(|t| t.0).collect();
    assert_eq!(formas, [false, true, false]);
}

#[test]
fn si_la_linea_no_entra_queda_la_regla_con_min_y_max() {
    let guion = [30.0, 40.0, 35.0].map(|t| Instantanea {
        componentes: vec![disco("Disco A", t)],
        limitaciones: vec![larga(13)],
    });
    let mut d = recorrer(guion.into());
    apretar(&mut d, [Char('1'), Char('1')]);

    let filas = pantalla(&mut d, 80, 24).join("\n");

    assert!(!filas.contains("ahora"), "{filas}");
    assert!(filas.contains("Mín 30.0 ├"), "{filas}");
    assert!(filas.contains("┤ Máx 40.0"), "{filas}");
}

#[test]
fn r_reinicia_min_max_e_historial() {
    let mut d = con_historia([Some(10.0), Some(90.0), Some(35.0)]);
    assert!(linea(&mut d).tiempo.starts_with("−2 s"));

    apretar(&mut d, [Char('r')]);

    assert_eq!(linea(&mut d).tiempo, "ahora");
    let textos = textos(&mut d);
    assert!(textos.contains("Máx 35.0"), "{textos}");
    assert!(textos.contains("Mín 35.0"), "{textos}");
}

#[test]
fn las_tarjetas_siguen_a_la_vista_y_dicen_donde_esta_cada_una() {
    let mut d = abrir([cinco()]);
    apretar(&mut d, [Enter]);

    let filas = pantalla(&mut d, 150, 40);

    assert!(filas[35].contains("►2  Ryzen 7 5700X"), "{}", filas[35]);
    assert!(filas[36].contains("1000 RPM"), "{}", filas[36]);
    let estados: Vec<_> = filas[37].split("  ").map(str::trim).collect();
    let estados: Vec<_> = estados.into_iter().filter(|e| !e.is_empty()).collect();
    assert_eq!(
        estados,
        [
            "espera en el tablero",
            "en grande",
            "fuera del tablero",
            "fuera del tablero",
            "fuera del tablero"
        ]
    );
}

#[test]
fn sin_temperatura_del_cpu_la_cifra_pasa_a_la_carga_y_dice_por_que() {
    let mut componentes = Vec::from(cpu(NORMAL));
    for componente in &mut componentes {
        componente.subcomponentes.clear();
        let es_carga = |s: &Sensor| s.tipo == TipoDeSensor::Carga;
        componente.sensores.retain(es_carga);
    }
    let mut d = recorrer(vec![Instantanea {
        componentes,
        limitaciones: vec![Limitacion::driver_no_instalado()],
    }]);
    apretar(&mut d, [Enter]);

    let filas = pantalla(&mut d, 150, 40).join("\n");

    assert!(filas.contains("Carga  Total"), "{filas}");
    let aviso = "Falta la temperatura (falta PawnIO): mientras tanto, la cifra muestra la carga";
    assert!(filas.contains(aviso), "{filas}");
}

#[test]
fn un_componente_que_desaparece_lo_dice_y_su_linea_queda_cortada() {
    let mut d = abrir([cinco(), cinco(), pc(NORMAL, NORMAL)]);
    apretar(&mut d, [Enter, Char('5')]);

    let textos = textos(&mut d);
    assert!(textos.contains("Temperatura  Compuesta"), "{textos}");
    assert!(textos.contains("—  Este Componente no está"), "{textos}");
    let formas: Vec<_> = linea(&mut d).tramos().iter().map(|t| t.0).collect();
    assert_eq!(formas, [false, true, false]);
}

/// Los cinco Componentes, con el disco sin Lectura o sin el Sensor de temperatura.
fn con_el_disco_sin_temperatura(existe: bool) -> Vec<Componente> {
    let mut componentes = cinco();
    let disco = componentes.last_mut().unwrap();
    disco.sensores[0].lectura = None;
    if !existe {
        disco.sensores.remove(0);
    }
    componentes
}

#[test]
fn si_el_disco_pierde_la_temperatura_no_muestra_otro_dato() {
    for existe in [true, false] {
        let mut d = abrir([cinco(), con_el_disco_sin_temperatura(existe)]);
        apretar(&mut d, [Enter, Char('5')]);

        let textos = textos(&mut d);
        assert!(textos.contains("Temperatura  Compuesta"), "{textos}");
        assert!(textos.contains("—  sin Lectura"), "{textos}");
        assert!(textos.contains("Máx 31.0"), "{textos}");
    }
}

#[test]
fn si_esta_pc_no_tiene_ese_dato_la_cifra_es_el_siguiente() {
    let mut d = abrir([con_el_disco_sin_temperatura(false)]);
    apretar(&mut d, [Enter, Char('5')]);

    let textos = textos(&mut d);
    assert!(textos.contains("Throughput  Leído"), "{textos}");
    assert!(
        textos.contains("Falta la temperatura (sin Lectura)"),
        "{textos}"
    );
}

/// Una Limitación que ocupa esos renglones en 80 columnas.
fn larga(renglones: usize) -> Limitacion {
    Limitacion {
        codigo: "larga".into(),
        texto: format!("{} ", "palabra".repeat(7)).repeat(renglones),
    }
}

#[test]
fn con_poco_alto_min_y_max_se_leen_igual() {
    for renglones in 8..=15 {
        for ultima in [Some(40.0), None] {
            let guion = [Some(30.0), Some(40.0), ultima].map(|lectura| {
                let mut componente = disco("Disco A", 0.0);
                componente.sensores[0].lectura = lectura;
                Instantanea {
                    componentes: vec![componente],
                    limitaciones: vec![larga(renglones)],
                }
            });
            let mut d = recorrer(guion.into());
            apretar(&mut d, [Char('1'), Char('1')]);
            let filas = pantalla(&mut d, 80, 24).join("\n");
            assert!(filas.contains("Mín 30.0"), "{renglones}: {filas}");
            assert!(filas.contains("Máx 40.0"), "{renglones}: {filas}");
        }
    }
}

#[test]
fn en_ningun_tamano_se_rompe() {
    let mut negativo = cinco();
    for componente in &mut negativo {
        if componente.clase == ClaseDeComponente::Disco {
            componente.sensores[0].lectura = Some(-123456.7);
        }
    }
    let casos: [(Vec<Vec<Componente>>, KeyCode); 4] = [
        (vec![cinco(); 70], Char('2')),
        (vec![cinco(), negativo], Char('5')),
        (vec![cinco(), vec![]], Char('5')),
        (vec![con_muchos(120)], Left),
    ];
    for (guion, tecla) in casos {
        let mut d = abrir(guion);
        apretar(&mut d, [Enter, tecla]);
        for ancho in [1, 3, 35, 36, 37, 45, 60, 80, 119, 120, 121, 150, 300] {
            for alto in [1, 2, 3, 6, 7, 8, 9, 10, 12, 17, 24, 33, 34, 35, 40, 100] {
                pantalla(&mut d, ancho, alto);
            }
        }
    }
}
