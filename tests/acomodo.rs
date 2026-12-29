//! Primer punto de prueba de la spec, para acomodar los paneles: Instantáneas y teclas
//! adentro, pantalla afuera.

mod comun;

use std::time::{Duration, Instant};

use comun::{
    NORMAL, abrir, apretar, con_muchos, dashboard, dibujar, disco, gpu, instantanea, paneles,
    pantalla, pc, recorrer, tecla,
};
use pcmonitor::dashboard::{Dashboard, Orden};
use pcmonitor::fuente::{Instantanea, Limitacion};
use ratatui::crossterm::event::KeyCode::{self, Char};
use ratatui::crossterm::event::{KeyEvent, KeyModifiers};

/// "1 GPU 2 CPU 3 Placa" y, desde el 4, discos.
fn con_cinco() -> Dashboard {
    abrir([con_muchos(5)])
}

/// Los números de los paneles, en orden, con `►` en el enfocado.
fn numeros(d: &mut Dashboard) -> String {
    let paneles = paneles(d);
    let numeros = paneles.iter().map(|p| p.split(' ').next().unwrap());
    numeros.collect::<Vec<_>>().join(" ")
}

/// Lo que dice la cabecera a la derecha.
fn aviso(d: &mut Dashboard) -> String {
    let cabecera = &pantalla(d, 150, 40)[0];
    cabecera.rsplit("  ").next().unwrap().trim().into()
}

/// En qué columnas de esa fila empieza y termina cada panel.
fn cortes(d: &mut Dashboard, fila: usize) -> Vec<usize> {
    let fila = pantalla(d, 150, 40)[fila].clone();
    let celdas = fila.chars().enumerate();
    celdas.filter(|(_, c)| *c == '┃').map(|(x, _)| x).collect()
}

#[test]
fn mayor_y_menor_mueven_el_panel_y_lo_avisan() {
    let mut d = con_cinco();
    apretar(&mut d, [Char('3')]);
    assert_eq!(numeros(&mut d), "1 2 ►3");

    apretar(&mut d, [Char('<')]);
    assert_eq!(numeros(&mut d), "1 ►3 2");
    assert_eq!(aviso(&mut d), "Placa madre B550: lugar 2 de 3. u deshace");
    apretar(&mut d, [Char('<'), Char('<')]);
    assert_eq!(numeros(&mut d), "►3 1 2");
    assert_eq!(aviso(&mut d), "Placa madre B550 ya está primero");
    apretar(&mut d, [Char('>')]);
    assert_eq!(numeros(&mut d), "1 ►3 2");
    apretar(&mut d, [Char('>'), Char('>')]);
    assert_eq!(numeros(&mut d), "1 2 ►3");
    assert_eq!(aviso(&mut d), "Placa madre B550 ya está último");
}

#[test]
fn alt_con_las_flechas_tambien_mueve() {
    let mut d = con_cinco();
    let mut alt = |codigo: KeyCode| {
        d.tecla(KeyEvent::new(codigo, KeyModifiers::ALT));
        numeros(&mut d)
    };

    assert_eq!(alt(KeyCode::Left), "►2 1");
    assert_eq!(alt(KeyCode::Right), "1 ►2");
}

#[test]
fn mas_y_menos_recorren_los_cuatro_anchos() {
    let mut d = con_cinco();
    apretar(&mut d, [Char('1'), Char('d')]);

    // El CPU abre en la mitad: 6 de 12.
    assert_eq!(cortes(&mut d, 2), [0, 75, 149]);
    apretar(&mut d, [Char('-')]);
    assert_eq!(cortes(&mut d, 2), [0, 50, 149]);
    assert_eq!(
        aviso(&mut d),
        "AMD Ryzen 7 5700X ocupa un tercio. u deshace"
    );
    apretar(&mut d, [Char('-')]);
    assert_eq!(cortes(&mut d, 2), [0, 50, 149]);
    assert_eq!(aviso(&mut d), "Un tercio es el ancho mínimo");
    apretar(&mut d, [Char('+'), Char('+')]);
    assert_eq!(cortes(&mut d, 2), [0, 99, 149]);
    assert_eq!(
        aviso(&mut d),
        "AMD Ryzen 7 5700X ocupa dos tercios. u deshace"
    );
    apretar(&mut d, [Char('+')]);
    assert_eq!(cortes(&mut d, 2), [0, 149]);
    apretar(&mut d, [Char('+')]);
    assert_eq!(cortes(&mut d, 2), [0, 149]);
    assert_eq!(aviso(&mut d), "Ya ocupa todo el ancho");
}

