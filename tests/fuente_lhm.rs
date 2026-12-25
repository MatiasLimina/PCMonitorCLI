//! Segundo punto de prueba de la spec: la Fuente real contra un auxiliar de
//! mentira, que corre como proceso de verdad. Ver `examples/auxiliar_de_mentira.rs`.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use pcmonitor::fuente::{Componente, FuenteDeSensores, Id, TipoDeSensor};
use pcmonitor::fuente_lhm::FuenteLhm;

/// Una carpeta como la de la app instalada. Se borra al terminar el test.
struct Instalacion(PathBuf);

impl Instalacion {
    fn sin_auxiliar() -> Self {
        static CANTIDAD: AtomicUsize = AtomicUsize::new(0);
        let numero = CANTIDAD.fetch_add(1, Ordering::Relaxed);
        let nombre = format!("pcmonitor-test-{}-{numero}", std::process::id());
        let carpeta = std::env::temp_dir().join(nombre);
        fs::create_dir_all(&carpeta).unwrap();
        Self(carpeta)
    }

    /// Con el auxiliar de mentira, que responde una línea del guion por pedido.
    fn con_guion(guion: &[&str]) -> Self {
        let instalacion = Self::sin_auxiliar();
        let auxiliar = instalacion.auxiliar();
        fs::create_dir(auxiliar.parent().unwrap()).unwrap();
        fs::copy(auxiliar_de_mentira(), &auxiliar).unwrap();
        fs::write(auxiliar.with_file_name("guion.txt"), guion.join("\n")).unwrap();
        instalacion
    }

    fn auxiliar(&self) -> PathBuf {
        self.0.join("auxiliar").join("pcmonitor-auxiliar.exe")
    }

    fn fuente(&self) -> FuenteLhm {
        FuenteLhm::lanzar(&self.0).unwrap()
    }
}

impl Drop for Instalacion {
    fn drop(&mut self) {
        let _ = insistir(|| fs::remove_dir_all(&self.0));
    }
}

/// Windows no deja borrar el ejecutable de un proceso que está corriendo, y uno
/// que se está cerrando tarda un momento en soltarlo.
fn insistir(borrar: impl Fn() -> io::Result<()>) -> io::Result<()> {
    let limite = Instant::now() + Duration::from_secs(5);
    loop {
        let resultado = borrar();
        if resultado.is_ok() || Instant::now() >= limite {
            return resultado;
        }
        thread::sleep(Duration::from_millis(20));
    }
}

fn auxiliar_de_mentira() -> PathBuf {
    // Está en `target/<perfil>/examples`; los tests, más adentro del mismo perfil.
    let test = std::env::current_exe().unwrap();
    test.ancestors()
        .map(|carpeta| carpeta.join("examples").join("auxiliar_de_mentira.exe"))
        .find(|ruta| ruta.exists())
        .expect("falta compilar el auxiliar de mentira: cargo build --examples")
}

/// Un Componente sin subcomponentes, como lo escribe el auxiliar.
fn componente_json(sensores: &str) -> String {
    format!(
        r#"{{"identificador":"/x/0","nombre":"X","sensores":[{sensores}],"subcomponentes":[]}}"#
    )
}

