//! Primer punto de prueba de la spec, para los instrumentos de la vista En grande:
//! Instantáneas y teclas adentro, pantalla afuera.

mod comun;

use std::time::{Duration, Instant};

use comun::{
    NORMAL, abrir, apretar, con_muchos, cpu, dashboard, dibujar, disco, gpu, instantanea, pantalla,
    pc, principal, ram, recorrer,
};
use pcmonitor::dashboard::Dashboard;
use pcmonitor::fuente::{
    ClaseDeComponente, Componente, Instantanea, Limitacion, Papel, Sensor, TipoDeSensor,
};
use ratatui::crossterm::event::KeyCode::{Char, Enter, Esc};

/// Una por clase: 1 GPU, 2 CPU, 3 placa, 4 RAM y 5 disco.
fn cinco() -> Vec<Componente> {
    let mut componentes = pc(NORMAL, NORMAL);
    con_gabinete(&mut componentes);
    componentes.extend(ram(54.0));
    componentes.push(disco("Disco A", 31.0));
    componentes
}

fn de_la_placa(nombre: &str, tipo: TipoDeSensor, papel: Papel, lectura: Option<f64>) -> Sensor {
    Sensor {
        lectura,
        ..principal("placa", nombre, tipo, papel, 0.0)
    }
}

/// Suma a la placa dos ventiladores, el control del que va en el CPU y dos temperaturas.
fn con_gabinete(componentes: &mut [Componente]) {
    use TipoDeSensor::*;
    let placa = componentes
        .iter_mut()
        .find(|c| c.clase == ClaseDeComponente::PlacaMadre)
        .unwrap();
    placa.subcomponentes[0].sensores.extend([
        de_la_placa(
            "CPU Fan",
            ControlDeVentilador,
            Papel::ControlDeVentiladorDeCpu,
            Some(52.0),
        ),
        de_la_placa("System Fan #1", Ventilador, Papel::Ventilador, None),
        de_la_placa("System Fan #2", Ventilador, Papel::Ventilador, Some(870.0)),
        de_la_placa("System Fan #3", Ventilador, Papel::Ventilador, Some(0.0)),
        de_la_placa("VRM", Temperatura, Papel::Temperatura, Some(48.5)),
        de_la_placa("Chipset", Temperatura, Papel::Temperatura, Some(51.2)),
    ]);
}

/// Lo que hay a la derecha de la cifra, por instrumento: el título y sus filas. Solo se
/// parte la pantalla si hay instrumentos.
fn instrumentos(d: &mut Dashboard, ancho: u16, alto: u16) -> Vec<(String, Vec<String>)> {
    let filas = pantalla(d, ancho, alto);
    let mut hallados: Vec<(String, Vec<String>)> = Vec::new();
    let cabecera = filas.iter().position(|f| f.starts_with('┏')).unwrap();
    let Some(columna) = filas[cabecera].chars().position(|c| c == '┳') else {
        return hallados;
    };
    for fila in &filas[cabecera..] {
        let derecha: String = fila.chars().skip(columna).collect();
        match derecha.chars().next() {
            Some('┳' | '┣') => {
                let titulo = derecha.trim_matches(['┳', '┣', '━', '┓', '┫', ' ']);
                hallados.push((titulo.into(), vec![]));
            }
            Some('┃') => {
                let dentro = derecha.trim_matches('┃').trim().to_string();
                hallados.last_mut().unwrap().1.push(dentro);
            }
            _ => break,
        }
    }
    // El renglón de la lista de Sensores no lleva título.
    hallados.retain(|(titulo, _)| !titulo.is_empty());
    hallados
}

fn titulos(d: &mut Dashboard) -> Vec<String> {
    let hallados = instrumentos(d, 150, 40);
    hallados.into_iter().map(|(titulo, _)| titulo).collect()
}

/// Los textos del instrumento con ese título.
fn dentro_de(d: &mut Dashboard, titulo: &str) -> String {
    let hallados = instrumentos(d, 150, 40);
    let titulos: Vec<_> = hallados.iter().map(|(t, _)| t.clone()).collect();
    let hallado = hallados.into_iter().find(|(t, _)| t == titulo);
    let (_, filas) = hallado.unwrap_or_else(|| panic!("no está {titulo:?}: {titulos:?}"));
    filas.join("\n")
}