#[test]
fn el_que_no_entra_pasa_a_la_fila_de_abajo() {
    let mut d = con_cinco();
    let filas_con_titulo = |d: &mut Dashboard| {
        let filas = pantalla(d, 150, 40);
        let filas = filas[1..34].iter().enumerate();
        let con = filas.filter(|(_, f)| f.contains(" NVIDIA") || f.contains("AMD"));
        con.map(|(y, _)| y).collect::<Vec<_>>()
    };

    // 4 + 8 llenan la fila; con 12 ya no entra.
    apretar(&mut d, [Char('+')]);
    assert_eq!(filas_con_titulo(&mut d), [0]);
    apretar(&mut d, [Char('+')]);
    assert_eq!(filas_con_titulo(&mut d), [0, 16]);
    assert_eq!(cortes(&mut d, 2), [0, 50, 149]);
    assert_eq!(cortes(&mut d, 18), [0, 149]);
    // Al angostarlo, vuelve arriba.
    apretar(&mut d, [Char('-')]);
    assert_eq!(filas_con_titulo(&mut d), [0]);
}

/// Siete paneles de un tercio después de la GPU y el CPU: en 120x34 entran cuatro filas.
fn lleno() -> Dashboard {
    let mut d = abrir([con_muchos(12)]);
    pantalla(&mut d, 120, 34);
    apretar(&mut d, ('3'..='9').map(Char));
    d
}

#[test]
fn sin_alto_para_todos_avisa_y_no_deja_ensanchar_sumar_ni_mover() {
    let mut d = lleno();
    // Filas: 1 2 / 3 4 5 / 6 7 8 / 9
    let ver = |d: &mut Dashboard| pantalla(d, 120, 34);
    // El último entra en su fila con cualquier ancho; el 8, no.
    apretar(&mut d, [Char('+'), Char('+'), Char('+'), Char('8')]);
    let antes = ver(&mut d);
    assert!(antes[1..28].join("\n").contains("►8 Disco 8"), "{antes:#?}");

    for (teclas, texto) in [
        ([Char('+')].as_slice(), "No hay alto para ensancharlo"),
        // El 9 ocupa toda una fila: en el medio de otra, la parte en dos.
        (&[Char('>')], "No hay alto para moverlo ahí"),
    ] {
        apretar(&mut d, teclas.iter().copied());
        let despues = ver(&mut d);
        assert!(despues[0].contains(texto), "{}", despues[0]);
        assert!(despues[0].contains("agrandá la ventana"));
        assert_eq!(despues[1..], antes[1..], "{teclas:?}");
    }
}

#[test]
fn d_quita_y_u_deshace_de_a_un_cambio() {
    let mut d = con_cinco();
    let al_abrir = pantalla(&mut d, 150, 40);

    apretar(&mut d, [Char('4'), Char('+'), Char('<')]);
    assert_eq!(numeros(&mut d), "1 ►4 2");
    apretar(&mut d, [Char('d')]);
    assert_eq!(numeros(&mut d), "1 ►2");
    assert_eq!(aviso(&mut d), "Disco 4 salió del tablero. u deshace");
    apretar(&mut d, [Char('u')]);
    assert_eq!(numeros(&mut d), "1 ►4 2");
    assert_eq!(aviso(&mut d), "Último cambio deshecho");
    // El movimiento, el ancho y haberlo traído.
    apretar(&mut d, [Char('u')]);
    assert_eq!(numeros(&mut d), "1 2 ►4");
    apretar(&mut d, [Char('u'), Char('u')]);
    assert_eq!(numeros(&mut d), "1 ►2");

    apretar(&mut d, [Char('u')]);
    assert_eq!(aviso(&mut d), "No queda nada por deshacer");
    // Cualquier otra tecla saca el aviso.
    apretar(&mut d, [KeyCode::Null]);
    assert_eq!(pantalla(&mut d, 150, 40), al_abrir);
}

