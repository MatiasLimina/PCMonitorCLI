//! Recordar el acomodo: el dashboard se cierra y se vuelve a abrir con el mismo guardado
//! en memoria.

mod comun;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use comun::{
    FuenteGuionada, HORA, NORMAL, apretar, con_muchos, disco, gpu, instantanea, paneles, pantalla,
    pc, ram, sensor,
};
use pcmonitor::dashboard::Dashboard;
use pcmonitor::fuente::{Componente, TipoDeSensor};
use pcmonitor::guardado::{ErrorAlGuardar, ErrorAlLeer, Guardado};
use ratatui::crossterm::event::KeyCode::{self, Char, Enter, Esc};

/// Lo que queda entre una apertura y otra.
#[derive(Default)]
struct Contenido {
    texto: Option<String>,
    error_al_leer: Option<ErrorAlLeer>,
    falla_al_guardar: bool,
    lecturas: usize,
    escrituras: usize,
}

#[derive(Clone, Default)]
struct EnMemoria(Rc<RefCell<Contenido>>);

impl Guardado for EnMemoria {
    fn leer(&mut self) -> Result<Option<String>, ErrorAlLeer> {
        let mut contenido = self.0.borrow_mut();
        contenido.lecturas += 1;
        contenido
            .error_al_leer
            .map_or(Ok(contenido.texto.clone()), Err)
    }

    fn guardar(&mut self, texto: &str) -> Result<(), ErrorAlGuardar> {
        let mut contenido = self.0.borrow_mut();
        contenido.escrituras += 1;
        if contenido.falla_al_guardar {
            return Err(ErrorAlGuardar);
        }
        contenido.texto = Some(texto.into());
        Ok(())
    }
}

impl EnMemoria {
    fn con(texto: impl Into<String>) -> Self {
        let guardado = Self::default();
        guardado.0.borrow_mut().texto = Some(texto.into());
        guardado
    }

    fn texto(&self) -> Option<String> {
        self.0.borrow().texto.clone()
    }

    fn escrituras(&self) -> usize {
        self.0.borrow().escrituras
    }

    /// Un dashboard nuevo, que ya mostró esas Instantáneas, una por segundo.
    fn abrir(&self, guion: impl IntoIterator<Item = Vec<Componente>>) -> Dashboard {
        self.abrir_con(None, guion)
    }

    fn abrir_con(
        &self,
        escenario: Option<String>,
        guion: impl IntoIterator<Item = Vec<Componente>>,
    ) -> Dashboard {
        let guion: Vec<_> = guion.into_iter().map(Some).collect();
        let segundos = guion.len() as u64;
        let mut d = self.lanzar(escenario, guion);
        let inicio = Instant::now();
        for segundo in 0..segundos {
            d.avanzar(inicio + Duration::from_secs(segundo)).unwrap();
        }
        d
    }

    /// Un dashboard nuevo, sin ninguna Instantánea. `None` es que tarda.
    fn lanzar(
        &self,
        escenario: Option<String>,
        guion: impl IntoIterator<Item = Option<Vec<Componente>>>,
    ) -> Dashboard {
        let guion = guion.into_iter().map(|c| c.map(|c| Ok(instantanea(c))));
        let fuente = Box::new(FuenteGuionada(guion.collect()));
        let guardado = Some(Box::new(self.clone()) as _);
        Dashboard::new(fuente, escenario, || HORA.into(), true, guardado)
    }
}

/// Los números de los paneles, en orden, con `►` en el enfocado.
fn numeros(d: &mut Dashboard) -> String {
    let paneles = paneles(d);
    let numeros = paneles.iter().map(|p| p.split(' ').next().unwrap());
    numeros.collect::<Vec<_>>().join(" ")
}

fn cabecera(d: &mut Dashboard) -> String {
    pantalla(d, 150, 40)[0].clone()
}

fn ver(d: &mut Dashboard) -> String {
    pantalla(d, 150, 40).join("\n")
}

/// Fija el Sensor que encuentra ese filtro, desde el explorador, y vuelve al tablero.
fn fijar(d: &mut Dashboard, filtro: &str) {
    apretar(d, [Char('/')]);
    apretar(d, filtro.chars().map(Char));
    apretar(d, [Enter, Char('p'), Esc]);
}

const ENTERA: KeyCode = Char('+');

#[test]
fn abre_con_los_paneles_el_orden_y_los_anchos_que_quedaron() {
    let guardado = EnMemoria::default();
    let mut d = guardado.abrir([con_muchos(5)]);
    apretar(&mut d, [Char('4'), Char('<'), ENTERA]);
    assert_eq!(numeros(&mut d), "1 ►4 2");
    let paneles_antes = pantalla(&mut d, 150, 40)[1..34].to_vec();
    drop(d);

    let mut d = guardado.abrir([con_muchos(5)]);

    apretar(&mut d, [Char('4')]);
    assert_eq!(numeros(&mut d), "1 ►4 2");
    assert_eq!(pantalla(&mut d, 150, 40)[1..34], paneles_antes);
}

