//! Primer punto de prueba de la spec, para las tarjetas del pie: Instantáneas y teclas
//! adentro, pantalla afuera.

mod comun;

use comun::{
    NORMAL, abrir, apretar, componente, cpu, dibujar, disco, gpu, pantalla, pc, ram, recorrer,
    sensor,
};
use pcmonitor::dashboard::Dashboard;
use pcmonitor::fuente::{Componente, Id, Instantanea, Limitacion, Papel, TipoDeSensor};
use ratatui::crossterm::event::KeyCode::{self, Char, Tab};
use ratatui::style::Color;

/// Las dos filas de texto de las tarjetas chicas: número y nombre, y Lectura.
fn chicas(d: &mut Dashboard, ancho: u16) -> [String; 2] {
    let filas = pantalla(d, ancho, 40);
    assert!(filas[35].contains("▗▄"), "no son chicas: {filas:#?}");
    [filas[36].clone(), filas[37].clone()]
}

/// Los textos de una fila, separados por dos espacios o más.
fn textos(fila: &str) -> Vec<&str> {
    let textos = fila.split("  ").map(str::trim);
    textos.filter(|texto| !texto.is_empty()).collect()
}

/// Los títulos de los paneles, en orden, con `►` en el enfocado.
fn paneles(d: &mut Dashboard) -> Vec<String> {
    let filas = pantalla(d, 150, 40);
    let vigas = filas[1..34].iter().filter(|fila| fila.contains('━'));
    let pedazos = vigas.flat_map(|fila| fila.split(['━', '┏', '┳', '┓', '┣', '┻', '┫', '┃', '╋']));
    pedazos
        .map(str::trim)
        .filter(|texto| {
            texto
                .trim_start_matches('►')
                .starts_with(|c: char| c.is_ascii_digit())
        })
        .map(String::from)
        .collect()
}

fn otra_gpu() -> Componente {
    let mut otra = gpu([71.5, 0.0, 0.0, 0.0, 0.0]);
    otra.id = Id::new("otra-gpu");
    otra.nombre = "Intel Arc A380".into();
    for (i, sensor) in otra.sensores.iter_mut().enumerate() {
        sensor.id = Id::new(format!("otra-gpu/{i}"));
    }
    otra
}

/// Dos GPU, dos discos y una red, en el orden mezclado de la Fuente.
fn pc_con_de_todo() -> Vec<Componente> {
    let red = vec![sensor("Uso", TipoDeSensor::Carga, Some(77.0))];
    let mut componentes = vec![disco("Disco A", 31.0), componente("Red", red, vec![])];
    componentes.extend(ram(54.0));
    componentes.extend(pc(NORMAL, NORMAL));
    componentes.push(otra_gpu());
    componentes.push(disco("Disco B", 45.0));
    componentes
}

/// Los números que faltan hasta `total` son discos: "Disco 4", "Disco 5"...
fn con_muchos(total: usize) -> Vec<Componente> {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes.extend((4..=total).map(|n| disco(&format!("Disco {n}"), n as f64)));
    componentes
}

#[test]
fn hay_una_por_componente_en_orden_y_una_sola_para_la_ram() {
    let mut d = abrir([pc_con_de_todo()]);

    let [nombres, lecturas] = chicas(&mut d, 150);

    // Sin la red. La placa muestra el ventilador del CPU, y la RAM, la memoria física.
    assert_eq!(
        textos(&nombres).join(" "),
        "1 GTX 1650 2 Intel Arc A380 ►3 Ryzen 7 5700X 4 madre B550 5 DDR4 32 GB 6 Disco A 7 Disco B"
    );
    assert_eq!(
        textos(&lecturas),
        [
            "50.0 °C", "71.5 °C", "50.0 °C", "1000 RPM", "54.0 %", "31.0 °C", "45.0 °C"
        ]
    );
}

#[test]
fn las_grandes_dan_el_lugar_de_la_clase_al_nombre_si_son_angostas() {
    let mut d = abrir([cpu(NORMAL).into()]);

    assert!(pantalla(&mut d, 150, 40)[35].contains("Ryzen 7 5700X    CPU"));
    let filas = pantalla(&mut d, 120, 34);
    assert!(filas[29].contains("Ryzen 7 5700X"), "{}", filas[29]);
    assert!(!filas[29].contains("CPU"), "{}", filas[29]);

    // Un nombre que ocupa justo todo el lugar.
    let mut d = abrir([vec![disco("Marca GTX 1660 SUPER", 30.0)]]);
    let filas = pantalla(&mut d, 120, 34);
    assert!(filas[29].contains("GTX 1660 SUPER"), "{}", filas[29]);
}