#[test]
fn cambiar_el_foco_no_cuenta_como_un_cambio() {
    let mut d = con_cinco();

    apretar(&mut d, [Char('3'), Char('1'), KeyCode::Tab, Char('u')]);

    assert_eq!(numeros(&mut d), "1 ►2");
}

#[test]
fn r_mayuscula_vuelve_al_acomodo_inicial_y_tambien_se_deshace() {
    let mut d = con_cinco();
    let paneles_de = |d: &mut Dashboard| pantalla(d, 150, 40)[1..34].join("\n");
    let inicial = paneles_de(&mut d);
    apretar(&mut d, [Char('R')]);
    assert_eq!(aviso(&mut d), "El tablero ya está en el acomodo inicial");

    apretar(&mut d, [Char('d'), Char('5'), Char('+'), Char('<')]);
    let mio = paneles_de(&mut d);
    assert_eq!(numeros(&mut d), "►5 1");

    apretar(&mut d, [Char('R')]);
    assert_eq!(aviso(&mut d), "Acomodo inicial. u deshace");
    assert_eq!(paneles_de(&mut d), inicial);
    apretar(&mut d, [Char('u')]);
    assert_eq!(paneles_de(&mut d), mio);
}

#[test]
fn un_tablero_vacio_dice_como_traer_un_componente() {
    let mut d = con_cinco();

    apretar(&mut d, [Char('d'), Char('d')]);

    let filas = pantalla(&mut d, 150, 40);
    let texto = filas[1..34].join("\n");
    for esperado in [
        "El tablero está vacío",
        "1, 2, 3, 4 o 5 trae un Componente",
        "R vuelve al acomodo inicial",
    ] {
        assert!(texto.contains(esperado), "falta {esperado}: {texto}");
    }
    // Lo que no se puede hacer sin paneles no se ofrece, y apretarlo no rompe nada.
    assert_eq!(
        filas[39].trim(),
        "1-5  traer   n  sumar   u  deshacer   R  inicial   /  Sensores   r  Mín/Máx   g  caracteres   q  salir   ?  ayuda"
    );
    use KeyCode::*;
    let nada = [Char('d'), Char('+'), Char('-'), Char('<'), Tab, BackTab, Up];
    apretar(&mut d, nada);
    assert!(pantalla(&mut d, 150, 40)[1..34].join("\n") == texto);

    apretar(&mut d, [Char('3')]);
    assert_eq!(numeros(&mut d), "►3");
}

#[test]
fn el_espacio_libre_angosto_tambien_dice_como_llenarlo() {
    let mut d = con_cinco();
    apretar(&mut d, [Char('3'), Char('4'), Char('+')]);

    // A la derecha del CPU quedan dos columnas de doce.
    let filas = pantalla(&mut d, 120, 34).join("\n");

    assert!(filas.contains("Espacio libre"), "{filas}");
    assert!(filas.contains("n suma otro"), "{filas}");
}

/// Los renglones del menú, sin el marco. Vacío si está cerrado.
fn menu(d: &mut Dashboard) -> Vec<String> {
    let filas = pantalla(d, 150, 40);
    let adentro = |fila: &String| {
        let (_, resto) = fila.split_once('║')?;
        Some(resto.split_once('║')?.0.trim_end().to_string())
    };
    filas.iter().filter_map(adentro).collect()
}