#[test]
fn recuerda_los_sensores_fijados_tambien_los_de_la_ram() {
    let todo = || {
        let mut todo = pc(NORMAL, NORMAL);
        todo.extend(ram(54.0));
        todo
    };
    let guardado = EnMemoria::default();
    let mut d = guardado.abrir([todo()]);
    fijar(&mut d, "caliente");
    fijar(&mut d, "dimm");
    drop(d);

    let mut d = guardado.abrir([todo()]);

    assert_eq!(numeros(&mut d), "1 ►2 4");
    let pantalla = ver(&mut d);
    assert!(pantalla.contains("Punto caliente"), "{pantalla}");
    assert!(pantalla.contains("DIMM #1"), "{pantalla}");
}

#[test]
fn guarda_con_cada_cambio_y_nunca_lecturas() {
    let guardado = EnMemoria::default();
    let mut d = guardado.abrir([con_muchos(4), con_muchos(4)]);
    pantalla(&mut d, 150, 40);
    apretar(&mut d, [Enter, Esc, KeyCode::Tab]);
    assert_eq!(guardado.escrituras(), 0, "nadie cambió nada");

    // La GPU, que quedó enfocada, pasa a la derecha del CPU.
    apretar(&mut d, [Char('>')]);
    assert_eq!(guardado.escrituras(), 1);
    fijar(&mut d, "caliente");

    let esperado = concat!(
        r#"{"version":1,"paneles":["#,
        r#"{"componente":"AMD Ryzen 7 5700X","columnas":6},"#,
        r#"{"componente":"NVIDIA GeForce GTX 1650","columnas":4}],"#,
        r#""fijados":[{"componente":"NVIDIA GeForce GTX 1650","#,
        r#""sensor":"Temperatura/Punto caliente"}],"nivel":"completo"}"#,
    );
    assert_eq!(guardado.texto().unwrap(), esperado);
}

#[test]
fn tambien_guarda_lo_deshecho_y_el_acomodo_inicial() {
    let guardado = EnMemoria::default();
    let reabierto = || numeros(&mut guardado.abrir([con_muchos(5)]));
    let mut d = guardado.abrir([con_muchos(5)]);
    apretar(&mut d, [Char('4'), Char('5')]);
    assert_eq!(reabierto(), "1 ►2 4 5");
    apretar(&mut d, [Char('u')]);
    assert_eq!(reabierto(), "1 ►2 4");
    apretar(&mut d, [Char('R')]);
    assert_eq!(reabierto(), "1 ►2");
}

#[test]
fn un_tablero_vaciado_abre_vacio() {
    let guardado = EnMemoria::default();
    let mut d = guardado.abrir([con_muchos(3)]);
    apretar(&mut d, [Char('d'), Char('d')]);

    let mut d = guardado.abrir([con_muchos(3), con_muchos(3)]);

    assert!(ver(&mut d).contains("El tablero está vacío"));
}