#[test]
fn si_la_ram_no_informa_la_memoria_fisica_no_muestra_otra() {
    let [virtual_, _, modulo] = ram(54.0);
    let mut d = abrir([vec![virtual_, modulo]]);

    let filas = pantalla(&mut d, 150, 40);

    assert_eq!(textos(&filas[36]), ["— sin Lectura"]);
}

#[test]
fn un_disco_que_se_va_y_vuelve_conserva_su_numero() {
    let sin_disco = |nombre: &str| {
        let mut componentes = pc_con_de_todo();
        componentes.retain(|c| c.nombre != nombre);
        componentes
    };
    let mut con_uno_nuevo = sin_disco("Disco A");
    con_uno_nuevo.insert(0, disco("Disco C", 20.0));

    let mut d = abrir([pc_con_de_todo(), sin_disco("Disco A")]);
    let [nombres, lecturas] = chicas(&mut d, 150);
    assert_eq!(textos(&nombres)[10..], ["6", "Disco A", "7", "Disco B"]);
    assert_eq!(textos(&lecturas)[5..], ["— no está", "45.0 °C ="]);

    // El nuevo toma el número que sigue, no el del ausente.
    let mut d = abrir([pc_con_de_todo(), con_uno_nuevo.clone()]);
    apretar(&mut d, [Char('6')]);
    assert_eq!(paneles(&mut d).last().unwrap(), "►6 Disco A");
    apretar(&mut d, [Char('8')]);
    assert_eq!(paneles(&mut d).last().unwrap(), "►8 Disco C");

    let mut d = abrir([pc_con_de_todo(), con_uno_nuevo, pc_con_de_todo()]);
    apretar(&mut d, [Char('6')]);
    assert_eq!(paneles(&mut d).last().unwrap(), "►6 Disco A");
    assert!(pantalla(&mut d, 150, 40).join("\n").contains("Mín 31.0"));
}

#[test]
fn el_numero_trae_el_componente_o_lo_enfoca_si_ya_esta() {
    let mut d = abrir([pc_con_de_todo()]);
    let (gpu, cpu) = ("1 NVIDIA GeForce GTX 1650", "3 AMD Ryzen 7 5700X");
    assert_eq!(paneles(&mut d), [gpu, &format!("►{cpu}")]);

    apretar(&mut d, [Char('1')]);
    assert_eq!(paneles(&mut d), [&format!("►{gpu}"), cpu]);

    // Dos discos a la vez.
    apretar(&mut d, [Char('7'), Char('6')]);
    assert_eq!(paneles(&mut d), [gpu, cpu, "7 Disco B", "►6 Disco A"]);

    // No hay tarjeta 8, y repetir el número no lo trae de nuevo.
    apretar(&mut d, [Char('8'), Char('0'), Char('6')]);
    assert_eq!(paneles(&mut d), [gpu, cpu, "7 Disco B", "►6 Disco A"]);
    apretar(&mut d, [Tab]);
    assert_eq!(paneles(&mut d)[0], format!("►{gpu}"));
}

#[test]
fn cada_clase_trae_sus_datos_principales() {
    let mut d = abrir([pc_con_de_todo()]);
    apretar(&mut d, [Char('4'), Char('5'), Char('6')]);

    let filas = pantalla(&mut d, 150, 40).join("\n");

    for texto in [
        "┃  CPU Fan  ",
        "Control del CPU  ",
        "┃  Carga Memoria  ",
        "Usada         17.3 GB",
        "Disponible    14.7 GB",
        "┃  Temperatura Compuesta  ",
        "Leído     142.5 MB/s",
        "Escrito    36.2 MB/s",
    ] {
        assert!(filas.contains(texto), "falta {texto:?}: {filas}");
    }
}