#[test]
fn n_abre_el_menu_y_suma_el_elegido() {
    use KeyCode::*;
    let mut d = con_cinco();
    apretar(&mut d, [Char('n')]);

    let filas = menu(&mut d);
    assert_eq!(filas.len(), 5);
    // Arranca en el primero que falta.
    assert!(filas[2].starts_with("► 3 Placa madre B550 "), "{filas:#?}");
    assert!(filas[2].ends_with(" Placa"), "{filas:#?}");
    assert!(
        filas[0].starts_with("  1 NVIDIA GeForce GTX 1650 "),
        "{filas:#?}"
    );
    assert!(filas[0].ends_with(" en el tablero"), "{filas:#?}");
    let ayuda = &pantalla(&mut d, 150, 40)[39];
    assert_eq!(
        ayuda.trim(),
        "↑↓  elegir   1-5  sumar directo   Enter  sumar   Esc  cerrar"
    );

    apretar(&mut d, [Down, Down, Enter]);
    assert!(menu(&mut d).is_empty());
    assert_eq!(numeros(&mut d), "1 2 ►5");
    assert_eq!(aviso(&mut d), "Disco 5 entró al tablero. u deshace");

    // Con su número va directo, y si ya estaba, lo enfoca.
    apretar(&mut d, [Char('n'), Char('4')]);
    assert_eq!(numeros(&mut d), "1 2 5 ►4");
    apretar(&mut d, [Char('n'), Char('1')]);
    assert_eq!(numeros(&mut d), "►1 2 5 4");
    assert!(menu(&mut d).is_empty());
}

#[test]
fn el_menu_da_la_vuelta_y_se_cierra_sin_cambiar_nada() {
    use KeyCode::*;
    let mut d = con_cinco();
    let antes = pantalla(&mut d, 150, 40);

    for cerrar in [Esc, Char('n')] {
        apretar(&mut d, [Char('n'), Up, Up, Up]);
        assert!(menu(&mut d)[4].starts_with('►'));
        apretar(&mut d, [Down]);
        assert!(menu(&mut d)[0].starts_with('►'));
        // Abierto, las demás teclas no hacen nada.
        let abierto = pantalla(&mut d, 150, 40);
        apretar(&mut d, [Char('d'), Char('/'), Char('r'), Char('9'), Tab]);
        assert_eq!(pantalla(&mut d, 150, 40), abierto);
        apretar(&mut d, [cerrar]);
        assert_eq!(pantalla(&mut d, 150, 40), antes);
    }

    apretar(&mut d, [Char('n')]);
    assert_eq!(d.tecla(tecla(Char('q'))), Orden::Salir);
}

#[test]
fn el_menu_llega_a_los_que_no_tienen_tecla_aunque_no_entren_todos() {
    use KeyCode::*;
    let mut d = abrir([con_muchos(12)]);
    apretar(&mut d, [Char('n')]);
    assert_eq!(menu(&mut d).len(), 12);
    // Del 3 al 11.
    apretar(&mut d, [Down; 8]);
    apretar(&mut d, [Enter]);
    assert_eq!(numeros(&mut d), "1 2 ►11");

    let mut d = abrir([con_muchos(60)]);
    apretar(&mut d, [Char('n'), Up, Up, Up]);
    let filas = menu(&mut d);
    assert!(
        filas.last().unwrap().starts_with("► 60 Disco 60"),
        "{filas:#?}"
    );
    assert!(pantalla(&mut d, 150, 40).join("\n").contains(" 60 de 60 "));
    apretar(&mut d, [Enter]);
    assert_eq!(numeros(&mut d), "1 2 ►60");
}