fn en_grande(guion: impl IntoIterator<Item = Vec<Componente>>, numero: char) -> Dashboard {
    let mut d = abrir(guion);
    apretar(&mut d, [Enter, Char(numero)]);
    d
}

/// Como si esta PC no tuviera ese dato en ningún Componente.
fn sin_papel(mut componentes: Vec<Componente>, papel: Papel) -> Vec<Componente> {
    fn sacar(componente: &mut Componente, papel: Papel) {
        componente.sensores.retain(|s| s.papel != Some(papel));
        for subcomponente in &mut componente.subcomponentes {
            sacar(subcomponente, papel);
        }
    }
    for componente in &mut componentes {
        sacar(componente, papel);
    }
    componentes
}

#[test]
fn cada_clase_tiene_los_instrumentos_de_la_spec() {
    let mut d = abrir([cinco()]);
    apretar(&mut d, [Enter]);
    for (numero, esperados) in [
        ('1', &["Ventilador #1", "Carga Núcleo"][..]),
        ('2', &["CPU Fan, lo mide el Super I/O", "Carga Total"]),
        ('3', &["Ventiladores", "Temperaturas"]),
        ('4', &["Memoria ocupada y libre"]),
        ('5', &["Leído", "Escrito"]),
    ] {
        apretar(&mut d, [Char(numero)]);
        assert_eq!(titulos(&mut d), esperados, "{numero}");
    }
}

#[test]
fn el_ventilador_dice_sus_rpm_su_control_y_sus_extremos() {
    let mut antes = NORMAL;
    antes[2] = 1620.0;
    let mut guion = [pc(NORMAL, antes), cinco()];
    con_gabinete(&mut guion[0]);
    let mut d = en_grande(guion, '2');

    let dentro = dentro_de(&mut d, "CPU Fan, lo mide el Super I/O");

    for texto in ["RPM  ↓ 620", "Control 52 %", "Mín 1000", "Máx 1620"] {
        assert!(dentro.contains(texto), "falta {texto}: {dentro}");
    }
    // La cifra chica de "1000", al lado de las aspas.
    assert!(dentro.contains("▀█   █▀▀█ █▀▀█ █▀▀█"), "{dentro}");
}

/// Si están los colores de las aspas, que no comparte ningún otro dibujo de ese lugar.
fn hay_aspas(d: &mut Dashboard) -> bool {
    let pantalla = dibujar(d, 150, 40);
    let aspa = ratatui::style::Color::from_u32(0x269ea1);
    let arriba = pantalla.area.positions().filter(|p| p.x > 100 && p.y < 16);
    arriba.filter(|p| pantalla[*p].fg == aspa).count() > 10
}

#[test]
fn en_cero_dice_detenido_y_sin_lectura_no_hay_aspas() {
    let con = |rpm| {
        let mut gpu = gpu([50.0, 20.0, 0.0, 40.0, 2.0]);
        gpu.sensores[3].lectura = rpm;
        vec![gpu]
    };
    let mut d = en_grande([con(Some(900.0))], '1');
    let dentro = dentro_de(&mut d, "Ventilador #1");
    assert!(hay_aspas(&mut d));
    assert!(!dentro.contains("detenido"), "{dentro}");

    let mut d = en_grande([con(Some(0.0))], '1');
    let dentro = dentro_de(&mut d, "Ventilador #1");
    assert!(hay_aspas(&mut d));
    assert!(dentro.contains("RPM  detenido"), "{dentro}");

    let mut d = en_grande([con(None)], '1');
    let dentro = dentro_de(&mut d, "Ventilador #1");
    assert!(!hay_aspas(&mut d));
    assert_eq!(dentro.trim(), "—  sin Lectura");
}