/// Lo mismo que `documento` sin paneles ni fijados, con estos Sensores en las cifras.
fn con_cifras(cifras: &[(&str, &str)]) -> String {
    let fijados = documento(&[], cifras);
    fijados.replacen(r#""fijados":"#, r#""fijados":[],"cifras":"#, 1)
}

/// Un guardado con estos paneles, cada uno con su ancho, y estos fijados.
fn documento(paneles: &[(&str, u16)], fijados: &[(&str, &str)]) -> String {
    let paneles = paneles
        .iter()
        .map(|(id, columnas)| format!(r#"{{"componente":"{id}","columnas":{columnas}}}"#));
    let fijados = fijados
        .iter()
        .map(|(id, sensor)| format!(r#"{{"componente":"{id}","sensor":"{sensor}"}}"#));
    let juntar = |partes: Vec<String>| partes.join(",");
    format!(
        r#"{{"version":1,"paneles":[{}],"fijados":[{}],"nivel":"completo"}}"#,
        juntar(paneles.collect()),
        juntar(fijados.collect())
    )
}

const GPU: &str = "NVIDIA GeForce GTX 1650";
const CPU: &str = "AMD Ryzen 7 5700X";
const PLACA: &str = "Placa madre B550";
const DANADO: &str = "El acomodo guardado está dañado: abre el inicial";

#[test]
fn lo_que_no_sirve_abre_el_inicial_avisa_y_se_reemplaza_con_el_proximo_cambio() {
    let largo = "x".repeat(257);
    let ids: Vec<_> = (0..257).map(|n| format!("id {n}")).collect();
    let paneles = |cantidad| ids[..cantidad].iter().map(|id| (id.as_str(), 4));
    let fijados = |cantidad| ids[..cantidad].iter().map(|id| ("disco", id.as_str()));
    let casos = [
        ("vacío", String::new()),
        ("no es JSON", "acomodo".into()),
        ("otra forma", "[1, 2]".into()),
        ("cortado", documento(&[(GPU, 4)], &[])[..40].into()),
        ("sin versión", r#"{"paneles":[],"fijados":[]}"#.into()),
        (
            "versión 0",
            r#"{"version":0,"paneles":[],"fijados":[]}"#.into(),
        ),
        ("sin fijados", r#"{"version":1,"paneles":[]}"#.into()),
        ("ancho raro", documento(&[(GPU, 4), (CPU, 5)], &[])),
        ("ancho enorme", documento(&[(GPU, 65535)], &[])),
        ("panel repetido", documento(&[(GPU, 4), (GPU, 6)], &[])),
        ("fijado repetido", documento(&[], &[(GPU, "a"), (CPU, "a")])),
        ("id vacío", documento(&[("", 4)], &[])),
        ("id largo", documento(&[(&largo, 4)], &[])),
        ("sensor vacío", documento(&[], &[(GPU, "")])),
        ("control", documento(&[(r"\u001b[31m", 4)], &[])),
        (
            "muchos paneles",
            documento(&paneles(65).collect::<Vec<_>>(), &[]),
        ),
        (
            "muchos fijados",
            documento(&[], &fijados(257).collect::<Vec<_>>()),
        ),
        (
            "cifras de otra forma",
            con_cifras(&[]).replace("\"cifras\":[]", "\"cifras\":7"),
        ),
        ("cifra repetida", con_cifras(&[(GPU, "a"), (GPU, "b")])),
        ("cifra vacía", con_cifras(&[(GPU, "")])),
        ("cifra sin Componente", con_cifras(&[("", "a")])),
        ("cifra larga", con_cifras(&[(GPU, &largo)])),
        ("cifra con control", con_cifras(&[(GPU, r"\u001b[31m")])),
        ("muchas cifras", {
            let cifras = ids[..65].iter().map(|id| (id.as_str(), "a"));
            con_cifras(&cifras.collect::<Vec<_>>())
        }),
        ("grande", documento(&[(GPU, 12)], &[]) + &" ".repeat(32768)),
    ];
    for (caso, texto) in casos {
        let guardado = EnMemoria::con(texto);
        let mut d = guardado.abrir([con_muchos(4)]);
        assert_eq!(numeros(&mut d), "1 ►2", "{caso}");
        let filas = cabecera(&mut d);
        assert!(filas.ends_with(DANADO), "{caso}: {filas}");
        assert_eq!(guardado.escrituras(), 0, "{caso}");

        apretar(&mut d, [Char('4')]);
        let mut d = guardado.abrir([con_muchos(4)]);
        assert_eq!(numeros(&mut d), "1 ►2 4", "{caso}");
        assert!(!cabecera(&mut d).contains("dañado"), "{caso}");
    }
}

#[test]
fn lo_que_esta_justo_en_el_limite_sirve() {
    let largo = "ñ".repeat(256);
    let ids: Vec<_> = (0..256).map(|n| format!("id {n}")).collect();
    let mut paneles = vec![(GPU, 12), (largo.as_str(), 8)];
    paneles.extend(ids[..62].iter().map(|id| (id.as_str(), 4)));
    let fijados: Vec<_> = ids.iter().map(|id| ("disco", id.as_str())).collect();
    let mut texto = documento(&paneles, &fijados);
    texto += &" ".repeat(32768 - texto.encode_utf16().count());

    let mut d = EnMemoria::con(texto).abrir([con_muchos(4)]);

    assert_eq!(numeros(&mut d), "►1");
    assert!(!cabecera(&mut d).contains("acomodo"));
}

#[test]
fn ignora_los_campos_que_no_conoce() {
    let texto = documento(&[(CPU, 8)], &[]).replacen('{', r#"{"caracteres":"ascii","#, 1);
    let mut d = EnMemoria::con(texto).abrir([con_muchos(4)]);
    assert_eq!(numeros(&mut d), "►2");
}

#[test]
fn no_pisa_lo_que_quizas_sirve() {
    let nuevo = r#"{"version":2,"tableros":[]}"#;
    let mas_nuevo = EnMemoria::con(nuevo);
    let sin_acceso = EnMemoria::con(nuevo);
    sin_acceso.0.borrow_mut().error_al_leer = Some(ErrorAlLeer::Inaccesible);
    for (guardado, aviso) in [
        (
            mas_nuevo,
            "El acomodo es de una versión más nueva: no se guardan cambios",
        ),
        (
            sin_acceso,
            "No se pudo leer el acomodo guardado: no se guardan cambios",
        ),
    ] {
        let mut d = guardado.abrir([con_muchos(4)]);
        assert!(cabecera(&mut d).ends_with(aviso));
        apretar(&mut d, [Char('4'), Char('R')]);
        assert_eq!(numeros(&mut d), "1 ►2");
        assert_eq!(guardado.escrituras(), 0);
        assert_eq!(guardado.texto().unwrap(), nuevo);
    }
}

#[test]
fn el_aviso_espera_a_que_se_vea_el_tablero() {
    // El primer pedido puede tardar más de lo que dura un aviso.
    let guion = [None, None, Some(con_muchos(4))];
    let mut d = EnMemoria::con("roto").lanzar(None, guion);
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    apretar(&mut d, [Char('2')]);
    d.avanzar(inicio + Duration::from_secs(5)).unwrap();
    d.avanzar(inicio + Duration::from_secs(10)).unwrap();
    assert!(cabecera(&mut d).ends_with(DANADO));
}

#[test]
fn si_falla_al_guardar_avisa_sigue_y_reintenta_con_el_proximo_cambio() {
    let guardado = EnMemoria::default();
    guardado.0.borrow_mut().falla_al_guardar = true;
    let mut d = guardado.abrir([con_muchos(5)]);
    apretar(&mut d, [Char('4')]);
    let aviso = "No se pudo guardar el acomodo: se pierde al cerrar";
    assert!(cabecera(&mut d).ends_with(aviso));
    assert_eq!(numeros(&mut d), "1 2 ►4");

    // Cambiar el foco no es un cambio: no insiste.
    apretar(&mut d, [KeyCode::Tab]);
    assert_eq!(guardado.escrituras(), 1);

    guardado.0.borrow_mut().falla_al_guardar = false;
    apretar(&mut d, [Char('5')]);
    assert!(!cabecera(&mut d).contains(aviso));
    assert_eq!(numeros(&mut guardado.abrir([con_muchos(5)])), "1 ►2 4 5");
}

/// GPU, CPU y placa, más esos discos.
fn con_discos(discos: &[&str]) -> Vec<Componente> {
    let mut componentes = pc(NORMAL, NORMAL);
    componentes.extend(discos.iter().map(|nombre| disco(nombre, 30.0)));
    componentes
}

/// Los nombres de los paneles, en orden, sin el número ni la clase.
fn nombres(d: &mut Dashboard) -> Vec<String> {
    let nombre = |panel: String| {
        let (_, nombre) = panel.split_once(' ').unwrap();
        nombre.split("  ").next().unwrap().trim().to_string()
    };
    paneles(d).into_iter().map(nombre).collect()
}

#[test]
fn el_ausente_no_ocupa_lugar_se_conserva_y_vuelve_al_suyo() {
    let texto = documento(&[(GPU, 4), ("USB", 6), (CPU, 4), ("Viejo", 8)], &[]);
    let guardado = EnMemoria::con(texto);
    let mut d = guardado.abrir([con_discos(&["Otro"]), con_discos(&["Otro", "USB"])]);
    assert_eq!(nombres(&mut d), [GPU, "USB", CPU], "llegó después");

    // Con un cambio mientras no está.
    let mut d = guardado.abrir([con_discos(&["Otro"])]);
    assert_eq!(nombres(&mut d), [GPU, CPU]);
    apretar(&mut d, [ENTERA]);
    let texto = documento(&[(GPU, 4), ("USB", 6), (CPU, 6), ("Viejo", 8)], &[]);
    assert_eq!(guardado.texto().unwrap(), texto);
    // Lo que se suma va al final de lo que se ve.
    apretar(&mut d, [Char('4')]);
    drop(d);

    let mut d = guardado.abrir([con_discos(&["USB"])]);
    assert_eq!(nombres(&mut d), [GPU, "USB", CPU]);
    let mut d = guardado.abrir([con_discos(&["USB", "Otro"])]);
    assert_eq!(nombres(&mut d), [GPU, "USB", CPU, "Otro"]);
}

#[test]
fn al_quitar_un_panel_el_ausente_sigue_entre_los_mismos() {
    let texto = documento(&[(GPU, 4), (PLACA, 4), ("USB", 4), (CPU, 4)], &[]);
    let guardado = EnMemoria::con(texto);
    let mut d = guardado.abrir([con_discos(&[])]);
    apretar(&mut d, [Char('1'), Char('d')]);
    let queda = documento(&[(PLACA, 4), ("USB", 4), (CPU, 4)], &[]);
    assert_eq!(guardado.texto().unwrap(), queda);
}

#[test]
fn el_que_vuelve_no_se_lleva_el_foco() {
    let texto = documento(&[("USB", 4), (GPU, 4), (CPU, 4)], &[]);
    let guion = [con_discos(&[]), con_discos(&["USB"])];
    let mut d = EnMemoria::con(texto).abrir(guion);
    assert_eq!(numeros(&mut d), "4 1 ►2");
}

#[test]
fn el_que_vuelve_sin_que_haya_alto_recupera_su_lugar_igual() {
    let discos: Vec<_> = (4..=7).map(|n| format!("Disco {n}")).collect();
    let mut paneles: Vec<_> = discos.iter().map(|id| (id.as_str(), 12)).collect();
    paneles.insert(0, ("USB", 12));
    let guardado = EnMemoria::con(documento(&paneles, &[]));
    let sin = con_muchos(7);
    let mut con = sin.clone();
    con.push(disco("USB", 30.0));

    let mut d = guardado.lanzar(None, [sin, con].map(Some));
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    pantalla(&mut d, 80, 24);
    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    // El foco no se mueve.
    let filas = pantalla(&mut d, 80, 24).join("\n");
    assert!(filas.contains("►4 Disco 4"), "{filas}");
    apretar(&mut d, [KeyCode::Up]);
    let filas = pantalla(&mut d, 80, 24).join("\n");
    assert!(filas.contains("►8 USB"), "{filas}");
    assert_eq!(guardado.escrituras(), 0);
}

/// Lo guardado puede tener un Sensor en el panel de otro Componente: ahí no aparece nunca.
#[test]
fn si_fijan_a_mano_uno_que_esperaba_en_otro_panel_no_queda_dos_veces() {
    let texto = documento(&[(GPU, 12)], &[("Disco 4", "Otro/extra")]);
    let guardado = EnMemoria::con(texto);
    let mut componentes = con_muchos(4);
    let gpu = componentes.iter_mut().find(|c| c.nombre == GPU).unwrap();
    let extra = sensor("extra", TipoDeSensor::Otro, Some(1.0));
    gpu.sensores.push(extra);
    let mut d = guardado.abrir([componentes]);

    fijar(&mut d, "extra");

    let queda = documento(&[(GPU, 12)], &[(GPU, "Otro/extra")]);
    assert_eq!(guardado.texto().unwrap(), queda);
}

#[test]
fn un_fijado_que_no_esta_se_conserva_y_vuelve_a_su_lugar() {
    let con = |sensores: &[&str]| {
        let sensores = sensores.iter();
        let sensores = sensores.map(|nombre| sensor(nombre, TipoDeSensor::Otro, Some(1.0)));
        let mut gpu = gpu(NORMAL);
        gpu.sensores.extend(sensores);
        vec![gpu]
    };
    let fijados = [(GPU, "Otro/A"), (GPU, "Otro/B"), (GPU, "Otro/C")];
    let guardado = EnMemoria::con(documento(&[(GPU, 12)], &fijados));
    let renglones = |d: &mut Dashboard| -> Vec<String> {
        let filas = pantalla(d, 150, 40)[1..34].to_vec();
        let filas = filas.iter().map(|fila| fila.trim_matches(['┃', ' ']));
        let nombre = |fila: &str| fila.split(' ').next().unwrap().to_string();
        filas
            .map(nombre)
            .filter(|n| ["A", "B", "C"].contains(&n.as_str()))
            .collect()
    };
    let mut d = guardado.abrir([con(&["A", "C"])]);
    assert_eq!(renglones(&mut d), ["A", "C"]);

    // Al soltar otro, sigue en su lugar.
    fijar(&mut d, "otro a");
    let quedan = documento(&[(GPU, 12)], &fijados[1..]);
    let texto = guardado.texto().unwrap();
    assert_eq!(texto, quedan);

    let mut d = guardado.abrir([con(&["A", "C"]), con(&["A", "B", "C"])]);
    assert_eq!(renglones(&mut d), ["B", "C"]);
}

#[test]
fn un_fijado_de_otro_componente_no_se_adivina() {
    let texto = documento(
        &[(GPU, 4), (CPU, 6)],
        &[(CPU, "Temperatura/Punto caliente")],
    );
    let guardado = EnMemoria::con(texto);
    let mut d = guardado.abrir([con_muchos(4)]);
    assert!(!ver(&mut d).contains("Punto caliente"));
    apretar(&mut d, [Char('+')]);
    assert!(guardado.texto().unwrap().contains("Punto caliente"));
}

#[test]
fn r_mayuscula_olvida_tambien_lo_ausente_y_u_lo_recupera() {
    let texto = documento(&[(GPU, 4), ("USB", 6), (CPU, 6)], &[]);
    let guardado = EnMemoria::con(texto.clone());
    let mut d = guardado.abrir([con_muchos(4)]);
    // Se ve como el inicial, pero no lo es.
    apretar(&mut d, [Char('R')]);
    assert!(!guardado.texto().unwrap().contains("USB"));
    apretar(&mut d, [Char('u')]);
    assert_eq!(guardado.texto().unwrap(), texto);
}

#[test]
fn lo_del_inicial_que_aparece_despues_de_un_cambio_tambien_se_guarda() {
    let sin_cpu = vec![gpu(NORMAL), disco("Disco", 30.0)];
    let mut todo = pc(NORMAL, NORMAL);
    todo.push(disco("Disco", 30.0));
    let guardado = EnMemoria::default();
    let mut d = guardado.lanzar(None, [sin_cpu, todo.clone()].map(Some));
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    apretar(&mut d, [Char('2')]);
    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    drop(d);

    assert_eq!(nombres(&mut guardado.abrir([todo])), [GPU, "Disco", CPU]);
}

#[test]
fn con_datos_falsos_no_lee_ni_escribe() {
    let guardado = EnMemoria::con(documento(&[(CPU, 12)], &[]));
    let mut d = guardado.abrir_con(Some("prueba".into()), [con_muchos(5)]);
    assert_eq!(numeros(&mut d), "1 ►2");
    apretar(&mut d, [Char('4'), Char('u'), Char('R'), Char('g')]);
    let contenido = guardado.0.borrow();
    assert_eq!((contenido.lecturas, contenido.escrituras), (0, 0));
}

#[test]
fn hasta_la_primera_instantanea_no_se_acomoda_nada() {
    let texto = documento(&[(CPU, 12), ("USB", 4)], &[]);
    let guardado = EnMemoria::con(texto.clone());
    let mut d = guardado.lanzar(None, [None, Some(con_muchos(4))]);
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    apretar(&mut d, "Rdun+-<>".chars().map(Char));
    assert_eq!(guardado.escrituras(), 0);

    d.avanzar(inicio + Duration::from_secs(1)).unwrap();
    assert_eq!(numeros(&mut d), "►2");
    assert_eq!(guardado.texto().unwrap(), texto);
}

#[test]
fn un_acomodo_que_no_entra_abre_completo_y_el_tamano_no_cambia_lo_guardado() {
    let discos: Vec<_> = (4..=12).map(|n| format!("Disco {n}")).collect();
    let paneles: Vec<_> = discos.iter().map(|id| (id.as_str(), 4)).collect();
    let texto = documento(&paneles, &[]);
    let guardado = EnMemoria::con(texto.clone());
    let mut d = guardado.lanzar(None, [con_muchos(12), con_muchos(12)].map(Some));
    let inicio = Instant::now();
    // La ventana ya es chica antes de la primera Instantánea.
    pantalla(&mut d, 40, 12);
    d.avanzar(inicio).unwrap();
    for (ancho, alto) in [(40, 12), (80, 24), (20, 5), (1, 1), (120, 34)] {
        pantalla(&mut d, ancho, alto);
        apretar(&mut d, [KeyCode::Tab]);
    }
    pantalla(&mut d, 40, 12);
    d.avanzar(inicio + Duration::from_secs(1)).unwrap();

    let esperado: Vec<_> = discos.iter().map(String::as_str).collect();
    assert_eq!(nombres(&mut d), esperado);
    assert_eq!(guardado.escrituras(), 0);

    // El primer cambio en una ventana chica guarda los anchos elegidos, no los dibujados.
    pantalla(&mut d, 40, 12);
    apretar(&mut d, [Char('d')]);
    let queda: Vec<_> = paneles
        .iter()
        .copied()
        .filter(|p| p.0 != "Disco 9")
        .collect();
    assert_eq!(guardado.texto().unwrap(), documento(&queda, &[]));
}

/// En qué nivel de caracteres está, por la viga de arriba del tablero.
fn nivel(d: &mut Dashboard) -> &'static str {
    let viga = pantalla(d, 150, 40)[1].clone();
    match viga.chars().next_back() {
        Some('┓') => "completo",
        Some('▄') => "bloques",
        Some('+') => "ascii",
        otro => panic!("{otro:?} no es una esquina: {viga}"),
    }
}

#[test]
fn recuerda_el_nivel_de_caracteres_junto_al_acomodo() {
    let guardado = EnMemoria::default();
    let mut d = guardado.abrir([con_muchos(5)]);
    apretar(&mut d, [Char('4')]);
    for esperado in ["bloques", "ascii", "completo"] {
        apretar(&mut d, [Char('g')]);
        d = guardado.abrir([con_muchos(5)]);
        assert_eq!(nivel(&mut d), esperado);
        assert!(!cabecera(&mut d).contains("Caracteres"));
    }
    assert_eq!(paneles(&mut d).len(), 3);
}

#[test]
fn un_guardado_sin_nivel_abre_con_el_completo_y_su_acomodo() {
    let sin_nivel = r#"{"version":1,"paneles":[{"componente":"NVIDIA GeForce GTX 1650","columnas":8}],"fijados":[]}"#;
    let guardado = EnMemoria::con(sin_nivel);
    let mut d = guardado.abrir([pc(NORMAL, NORMAL)]);
    assert_eq!(numeros(&mut d), "►1");
    assert_eq!(nivel(&mut d), "completo");
    assert!(!cabecera(&mut d).contains("dañado"));

    apretar(&mut d, [Char('g')]);
    let mut d = guardado.abrir([pc(NORMAL, NORMAL)]);
    assert_eq!(nivel(&mut d), "bloques");
    apretar(&mut d, [Char('g'), Char('g')]);
    assert_eq!(numeros(&mut d), "►1");
}

#[test]
fn un_nivel_que_no_existe_es_un_guardado_danado() {
    let raro = documento(&[], &[]).replace("completo", "braille");
    let mut d = EnMemoria::con(raro).abrir([pc(NORMAL, NORMAL)]);
    assert!(cabecera(&mut d).contains("dañado"));
    assert_eq!(nivel(&mut d), "completo");
    assert_eq!(paneles(&mut d).len(), 2);
}

#[test]
fn el_acomodo_inicial_y_deshacer_no_cambian_el_nivel() {
    let guardado = EnMemoria::default();
    let mut d = guardado.abrir([pc(NORMAL, NORMAL)]);
    apretar(
        &mut d,
        [Char('d'), Char('g'), Char('R'), Char('u'), Char('R')],
    );
    assert_eq!(nivel(&mut d), "bloques");
    assert_eq!(nivel(&mut guardado.abrir([pc(NORMAL, NORMAL)])), "bloques");
}

#[test]
fn el_nivel_elegido_mientras_lee_se_ve_ya_y_se_guarda_despues() {
    let guardado = EnMemoria::con(documento(&[("NVIDIA GeForce GTX 1650", 12)], &[]));
    let mut d = guardado.lanzar(None, [None, Some(pc(NORMAL, NORMAL))]);
    let inicio = Instant::now();
    d.avanzar(inicio).unwrap();
    apretar(&mut d, [Char('g')]);
    assert!(cabecera(&mut d).contains("en bloques"));
    assert_eq!(guardado.escrituras(), 0);

    d.avanzar(inicio + Duration::from_millis(50)).unwrap();
    assert_eq!(guardado.escrituras(), 1);
    let mut d = guardado.abrir([pc(NORMAL, NORMAL)]);
    assert_eq!(nivel(&mut d), "bloques");
    apretar(&mut d, [Char('g'), Char('g')]);
    assert_eq!(numeros(&mut d), "►1");
}

#[test]
fn si_no_se_puede_guardar_el_nivel_avisa_y_lo_cambia_igual() {
    let guardado = EnMemoria::default();
    guardado.0.borrow_mut().falla_al_guardar = true;
    let mut d = guardado.abrir([pc(NORMAL, NORMAL)]);
    apretar(&mut d, [Char('g')]);
    assert!(cabecera(&mut d).contains("No se pudo guardar"));
    assert_eq!(nivel(&mut d), "bloques");
}

#[test]
fn cambiar_solo_el_nivel_no_congela_el_acomodo_inicial() {
    let sin_gpu = || comun::cpu(NORMAL).to_vec();
    let guardado = EnMemoria::default();
    let mut d = guardado.abrir([sin_gpu()]);
    apretar(&mut d, [Char('g')]);
    // Lo sigue siendo aunque se cierre y se abra varias veces.
    apretar(&mut guardado.abrir([sin_gpu()]), [Char('g'), Char('g')]);

    let mut d = guardado.abrir([pc(NORMAL, NORMAL)]);
    assert_eq!(nivel(&mut d), "completo");
    assert_eq!(numeros(&mut d), "1 ►2");

    // Desde que lo acomoda el usuario, vuelve como lo dejó.
    apretar(&mut d, [Char('d'), Char('g'), Char('g'), Char('g')]);
    for _ in 0..2 {
        let mut d = guardado.abrir([pc(NORMAL, NORMAL)]);
        assert_eq!(numeros(&mut d), "►1");
        apretar(&mut d, [Char('g'), Char('g'), Char('g')]);
    }
}

/// Pone el punto caliente en la cifra de la GPU, y vuelve al tablero.
fn elegir_punto_caliente(d: &mut Dashboard) {
    apretar(d, [Char('1'), Enter, Char('s')]);
    apretar(d, [KeyCode::Down, KeyCode::Down, KeyCode::Down, Enter, Esc]);
}

fn sin_punto_caliente() -> Vec<Componente> {
    let mut componentes = con_muchos(4);
    componentes[2].sensores.remove(1);
    componentes
}

#[test]
fn recuerda_la_cifra_elegida_y_que_se_volvio_a_la_de_siempre() {
    let guardado = EnMemoria::default();
    let mut d = guardado.abrir([con_muchos(4)]);
    elegir_punto_caliente(&mut d);
    assert_eq!(guardado.escrituras(), 1);
    let esperado = concat!(
        r#""cifras":[{"componente":"NVIDIA GeForce GTX 1650","#,
        r#""sensor":"Temperatura/Punto caliente"}],"nivel":"completo"}"#,
    );
    let texto = guardado.texto().unwrap();
    assert!(texto.ends_with(esperado), "{texto}");

    let mut d = guardado.abrir([con_muchos(4)]);
    let pantalla = ver(&mut d);
    assert!(
        pantalla.contains("Temperatura Punto caliente"),
        "{pantalla}"
    );
    apretar(&mut d, [Char('1'), Enter, Char('0')]);
    assert!(!guardado.texto().unwrap().contains("cifras"));
    assert!(!ver(&mut guardado.abrir([con_muchos(4)])).contains("Punto caliente"));
}

#[test]
fn si_el_sensor_elegido_no_esta_al_abrir_se_ve_la_raya_hasta_que_vuelve() {
    let guardado = EnMemoria::default();
    elegir_punto_caliente(&mut guardado.abrir([con_muchos(4)]));

    let mut d = guardado.abrir([sin_punto_caliente()]);
    let filas = ver(&mut d);
    assert!(filas.contains("Sensor elegido"), "{filas}");
    assert!(filas.contains("—  sin Lectura"), "{filas}");
    apretar(&mut d, [Char('1'), Enter]);
    let filas = ver(&mut d);
    assert!(filas.contains("Sensor elegido"), "{filas}");
    assert!(filas.contains("—  sin Lectura"), "{filas}");
    assert!(
        filas.contains("0 vuelve a los datos por defecto"),
        "{filas}"
    );
    // Todavía no se sabe qué fijar.
    apretar(&mut d, [Char('p'), Esc]);
    assert_eq!(guardado.escrituras(), 1);
    for (ancho, alto) in [
        (119, 34),
        (80, 24),
        (60, 12),
        (34, 6),
        (30, 2),
        (30, 1),
        (3, 1),
    ] {
        pantalla(&mut d, ancho, alto);
    }

    let mut d = guardado.abrir([sin_punto_caliente(), con_muchos(4)]);
    let filas = ver(&mut d);
    assert!(filas.contains("Temperatura Punto caliente"), "{filas}");
}

#[test]
fn la_cifra_de_un_componente_que_no_esta_espera_y_se_conserva() {
    let guardado = EnMemoria::default();
    elegir_punto_caliente(&mut guardado.abrir([con_muchos(4)]));

    let sin_gpu = || {
        let mut componentes = con_muchos(4);
        componentes.remove(2);
        componentes
    };
    let mut d = guardado.abrir([sin_gpu()]);
    apretar(&mut d, [Char('+')]);
    assert!(guardado.texto().unwrap().contains("Punto caliente"));
    let mut d = guardado.abrir([sin_gpu(), con_muchos(4)]);
    let filas = ver(&mut d);
    assert!(filas.contains("Temperatura Punto caliente"), "{filas}");

    // `R` olvida también la que espera.
    apretar(&mut guardado.abrir([sin_gpu()]), [Char('R')]);
    assert!(!guardado.texto().unwrap().contains("Punto caliente"));
}

#[test]
fn una_cifra_de_otro_componente_no_se_adivina() {
    let texto = con_cifras(&[(CPU, "Temperatura/Punto caliente")]);
    let mut d = EnMemoria::con(texto).abrir([con_muchos(4)]);
    apretar(&mut d, [Char('2')]);
    let filas = ver(&mut d);
    assert!(filas.contains("Sensor elegido"), "{filas}");
    assert!(!filas.contains("Punto caliente"), "{filas}");
}