#[test]
fn si_no_entra_otro_el_menu_tambien_lo_avisa() {
    let mut d = lleno();
    // La última fila tiene un lugar de un tercio y el 9 al lado: entran dos más.
    apretar(
        &mut d,
        [Char('n'), KeyCode::Enter, Char('n'), KeyCode::Enter],
    );
    assert!(pantalla(&mut d, 120, 34)[0].contains("Disco 11 entró"));

    apretar(&mut d, [Char('n'), KeyCode::Enter]);

    let filas = pantalla(&mut d, 120, 34);
    assert!(filas[0].contains("No entra otro panel"), "{}", filas[0]);
    assert!(!filas[1..28].join("\n").contains("12 Disco"));
}

#[test]
fn el_aviso_se_va_solo_a_los_pocos_segundos() {
    let guion = (0..3).map(|_| Ok(instantanea(con_muchos(5))));
    let mut d = dashboard(guion);
    let inicio = Instant::now();
    let en = |milis| inicio + Duration::from_millis(milis);
    d.avanzar(en(0)).unwrap();
    apretar(&mut d, [Char('d')]);

    d.avanzar(en(500)).unwrap();
    d.avanzar(en(3900)).unwrap();
    assert!(aviso(&mut d).contains("salió del tablero"));
    d.avanzar(en(4100)).unwrap();
    assert!(aviso(&mut d).starts_with("Instantánea"));
}

#[test]
fn si_falta_alto_no_deshace_y_lo_quitado_puede_volver_despues() {
    let limitaciones = vec![
        Limitacion::sin_admin(),
        Limitacion::driver_no_instalado(),
        Limitacion::driver_no_responde(),
    ];
    let sin = instantanea(con_muchos(9));
    let con = Instantanea {
        limitaciones,
        ..sin.clone()
    };
    let mut d = dashboard([Ok(sin.clone()), Ok(con), Ok(sin)]);
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    pantalla(&mut d, 120, 34);
    apretar(&mut d, ('3'..='9').map(Char));

    // La banda le saca lugar al tablero: no se corta ninguno, se avisa.
    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    let ver = |d: &mut Dashboard| pantalla(d, 120, 34).join("\n");
    let falta = "Falta lugar: agrandá la ventana, o quitá un panel con d";
    assert!(ver(&mut d).contains(falta));
    apretar(&mut d, [Char('d')]);
    let filas = ver(&mut d);
    assert!(
        !filas.contains(falta) && filas.contains("►8 Disco 8"),
        "{filas}"
    );
    apretar(&mut d, [Char('u')]);
    assert!(ver(&mut d).contains("No hay alto para deshacerlo"));

    d.avanzar(inicio + Duration::from_secs(2)).unwrap();
    ver(&mut d);
    apretar(&mut d, [Char('u')]);
    assert!(ver(&mut d).contains("►9 Disco 9"));
}

#[test]
fn deshacer_no_se_lleva_a_un_componente_que_aparecio_despues() {
    let solo_la_gpu = instantanea(vec![gpu(NORMAL), disco("Disco", 30.0)]);
    let mut todo = pc(NORMAL, NORMAL);
    todo.push(disco("Disco", 30.0));
    let mut d = dashboard([Ok(solo_la_gpu), Ok(instantanea(todo))]);
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    apretar(&mut d, [Char('2')]);
    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    assert_eq!(numeros(&mut d), "1 ►2 3");

    apretar(&mut d, [Char('u')]);

    assert_eq!(numeros(&mut d), "►1 3");
}

#[test]
fn en_una_ventana_chica_no_se_acomoda_y_lo_avisa() {
    let mut d = con_cinco();
    let antes = pantalla(&mut d, 100, 30);
    assert!(!antes[29].contains("mover"), "{}", antes[29]);

    for codigo in "<>+-nduR".chars().map(Char) {
        apretar(&mut d, [codigo]);
        let filas = pantalla(&mut d, 100, 30);
        let texto = "Para acomodar paneles, la ventana necesita 120x34";
        assert!(filas[0].contains(texto), "{codigo}: {}", filas[0]);
        assert_eq!(filas[1..], antes[1..], "{codigo}");
    }

    // El menú se cierra si la ventana se achica.
    pantalla(&mut d, 150, 40);
    apretar(&mut d, [Char('n')]);
    assert!(!pantalla(&mut d, 100, 30).join("\n").contains("Sumar un"));
    assert!(menu(&mut d).is_empty());
}