#[test]
fn sin_el_ventilador_del_cpu_la_placa_dice_lo_que_falta() {
    let mut componentes = cpu(NORMAL);
    let temperatura = comun::principal(
        "placa",
        "VRM",
        TipoDeSensor::Temperatura,
        Papel::Temperatura,
        48.0,
    );
    componentes[0].subcomponentes[0].sensores = vec![temperatura];
    let mut d = abrir([componentes.into()]);
    apretar(&mut d, [Char('2')]);

    let filas = pantalla(&mut d, 150, 40).join("\n");

    assert!(
        filas.contains("Temperatura VRM, falta el ventilador del CPU"),
        "{filas}"
    );
}

#[test]
fn con_mas_de_las_que_entran_se_ve_siempre_la_enfocada_y_cuantas_quedan() {
    let mut d = abrir([con_muchos(12)]);

    // A 150 columnas entran seis.
    let visibles = |d: &mut Dashboard, ancho| {
        let [nombres, lecturas] = chicas(d, ancho);
        assert!(lecturas.contains("más"), "{lecturas}");
        let numeros = textos(&nombres).into_iter();
        let numeros = numeros.filter(|t| !t.contains(char::is_alphabetic));
        numeros.collect::<Vec<_>>().join(" ")
    };
    assert_eq!(visibles(&mut d, 150), "1 ►2 3 4 5 6 6 →");

    apretar(&mut d, [Char('9')]);
    assert_eq!(visibles(&mut d, 150), "← 6 7 8 ►9 10 11 12");
    // La última tanda se completa hacia atrás.
    apretar(&mut d, [Char('4')]);
    assert_eq!(visibles(&mut d, 120), "1 2 3 ►4 5 7 →");
    apretar(&mut d, [Char('9')]);
    assert_eq!(visibles(&mut d, 120), "← 5 6 7 8 ►9 10 2 →");
}

#[test]
fn desde_la_decima_no_hay_tecla() {
    let mut d = abrir([con_muchos(12)]);

    let filas = pantalla(&mut d, 150, 40);
    assert!(filas[39].starts_with("  1-9  traer"), "{}", filas[39]);
    let ayuda = "3, 4, 5, 6, 7, 8 o 9 trae un Componente";
    assert!(filas.join("\n").contains(ayuda), "{filas:#?}");
}

#[test]
fn el_que_no_entra_no_se_suma_y_lo_avisa() {
    let mut d = abrir([con_muchos(9)]);
    // En 120x34 entran cuatro filas: la primera es la GPU y el CPU.
    pantalla(&mut d, 120, 34);
    apretar(&mut d, ('3'..='9').map(Char));
    let filas = pantalla(&mut d, 120, 34);
    assert!(filas[1].contains("1 NVIDIA"), "{filas:#?}");
    for n in 4..=9 {
        assert!(filas[1..28].join("\n").contains(&format!("{n} Disco {n}")));
    }

    // En 80x24 no entran tantas. Al volver a agrandar, está todo como antes.
    assert!(pantalla(&mut d, 80, 20)[1].contains("Falta lugar"));
    assert_eq!(pantalla(&mut d, 120, 34), filas);

    let mut d = abrir([con_muchos(9)]);
    pantalla(&mut d, 80, 16);
    apretar(&mut d, [Char('4'), Char('5'), Char('6'), Char('7')]);
    let filas = pantalla(&mut d, 80, 16);
    let aviso = "No entra otro panel: agrandá la ventana";
    assert!(filas[0].contains(aviso), "{}", filas[0]);
    let paneles = filas[1..].join("\n");
    assert!(paneles.contains("►6 Disco 6"), "{paneles}");
    assert!(!paneles.contains("7 Disco 7"), "{paneles}");

    apretar(&mut d, [Tab]);
    assert!(!pantalla(&mut d, 80, 16)[0].contains(aviso));
}

/// Cada panel muestra todos sus datos aunque haya varias filas.
#[test]
fn con_varias_filas_ningun_panel_queda_cortado() {
    let mut d = abrir([con_muchos(9)]);
    pantalla(&mut d, 120, 34);
    apretar(&mut d, ('3'..='9').map(Char));

    let filas = pantalla(&mut d, 120, 34).join("\n");

    assert_eq!(filas.matches("Escrito").count(), 6, "{filas}");
    assert!(filas.contains("VRAM usada") && filas.contains("Reloj Núcleo #1"));
}