#[test]
fn si_esta_pc_no_tiene_el_ventilador_su_lugar_lo_toma_el_dato_siguiente() {
    let sin = sin_papel(cinco(), Papel::VentiladorDeCpu);
    let mut d = en_grande([sin], '2');
    assert_eq!(titulos(&mut d), ["Carga Total", "Consumo Paquete"]);

    let mut d = en_grande([sin_papel(cinco(), Papel::Ventilador)], '1');
    assert_eq!(titulos(&mut d), ["Carga Núcleo", "Consumo Total"]);

    let mut d = en_grande([sin_papel(cinco(), Papel::Ventilador)], '3');
    assert_eq!(titulos(&mut d), ["Temperaturas", "Control CPU Fan"]);
}

#[test]
fn si_el_ventilador_falta_un_rato_conserva_su_lugar() {
    let sin = sin_papel(cinco(), Papel::VentiladorDeCpu);
    let mut d = en_grande([cinco(), sin], '2');

    let dentro = dentro_de(&mut d, "CPU Fan, lo mide el Super I/O");

    assert_eq!(dentro.trim(), "—  sin Lectura");
}

#[test]
fn si_no_queda_ningun_dato_la_cifra_ocupa_todo_el_ancho() {
    let mut solo = disco("Disco A", 30.0);
    solo.sensores.truncate(1);
    let mut d = en_grande([vec![solo]], '1');
    apretar(&mut d, [Char('1')]);

    assert!(pantalla(&mut d, 150, 40)[0].contains("►En grande"));
    assert_eq!(titulos(&mut d), Vec::<String>::new());
}

#[test]
fn si_queda_uno_solo_ocupa_todo_el_alto() {
    let mut d = en_grande([sin_papel(cinco(), Papel::EscrituraDeDisco)], '5');
    let hallados = instrumentos(&mut d, 150, 40);
    assert_eq!(hallados.len(), 1);
    // Menos los dos del renglón de la lista.
    assert_eq!(hallados[0].1.len(), 29);
}

/// Las columnas del gráfico que tienen alguna parte pintada, y cuántas medias celdas de
/// alto tiene cada una. Va entre las filas que rotulan `tope` y "0".
fn barras(filas: &[String], tope: &str) -> (Vec<usize>, usize) {
    let arriba = filas.iter().position(|f| f.ends_with(&format!(" {tope}")));
    let arriba = arriba.unwrap_or_else(|| panic!("no está {tope}: {filas:#?}"));
    let abajo = filas.iter().rposition(|f| f.ends_with(" 0")).unwrap();
    let grilla: Vec<Vec<char>> = filas[arriba..=abajo]
        .iter()
        .map(|f| f.chars().collect())
        .collect();
    let ancho = grilla.iter().map(Vec::len).max().unwrap() - 1 - tope.len();
    // Las filas vienen recortadas: se alinean por la derecha con la que lleva el rótulo.
    let medias = |x: usize| {
        let columna = grilla.iter().filter_map(|fila| fila.get(x));
        columna
            .map(|c| match c {
                // Pintada en dos colores: las barras crecen desde abajo.
                '█' | '▀' => 2,
                '▄' => 1,
                _ => 0,
            })
            .sum::<usize>()
    };
    ((0..ancho).map(medias).collect(), 2 * grilla.len())
}

/// Las filas del segundo instrumento, sin recortar la izquierda.
fn filas_del_grafico(d: &mut Dashboard) -> Vec<String> {
    let filas = pantalla(d, 150, 40);
    let columna = filas[1].chars().position(|c| c == '┳').unwrap();
    let derecha = |f: &String| f.chars().skip(columna).collect::<String>();
    let derecha: Vec<_> = filas[2..33].iter().map(derecha).collect();
    let desde = derecha.iter().position(|f| f.starts_with('┣')).unwrap();
    let dentro = derecha[desde + 1..].iter();
    dentro
        .map(|f| f.chars().skip(3).collect::<String>())
        .map(|f| f.trim_end_matches(['┃', ' ']).to_string())
        .collect()
}

fn con_uso(uso: f64) -> Vec<Componente> {
    pc([50.0, uso, 1000.0, 40.0, 2.0], NORMAL)
}