#[test]
fn las_flechas_van_al_panel_que_esta_en_esa_direccion() {
    use KeyCode::*;
    let mut d = abrir([con_muchos(7)]);
    // Filas: 1 2 / 3 4 5 / 6 7, con el 2 a la derecha y el 7 en el medio.
    apretar(&mut d, ('3'..='7').map(Char));
    assert_eq!(numeros(&mut d), "1 2 3 4 5 6 ►7");

    for (codigo, esperado) in [
        (Up, "4"),
        (Up, "2"),
        (Down, "4"),
        (Left, "3"),
        (Up, "1"),
        (Down, "3"),
        (Down, "6"),
        // Sin otra fila abajo, sigue el orden, y en la punta se queda.
        (Down, "7"),
        (Down, "7"),
        (Right, "7"),
        (Up, "4"),
        (Right, "5"),
        // Debajo del 5 no hay nada: va al más cercano.
        (Down, "7"),
        (Left, "6"),
        (Left, "5"),
    ] {
        apretar(&mut d, [codigo]);
        let numeros = numeros(&mut d);
        let (_, desde) = numeros.split_once('►').unwrap();
        let enfocado = desde.split(' ').next().unwrap();
        assert_eq!(enfocado, esperado, "{codigo:?}");
    }
}

#[test]
fn el_panel_de_un_componente_ausente_queda_en_su_lugar_y_lo_dice() {
    let con_disco = |temperatura| {
        let mut componentes = pc(NORMAL, NORMAL);
        componentes.push(disco("Disco", temperatura));
        instantanea(componentes)
    };
    let guion = [
        con_disco(31.0),
        instantanea(pc(NORMAL, NORMAL)),
        con_disco(33.0),
    ];
    let mut d = dashboard(guion.map(Ok));
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    apretar(&mut d, [Char('4'), Char('<')]);
    assert_eq!(numeros(&mut d), "1 ►4 2");

    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    assert_eq!(numeros(&mut d), "1 ►4 2");
    let filas = pantalla(&mut d, 150, 40).join("\n");
    assert!(filas.contains("Este Componente no está"), "{filas}");
    for dato in ["Temperatura", "Lectura", "Escritura"] {
        let fila = format!("{dato:<18}— no está");
        assert!(filas.contains(&fila), "falta {fila:?}: {filas}");
    }

    d.avanzar(inicio + Duration::from_secs(2)).unwrap();
    assert_eq!(numeros(&mut d), "1 ►4 2");
    let filas = pantalla(&mut d, 150, 40).join("\n");
    assert!(!filas.contains("no está"), "{filas}");
}

/// Los brazos de cada viga: arriba, derecha, abajo e izquierda.
fn brazos(viga: &str) -> Option<[bool; 4]> {
    let brazos = match viga {
        "┗" => "ad",
        "┃" => "ab",
        "┏" => "db",
        "┣" => "adb",
        "┛" => "ai",
        "━" => "di",
        "┻" => "adi",
        "┓" => "bi",
        "┫" => "abi",
        "┳" => "dbi",
        "╋" => "adbi",
        _ => return None,
    };
    Some(['a', 'd', 'b', 'i'].map(|brazo| brazos.contains(brazo)))
}

/// La última fila del tablero a 150x40, con ocho tarjetas.
const ABAJO: u16 = 34;