/// Los Sensores de la primera Instantánea de un auxiliar con un solo Componente.
fn sensores(sensores: &str) -> Vec<pcmonitor::fuente::Sensor> {
    let respuesta = format!(r#"{{"componentes":[{}]}}"#, componente_json(sensores));
    let instalacion = Instalacion::con_guion(&[&respuesta]);
    let instantanea = instalacion.fuente().instantanea().unwrap();
    instantanea.componentes.into_iter().next().unwrap().sensores
}

#[test]
fn la_respuesta_del_auxiliar_se_traduce_a_una_instantanea() {
    let respuesta = r#"{"componentes":[{"identificador":"/motherboard","nombre":"Placa","sensores":[],"subcomponentes":[{"identificador":"/lpc/it8688e/0","nombre":"ITE IT8688E","sensores":[{"identificador":"/lpc/it8688e/0/temperature/0","nombre":"Módulo","tipo":"Temperature","valor":36.5},{"identificador":"/lpc/it8688e/0/control/0","nombre":"CPU Fan","tipo":"Control","valor":null}],"subcomponentes":[]}]},{"identificador":"/ram","nombre":"Total Memory","sensores":[],"subcomponentes":[]}]}"#;
    let instalacion = Instalacion::con_guion(&[respuesta]);

    let instantanea = instalacion.fuente().instantanea().unwrap();

    assert!(instantanea.limitaciones.is_empty());
    let nombres = |componentes: &[Componente]| -> Vec<String> {
        componentes.iter().map(|c| c.nombre.clone()).collect()
    };
    assert_eq!(nombres(&instantanea.componentes), ["Placa", "Total Memory"]);
    let hijos = &instantanea.componentes[0].subcomponentes;
    assert_eq!(nombres(hijos), ["ITE IT8688E"]);
    let sensores = hijos[0].sensores.iter();
    assert_eq!(
        sensores
            .map(|s| (s.nombre.as_str(), s.tipo, s.lectura))
            .collect::<Vec<_>>(),
        [
            ("Módulo", TipoDeSensor::Temperatura, Some(36.5)),
            ("CPU Fan", TipoDeSensor::ControlDeVentilador, None),
        ]
    );
}

#[test]
fn cada_pedido_trae_las_lecturas_de_ese_momento() {
    let con_valor = |valor: &str| {
        let total = format!(
            r#"{{"identificador":"/x/0/load/0","nombre":"Total","tipo":"Load","valor":{valor}}}"#
        );
        format!(r#"{{"componentes":[{}]}}"#, componente_json(&total))
    };
    let instalacion = Instalacion::con_guion(&[&con_valor("10"), &con_valor("20")]);
    let mut fuente = instalacion.fuente();

    let mut lectura = || fuente.instantanea().unwrap().componentes[0].sensores[0].lectura;

    assert_eq!([lectura(), lectura()], [Some(10.0), Some(20.0)]);
}

#[test]
fn cada_tipo_de_lhm_pasa_al_tipo_de_sensor_que_le_toca_con_su_unidad() {
    // El valor en la unidad de LHM y lo que tiene que leer el usuario.
    let casos = [
        ("Temperature", "36.5", "Temperatura", "36.5 °C"),
        ("Power", "88", "Consumo", "88.0 W"),
        ("Fan", "1200", "Ventilador", "1200 RPM"),
        ("Control", "40", "Control de ventilador", "40 %"),
        ("Load", "12.5", "Carga", "12.5 %"),
        ("Clock", "3600", "Reloj", "3600 MHz"),
        ("Voltage", "1.25", "Voltaje", "1.250 V"),
        ("Current", "8.5", "Corriente", "8.5 A"),
        ("Data", "16", "Datos", "16.0 GB"),
        // En MB.
        ("SmallData", "1536", "Datos", "1.5 GB"),
        // En bytes por segundo.
        ("Throughput", "2621440", "Throughput", "2.5 MB/s"),
        // En segundos.
        ("TimeSpan", "7200", "Tiempo", "2 h"),
        ("Timing", "14", "Timing", "14"),
        ("Level", "98", "Nivel", "98 %"),
        ("Factor", "36.25", "Otro", "36.25"),
        ("Frequency", "50", "Otro", "50.00"),
        ("Un tipo nuevo", "7", "Otro", "7.00"),
    ];
    let json = casos.map(|(tipo, valor, ..)| {
        format!(r#"{{"identificador":"/x/{tipo}","nombre":"S","tipo":"{tipo}","valor":{valor}}}"#)
    });

    let sensores = sensores(&json.join(","));

    assert_eq!(sensores.len(), casos.len());
    for (sensor, (tipo_lhm, _, tipo, texto)) in sensores.iter().zip(casos) {
        assert_eq!(sensor.tipo.nombre(), tipo, "{tipo_lhm}");
        let lectura = sensor.lectura.unwrap();
        assert_eq!(sensor.tipo.formatear(lectura), texto, "{tipo_lhm}");
    }
}

fn ids(componentes: &[Componente]) -> Vec<Id> {
    componentes
        .iter()
        .flat_map(|c| {
            let propios = std::iter::once(&c.id).chain(c.sensores.iter().map(|s| &s.id));
            propios.cloned().chain(ids(&c.subcomponentes))
        })
        .collect()
}

#[test]
fn los_ids_son_unicos_y_estables_aunque_lhm_repita_identificadores() {
    let con_sensores = |sensores: &[(&str, &str)]| {
        let sensores = sensores.iter().map(|(id, nombre)| {
            format!(r#"{{"identificador":"{id}","nombre":"{nombre}","tipo":"Load","valor":1}}"#)
        });
        let sensores = sensores.collect::<Vec<_>>().join(",");
        // Los dos Componentes son iguales en todo.
        let gpu = componente_json(&sensores);
        format!(r#"{{"componentes":[{gpu},{gpu}]}}"#)
    };
    let memoria = ("/gpu/0/load/3", "GPU Memory");
    let bus = ("/gpu/0/load/3", "GPU Bus");
    let instalacion = Instalacion::con_guion(&[
        &con_sensores(&[memoria, bus, bus]),
        &con_sensores(&[memoria, bus, bus]),
        &con_sensores(&[bus]),
    ]);
    let mut fuente = instalacion.fuente();
    let mut pedir = || ids(&fuente.instantanea().unwrap().componentes);

    let primero = pedir();
    assert_eq!(primero.len(), 8);
    assert_eq!(primero.iter().collect::<HashSet<_>>().len(), 8);
    assert_eq!(primero, pedir());
    // Que desaparezca GPU Memory no le cambia el id a GPU Bus.
    assert_eq!(primero[2], pedir()[1]);
}

fn error_de(instalacion: &Instalacion) -> String {
    let error = instalacion.fuente().instantanea().unwrap_err();
    error.to_string()
}

#[test]
fn sin_el_auxiliar_dice_que_falta_y_que_hay_que_reinstalar() {
    let instalacion = Instalacion::sin_auxiliar();

    let error = FuenteLhm::lanzar(&instalacion.0).err().unwrap();

    let ruta = instalacion.auxiliar();
    assert_eq!(
        error.to_string(),
        format!(
            "Instalación incompleta: falta `{}`. Volvé a instalar la app",
            ruta.display()
        )
    );
}

#[test]
fn un_auxiliar_que_no_se_puede_ejecutar_es_un_error_fatal() {
    let instalacion = Instalacion::con_guion(&[]);
    fs::write(instalacion.auxiliar(), "no es un programa").unwrap();

    let error = FuenteLhm::lanzar(&instalacion.0).err().unwrap().to_string();

    assert!(error.contains("No se pudo abrir el auxiliar"), "{error}");
}

#[test]
fn si_el_auxiliar_se_cierra_es_un_error_fatal() {
    let error = error_de(&Instalacion::con_guion(&[]));

    assert!(error.contains("se cerró sin responder"), "{error}");
}

#[test]
fn si_el_auxiliar_responde_basura_es_un_error_fatal() {
    for basura in ["no es json", "{}", r#"{"componentes":[{}]}"#, ""] {
        let error = error_de(&Instalacion::con_guion(&[basura, basura]));

        assert!(error.contains("no se entiende"), "{basura}: {error}");
    }
}

#[test]
fn si_el_auxiliar_informa_un_error_se_muestra_el_motivo() {
    let instalacion = Instalacion::con_guion(&[r#"{"error":"falta LibreHardwareMonitorLib"}"#]);

    let error = error_de(&instalacion);

    assert!(error.contains("falta LibreHardwareMonitorLib"), "{error}");
}

#[test]
fn el_motivo_se_muestra_aunque_el_auxiliar_ya_se_haya_cerrado() {
    let instalacion = Instalacion::con_guion(&[r#"!sin-pedido {"error":"falta una DLL"}"#]);
    let mut fuente = instalacion.fuente();
    insistir(|| fs::remove_file(instalacion.auxiliar())).expect("el auxiliar no se cerró");

    let error = fuente.instantanea().unwrap_err().to_string();

    assert!(error.contains("falta una DLL"), "{error}");
}

#[test]
fn el_auxiliar_no_queda_corriendo_aunque_este_colgado() {
    let instalacion = Instalacion::con_guion(&[r#"{"componentes":[]}"#, "!colgarse"]);
    let mut fuente = instalacion.fuente();
    fuente.instantanea().unwrap();
    let borrar = || fs::remove_file(instalacion.auxiliar());
    assert!(borrar().is_err(), "el auxiliar tendría que seguir abierto");

    drop(fuente);

    insistir(borrar).expect("el auxiliar sigue corriendo");
}