#[test]
fn el_grafico_de_uso_va_de_cero_a_cien() {
    // El Máx es 50, pero el tope sigue siendo 100: la mitad del alto.
    let mut d = en_grande((0..70).map(|_| con_uso(50.0)), '1');

    let (barras, alto) = barras(&filas_del_grafico(&mut d), "100");

    assert!(barras.iter().all(|b| *b == alto / 2), "{barras:?} {alto}");
}

#[test]
fn el_grafico_crece_desde_la_derecha_y_rotula_lo_que_muestra() {
    let mut d = en_grande((0..13).map(|_| con_uso(50.0)), '1');
    let filas = filas_del_grafico(&mut d);
    let (barras, _) = barras(&filas, "100");
    let llenas = barras.iter().rev().take_while(|b| **b > 0).count();
    assert_eq!(llenas, 13);
    assert!(barras.iter().rev().skip(13).all(|b| *b == 0), "{barras:?}");
    assert!(filas.join("\n").contains("últimos 12 s"), "{filas:#?}");

    // Más Lecturas que columnas: solo cuenta las que se ven, una por columna.
    let mut d = en_grande((0..60).map(|_| con_uso(50.0)), '1');
    let filas = filas_del_grafico(&mut d);
    let (barras, _) = self::barras(&filas, "100");
    let rotulo = format!("últimos {} s", barras.len() - 1);
    assert!(barras.len() < 60);
    assert!(filas.join("\n").contains(&rotulo), "{rotulo}: {filas:#?}");
}

#[test]
fn si_la_fuente_se_atrasa_el_grafico_rotula_el_tiempo_que_paso() {
    let mut d = dashboard((0..3).map(|_| Ok(instantanea(con_uso(20.0)))));
    let inicio = Instant::now();
    for segundo in [0, 4, 10] {
        d.avanzar(inicio + Duration::from_secs(segundo)).unwrap();
    }
    apretar(&mut d, [Enter, Char('1')]);

    let filas = filas_del_grafico(&mut d).join("\n");
    assert!(filas.contains("últimos 10 s"), "{filas}");
}

#[test]
fn en_el_grafico_un_cero_no_se_confunde_con_una_ausente() {
    let mut ausente = con_uso(0.0);
    for sensor in &mut ausente.last_mut().unwrap().sensores {
        sensor.lectura = sensor.lectura.filter(|_| sensor.papel != Some(Papel::Uso));
    }
    let mut d = en_grande([con_uso(0.0), ausente.clone(), con_uso(40.0)], '1');
    let (barras, _) = barras(&filas_del_grafico(&mut d), "100");
    let [.., cero, falta, ahora] = barras[..] else {
        panic!()
    };
    assert_eq!((cero, falta), (1, 0));
    assert!(ahora > 1);

    // Si falta ahora, lo dice y conserva lo anterior.
    let mut d = en_grande([con_uso(40.0), ausente], '1');
    let filas = filas_del_grafico(&mut d);
    assert!(filas.join("\n").contains("—  sin Lectura"), "{filas:#?}");
    let (barras, _) = self::barras(&filas, "100");
    assert!(barras[barras.len() - 2] > 1 && barras[barras.len() - 1] == 0);
}

#[test]
fn lo_que_no_es_porcentaje_va_de_cero_a_su_max() {
    let con = |velocidad| {
        let mut disco = disco("Disco A", 30.0);
        disco.sensores[2].lectura = Some(velocidad);
        vec![disco]
    };
    let mut d = abrir([con(200.0), con(100.0)]);
    apretar(&mut d, [Char('1'), Char('1')]);
    let (barras, alto) = barras(&filas_del_grafico(&mut d), "200.0");
    assert_eq!(barras[barras.len() - 2..], [alto, alto / 2]);
}

#[test]
fn si_el_max_se_lee_como_cero_la_escala_no_lo_agranda() {
    let mut casi_quieto = disco("Disco A", 30.0);
    casi_quieto.sensores[2].lectura = Some(0.04);
    let mut d = abrir([vec![casi_quieto]]);
    apretar(&mut d, [Char('1'), Char('1')]);
    let (barras, _) = barras(&filas_del_grafico(&mut d), "1");
    assert_eq!(barras.last(), Some(&1));
}