/// Ningún brazo queda suelto, ningún título se corta y ningún panel pierde un dato.
fn revisar(d: &mut Dashboard, cantidad: usize, caso: &str) {
    let pantalla = dibujar(d, 150, 40);
    let grafito = pantalla[(0, 39)].bg;
    let viga = |x, y| brazos(pantalla[(x, y)].symbol());
    for (x, y) in (1..=ABAJO).flat_map(|y| (0..150).map(move |x| (x, y))) {
        let Some([sube, derecha, baja, izquierda]) = viga(x, y) else {
            continue;
        };
        // Los del borde de la pantalla no salen.
        assert!(
            x > 0 || !izquierda,
            "{caso}: sale por la izquierda en {x},{y}"
        );
        assert!(
            x < 149 || !derecha,
            "{caso}: sale por la derecha en {x},{y}"
        );
        assert!(y < ABAJO || !baja, "{caso}: sale por abajo en {x},{y}");
        for (sale, dx, dy, entra) in [
            (sube, 0, -1, 2),
            (derecha, 1, 0, 3),
            (baja, 0, 1, 0),
            (izquierda, -1, 0, 1),
        ] {
            let (vx, vy) = (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy));
            if vx > 149 || vy > ABAJO {
                continue;
            }
            match viga(vx, vy) {
                Some(ajenos) => assert_eq!(sale, ajenos[entra], "{caso}: no cierra en {x},{y}"),
                // Solo un título puede tapar la viga, y solo a lo largo.
                None => assert!(
                    !sale || (dy == 0 && pantalla[(vx, vy)].bg != grafito),
                    "{caso}: queda suelta en {x},{y}"
                ),
            }
        }
    }
    let filas: Vec<String> = pantalla
        .content
        .chunks(150)
        .map(|fila| fila.iter().map(|c| c.symbol()).collect())
        .collect();
    let zona = filas[1..=usize::from(ABAJO)].join("\n");
    for n in 4..4 + cantidad {
        let titulo = format!("{n} Disco {n} ");
        assert!(zona.contains(&titulo), "{caso}: falta {titulo}: {zona}");
    }
    for dato in ["Leído ", "Escrito "] {
        assert_eq!(zona.matches(dato).count(), cantidad, "{caso}: {zona}");
    }
}

/// Todos los anchos posibles de `cantidad` paneles, uno por uno.
fn recorrer_anchos(d: &mut Dashboard, cantidad: usize) {
    let casos = 4_usize.pow(cantidad as u32);
    for caso in 0..casos {
        revisar(d, cantidad, &format!("{cantidad} paneles, caso {caso}"));
        if caso + 1 == casos {
            // Terminó con todos a lo ancho, uno por fila: ningún cambio se rechazó.
            let filas = pantalla(d, 150, 40);
            let titulos = filas.iter().filter(|fila| fila.contains(" Disco ━"));
            assert_eq!(titulos.count(), cantidad);
        }
        // Como un odómetro: ensancha el primero que pueda y achica los anteriores.
        for i in 0..cantidad {
            // Si ya tenía el foco lo agranda; `Esc` vuelve.
            apretar(d, [Char(char::from(b'4' + i as u8)), KeyCode::Esc]);
            if caso / 4_usize.pow(i as u32) % 4 < 3 {
                apretar(d, [Char('+')]);
                break;
            }
            apretar(d, [Char('-'); 3]);
        }
    }
}

fn con_paneles(cantidad: usize, limitaciones: Vec<Limitacion>) -> Dashboard {
    let mut d = recorrer(vec![Instantanea {
        componentes: con_muchos(8),
        limitaciones,
    }]);
    apretar(&mut d, [Char('d'), Char('d')]);
    apretar(&mut d, ('4'..='8').take(cantidad).map(Char));
    d
}

#[test]
fn las_vigas_cierran_con_cualquier_ancho_de_0_a_5_paneles() {
    for cantidad in 0..=5 {
        recorrer_anchos(&mut con_paneles(cantidad, vec![]), cantidad);
    }
}

#[test]
fn las_vigas_tambien_cierran_con_una_limitacion() {
    for cantidad in 0..=5 {
        let limitaciones = vec![Limitacion::driver_no_instalado()];
        recorrer_anchos(&mut con_paneles(cantidad, limitaciones), cantidad);
    }
}