#[test]
fn el_motivo_de_una_lectura_ausente_depende_del_componente() {
    let sin_lecturas = || {
        let mut componentes = pc_con_de_todo();
        for componente in &mut componentes {
            componente.sensores.clear();
            componente.subcomponentes.clear();
        }
        componentes
    };
    let con = |limitacion| {
        let mut d = recorrer(vec![Instantanea {
            componentes: sin_lecturas(),
            limitaciones: vec![limitacion],
        }]);
        let [_, lecturas] = chicas(&mut d, 150);
        textos(&lecturas)
            .into_iter()
            .map(|texto| texto.trim_start_matches("— ").to_string())
            .collect::<Vec<_>>()
    };

    let (nada, permisos, falta) = ("sin Lectura", "sin permisos", "falta PawnIO");
    // GPU, GPU, CPU, placa, RAM y dos discos.
    assert_eq!(
        con(Limitacion::sin_admin()),
        [nada, nada, permisos, permisos, nada, permisos, permisos]
    );
    assert_eq!(
        con(Limitacion::driver_no_instalado()),
        [nada, nada, falta, falta, nada, nada, nada]
    );
}

#[test]
fn solo_la_carga_reemplaza_a_la_lectura_principal_y_lo_dice() {
    let mut componentes = pc_con_de_todo();
    for componente in &mut componentes {
        let sensores = &mut componente.sensores;
        sensores.retain(|s| s.papel != Some(Papel::Temperatura));
    }
    let mut d = recorrer(vec![Instantanea {
        componentes,
        limitaciones: vec![Limitacion::sin_admin()],
    }]);

    let [_, lecturas] = chicas(&mut d, 150);

    // Al disco le queda la velocidad de lectura, que no dice si se calienta.
    let (carga, falta) = ("Carga 20.0 %", "— sin permisos");
    assert_eq!(
        textos(&lecturas),
        [
            carga,
            "Carga 0.0 %",
            carga,
            "1000 RPM",
            "54.0 %",
            falta,
            falta
        ]
    );
}

#[test]
fn el_motivo_entra_aunque_los_numeros_tengan_dos_cifras() {
    let mut componentes = con_muchos(12);
    componentes[0].subcomponentes.clear();
    let mut d = recorrer(vec![Instantanea {
        componentes,
        limitaciones: vec![Limitacion::driver_no_instalado()],
    }]);

    let [_, lecturas] = chicas(&mut d, 120);

    assert!(lecturas.contains("— falta PawnIO"), "{lecturas}");
}

#[test]
fn sin_el_cpu_no_queda_su_ventilador_como_si_estuviera() {
    let mut sin_cpu = pc(NORMAL, NORMAL);
    sin_cpu.remove(1);
    let mut d = abrir([pc(NORMAL, NORMAL), sin_cpu]);

    let filas = pantalla(&mut d, 150, 40);

    assert!(
        filas[2..20]
            .iter()
            .all(|fila| !fila.contains("Super I/O)    1000"))
    );
    assert_eq!(textos(&filas[36])[2], "— no está", "{filas:#?}");
}

#[test]
fn la_enfocada_se_nota_con_y_sin_color() {
    let (apoyo, grafito) = (Color::from_u32(0x5ebdc0), Color::from_u32(0x080c0e));
    let mut d = abrir([pc_con_de_todo()]);
    apretar(&mut d, [Char('1')]);

    let buffer = dibujar(&mut d, 150, 40);

    let celdas = (0..150).map(|x| &buffer[(x, 36)]);
    let marcas: Vec<_> = celdas.filter(|c| c.symbol() == "►").collect();
    assert_eq!(marcas.len(), 1);
    assert_eq!((marcas[0].fg, marcas[0].bg), (grafito, apoyo));
}

#[test]
fn en_ningun_tamano_se_rompe() {
    let casos: [(Vec<Componente>, &[KeyCode]); 4] = [
        (vec![], &[Char('1')]),
        (vec![disco("Disco", 30.0)], &[Char('1')]),
        (pc_con_de_todo(), &[Char('4'), Char('5'), Char('7')]),
        (con_muchos(120), &[Char('5'), Char('9')]),
    ];
    for (componentes, teclas) in casos {
        let mut d = abrir([componentes]);
        apretar(&mut d, teclas.iter().copied());
        for ancho in [1, 3, 36, 60, 80, 119, 120, 121, 150, 300] {
            for alto in [1, 2, 3, 7, 12, 24, 33, 34, 35, 40, 100] {
                pantalla(&mut d, ancho, alto);
            }
        }
    }
}