#[test]
fn si_la_cifra_es_la_carga_el_grafico_muestra_la_temperatura() {
    // La temperatura estuvo y ahora falta: la cifra pasa a la Carga.
    let mut sin_ahora = cinco();
    let del_cpu = sin_ahora.iter_mut().find(|c| c.nombre.contains("Ryzen"));
    for sensor in &mut del_cpu.unwrap().sensores {
        sensor.lectura = sensor
            .lectura
            .filter(|_| sensor.papel != Some(Papel::Temperatura));
    }
    let mut d = en_grande([cinco(), sin_ahora], '2');

    assert_eq!(
        titulos(&mut d),
        ["CPU Fan, lo mide el Super I/O", "Temperatura Tctl/Tdie"]
    );
    assert!(dentro_de(&mut d, "Temperatura Tctl/Tdie").contains("—  sin Lectura"));
}

#[test]
fn sin_pawnio_cada_hueco_dice_la_causa() {
    let mut componentes = Vec::from(cpu(NORMAL));
    for componente in &mut componentes {
        componente.subcomponentes.clear();
        componente.sensores.retain(|s| s.papel == Some(Papel::Uso));
    }
    let mut d = recorrer(vec![Instantanea {
        componentes,
        limitaciones: vec![Limitacion::driver_no_instalado()],
    }]);

    // 1 es el CPU y 2 la placa.
    apretar(&mut d, [Enter]);
    for esperados in [
        ["Ventilador del CPU, lo mide el Super I/O", "Temperatura"],
        ["Ventiladores", "Temperaturas"],
    ] {
        assert_eq!(titulos(&mut d), esperados);
        for (titulo, filas) in instrumentos(&mut d, 150, 40) {
            assert_eq!(filas.join(""), "—  falta PawnIO", "{titulo}");
        }
        apretar(&mut d, [Char('2')]);
    }
}

#[test]
fn si_nunca_hubo_lectura_no_hay_un_grafico_vacio() {
    // Sin permisos, LHM entrega el Sensor de temperatura sin valor.
    let mut componentes = Vec::from(cpu(NORMAL));
    for sensor in &mut componentes[1].sensores {
        sensor.lectura = sensor.lectura.filter(|_| sensor.papel == Some(Papel::Uso));
    }
    let mut d = recorrer(vec![Instantanea {
        componentes,
        limitaciones: vec![Limitacion::sin_admin()],
    }]);
    apretar(&mut d, [Enter]);

    let hallados = instrumentos(&mut d, 150, 40);
    assert_eq!(hallados[1].0, "Temperatura Tctl/Tdie");
    assert_eq!(hallados[1].1.join(""), "—  sin permisos");
}

#[test]
fn en_la_placa_una_temperatura_sin_lectura_dice_por_que() {
    let mut componentes = cinco();
    let sensores = &mut componentes[0].subcomponentes[0].sensores;
    let vrm = sensores.iter_mut().find(|s| s.nombre == "VRM");
    vrm.unwrap().lectura = None;
    let mut d = en_grande([componentes], '3');

    let dentro = dentro_de(&mut d, "Temperaturas");
    assert!(dentro.contains("— sin Lectura"), "{dentro}");
}

#[test]
fn la_placa_lista_los_demas_ventiladores_y_las_temperaturas() {
    let mut d = en_grande([cinco()], '3');

    let ventiladores = dentro_de(&mut d, "Ventiladores");
    let fila = |nombre: &str| {
        let fila = ventiladores.lines().find(|f| f.contains(nombre));
        let (_, resto) = fila.expect(nombre).split_once(nombre).unwrap();
        resto.trim().to_string()
    };
    assert_eq!(fila("System Fan #1"), "— sin Lectura");
    assert_eq!(fila("System Fan #2"), "870 RPM");
    assert_eq!(fila("System Fan #3"), "detenido");
    // El de la cifra no se repite.
    assert!(!ventiladores.contains("CPU Fan"), "{ventiladores}");
    // Se dibuja el primero que tiene Lectura.
    assert!(hay_aspas(&mut d));

    let temperaturas = dentro_de(&mut d, "Temperaturas");
    assert!(
        temperaturas.contains("VRM        48.5 °C"),
        "{temperaturas}"
    );
    assert!(
        temperaturas.contains("Chipset    51.2 °C"),
        "{temperaturas}"
    );
}

#[test]
fn si_no_entran_todos_dice_cuantos_faltan() {
    let mut componentes = cinco();
    // La placa es la primera.
    let super_io = &mut componentes[0].subcomponentes[0].sensores;
    for i in 1..=40 {
        super_io.push(de_la_placa(
            &format!("System {i}"),
            TipoDeSensor::Temperatura,
            Papel::Temperatura,
            Some(30.0),
        ));
        super_io.push(de_la_placa(
            &format!("Otro Fan {i}"),
            TipoDeSensor::Ventilador,
            Papel::Ventilador,
            Some(500.0),
        ));
    }
    let mut d = en_grande([componentes], '3');
    for (titulo, total, unidad) in [("Ventiladores", 43, "RPM"), ("Temperaturas", 42, "°C")] {
        let dentro = dentro_de(&mut d, titulo);
        let datos = |f: &&str| f.contains(unidad) || f.contains("detenido") || f.contains('—');
        let visibles = dentro.lines().filter(datos).count();
        let faltan = format!("y {} más", total - visibles);
        assert!(dentro.contains(&faltan), "{faltan}: {dentro}");
    }
}

/// La RAM con esos GB, en grande.
fn con_memoria(usada: f64, libre: f64) -> Dashboard {
    let mut memoria = Vec::from(ram(50.0));
    memoria[1].sensores[1].lectura = Some(usada);
    memoria[1].sensores[2].lectura = Some(libre);
    let mut d = abrir([memoria]);
    apretar(&mut d, [Char('1'), Char('1')]);
    d
}

#[test]
fn en_la_ram_un_bloque_es_un_giga() {
    let mut d = con_memoria(17.4, 14.6);

    let dentro = dentro_de(&mut d, "Memoria ocupada y libre");
    for texto in ["Ocupados GB", "Libres GB", "Cada bloque es 1 GB de 32"] {
        assert!(dentro.contains(texto), "falta {texto}: {dentro}");
    }
    let filas: Vec<_> = dentro.lines().collect();
    let con_bloques = filas.iter().filter(|f| f.contains(['▓', '░'])).count();
    // Cuatro filas de ocho bloques, de cuatro renglones cada uno.
    assert_eq!(con_bloques, 16, "{dentro}");
    let bloques = |cual| dentro.split([' ', '\n']).filter(|b| *b == cual).count() / 4;
    assert_eq!(bloques("▓▓▓▓"), 17);
    assert_eq!(bloques("▓▓░░"), 1);
    assert_eq!(bloques("░░░░"), 14);
}

#[test]
fn si_no_entran_un_bloque_vale_mas_y_lo_dice() {
    for (gigas, ancho, alto, cada) in [
        (128.0, 150, 40, "Cada bloque es 1 GB de 128"),
        (512.0, 150, 40, "Cada bloque es 4 GB de 512"),
        (6144.0, 120, 34, "Cada bloque es 64 GB de 6144"),
    ] {
        let mut d = con_memoria(gigas / 4.0, gigas * 3.0 / 4.0);
        let hallados = instrumentos(&mut d, ancho, alto);
        let dentro = hallados[0].1.join("\n");
        assert!(dentro.contains(cada), "falta {cada}: {dentro}");
        let ocupa = |c: char| dentro.chars().filter(|x| *x == c).count();
        assert_eq!(ocupa('▓') * 3, ocupa('░'), "{dentro}");
    }
}

#[test]
fn el_ultimo_bloque_no_muestra_memoria_que_no_hay() {
    // 257 GB en bloques de 2: el último es medio bloque.
    let mut d = con_memoria(0.0, 257.0);
    let dentro = dentro_de(&mut d, "Memoria ocupada y libre");
    assert!(dentro.contains("Cada bloque es 2 GB de 257"), "{dentro}");
    let bloques: Vec<_> = dentro.split([' ', '\n']).collect();
    let bloques: Vec<_> = bloques.iter().filter(|b| b.contains('░')).collect();
    assert_eq!(bloques.len(), 129);
    assert_eq!(bloques.last(), Some(&&"░░"));
}

#[test]
fn en_120x34_los_instrumentos_se_leen_enteros() {
    let mut d = abrir([cinco(), cinco()]);
    apretar(&mut d, [Enter]);
    for (numero, textos) in [
        ('1', &["RPM  = igual", "Mín 1000", "últimos 1 s"][..]),
        ('2', &["Control 52 %"]),
        (
            '3',
            &["System Fan #1 — sin Lectura", "870 RPM =", "48.5 °C"],
        ),
        ('4', &["Ocupados GB", "Libres GB", "1 GB de 32"]),
        ('5', &["últimos 1 s", "142.5"]),
    ] {
        apretar(&mut d, [Char(numero)]);
        let hallados = instrumentos(&mut d, 120, 34);
        let todo: Vec<_> = hallados.iter().flat_map(|(_, filas)| filas).collect();
        for texto in textos {
            let esta = todo.iter().any(|fila| fila.contains(texto));
            assert!(esta, "falta {texto}: {hallados:#?}");
        }
    }
}

/// Que los bordes de los paneles y de los instrumentos estén enteros.
fn vigas_enteras(d: &mut Dashboard, ancho: u16, alto: u16) {
    let filas = pantalla(d, ancho, alto);
    let vigas = filas.iter().filter(|f| f.starts_with(['┃', '┏', '┗']));
    for fila in vigas {
        assert_eq!(fila.chars().count(), usize::from(ancho), "{fila}");
        assert!(fila.ends_with(['┃', '┓', '┛', '┫']), "{fila}");
        if fila.starts_with('┗') {
            // Sin lugar para el renglón, dice ahí cuántos Sensores más hay.
            let viga = match fila.split_once(" ▸ ") {
                Some((antes, despues)) => {
                    let (cuantos, resto) = despues.split_once(": s ").expect("sin cortar");
                    assert!(cuantos.ends_with("más"), "{fila}");
                    format!("{antes}{resto}")
                }
                None => fila.clone(),
            };
            assert!(viga.chars().all(|c| "┗━┻┛".contains(c)), "{fila}");
        }
    }
}

#[test]
fn con_poco_alto_por_las_limitaciones_no_se_pisan_los_bordes() {
    for renglones in 0..30 {
        let limitacion = Limitacion {
            codigo: "larga".into(),
            texto: "palabra ".repeat(12).trim().replace(' ', "-") + " ",
        };
        let texto = limitacion.texto.repeat(renglones);
        let mut d = recorrer(vec![Instantanea {
            componentes: cinco(),
            limitaciones: vec![Limitacion {
                texto,
                ..limitacion
            }],
        }]);
        apretar(&mut d, [Enter]);
        for numero in ['1', '2', '3', '4', '5'] {
            apretar(&mut d, [Char(numero)]);
            vigas_enteras(&mut d, 120, 34);
        }
    }
}

#[test]
fn en_ningun_tamano_ni_valor_se_pisan_los_bordes() {
    let con = |valor: Option<f64>| {
        fn poner(componente: &mut Componente, valor: Option<f64>) {
            for sensor in &mut componente.sensores {
                sensor.lectura = valor;
            }
            for subcomponente in &mut componente.subcomponentes {
                poner(subcomponente, valor);
            }
        }
        let mut componentes = cinco();
        for componente in &mut componentes {
            poner(componente, valor);
        }
        componentes
    };
    let guiones = [
        vec![cinco(); 70],
        vec![con(Some(-123456.7)), con(Some(9876543.2))],
        vec![con(Some(0.0)), con(None)],
        vec![cinco(), vec![]],
        vec![con_muchos(12)],
    ];
    for guion in guiones {
        let mut d = abrir(guion);
        apretar(&mut d, [Enter]);
        for numero in ['1', '2', '3', '4', '5'] {
            apretar(&mut d, [Char(numero)]);
            for ancho in [119, 120, 121, 133, 150, 300] {
                for alto in [33, 34, 35, 40, 100] {
                    vigas_enteras(&mut d, ancho, alto);
                }
            }
        }
        apretar(&mut d, [Esc]);
    }
}
