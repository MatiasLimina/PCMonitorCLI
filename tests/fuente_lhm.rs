//! Segundo punto de prueba de la spec: la Fuente real contra un auxiliar de
//! mentira, que corre como proceso de verdad. Ver `examples/auxiliar_de_mentira.rs`.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use pcmonitor::fuente::{
    ClaseDeComponente, Componente, ErrorFatal, FuenteDeSensores, Id, Instantanea, Papel, Sensor,
    TipoDeSensor,
};
use pcmonitor::fuente_lhm::{Esperas, FuenteLhm};
use pcmonitor::sistema::{PawnIo, Sistema};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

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
        fs::copy(example("auxiliar_de_mentira.exe"), &auxiliar).unwrap();
        fs::write(auxiliar.with_file_name("guion.txt"), guion.join("\n")).unwrap();
        instalacion
    }

    fn auxiliar(&self) -> PathBuf {
        self.0.join("auxiliar").join("pcmonitor-auxiliar.exe")
    }

    fn fuente(&self) -> FuenteLhm {
        self.fuente_en(sin_limitaciones())
    }

    fn fuente_en(&self, sistema: Sistema) -> FuenteLhm {
        FuenteLhm::lanzar_con(&self.0, Esperas::MEDIDAS, sistema).unwrap()
    }

    /// Da por colgado al auxiliar enseguida, salvo en el primer pedido.
    fn fuente_impaciente(&self) -> FuenteLhm {
        let esperas = Esperas {
            primer_pedido: Duration::from_secs(30),
            siguientes: Duration::from_millis(300),
        };
        FuenteLhm::lanzar_con(&self.0, esperas, sin_limitaciones()).unwrap()
    }

    /// El número de proceso de cada lanzamiento del auxiliar de mentira.
    fn lanzamientos(&self) -> Vec<u32> {
        let anotados = self.auxiliar().with_file_name("lanzamientos.txt");
        let anotados = fs::read_to_string(anotados).unwrap();
        anotados.lines().map(|pid| pid.parse().unwrap()).collect()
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

fn pawnio(version: &str, abre: bool) -> Option<PawnIo> {
    Some(PawnIo {
        version: Some(version.into()),
        abre,
    })
}

/// Los tests no dependen de los permisos ni del driver de la máquina que los corre.
fn sin_limitaciones() -> Sistema {
    Sistema {
        admin: true,
        pawnio: pawnio("2.1.0.0", true),
    }
}

/// Una Instantánea, esperando lo que haga falta.
fn pedir(fuente: &mut FuenteLhm) -> Result<Instantanea, ErrorFatal> {
    loop {
        if let Some(respuesta) = fuente.instantanea() {
            return respuesta;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

fn example(nombre: &str) -> PathBuf {
    // Están en `target/<perfil>/examples`; los tests, más adentro del mismo perfil.
    let test = std::env::current_exe().unwrap();
    test.ancestors()
        .map(|carpeta| carpeta.join("examples").join(nombre))
        .find(|ruta| ruta.exists())
        .expect("falta compilar los examples: cargo build --examples")
}

/// Un Componente sin subcomponentes, como lo escribe el auxiliar.
fn componente_json(sensores: &str) -> String {
    format!(
        r#"{{"identificador":"/x/0","nombre":"X","sensores":[{sensores}],"subcomponentes":[]}}"#
    )
}

/// La respuesta de un auxiliar que anda, con una sola Lectura.
fn respuesta_con(valor: u32) -> String {
    let total = format!(
        r#"{{"identificador":"/x/0/load/0","nombre":"Total","tipo":"Load","valor":{valor}}}"#
    );
    format!(r#"{{"componentes":[{}]}}"#, componente_json(&total))
}

/// Los Sensores de la primera Instantánea de un auxiliar con un solo Componente.
fn sensores(sensores: &str) -> Vec<Sensor> {
    let respuesta = format!(r#"{{"componentes":[{}]}}"#, componente_json(sensores));
    let instalacion = Instalacion::con_guion(&[&respuesta]);
    let instantanea = pedir(&mut instalacion.fuente()).unwrap();
    instantanea.componentes.into_iter().next().unwrap().sensores
}

#[test]
fn la_respuesta_del_auxiliar_se_traduce_a_una_instantanea() {
    let respuesta = r#"{"componentes":[{"identificador":"/motherboard","nombre":"Placa","sensores":[],"subcomponentes":[{"identificador":"/lpc/it8688e/0","nombre":"ITE IT8688E","sensores":[{"identificador":"/lpc/it8688e/0/temperature/0","nombre":"Módulo","tipo":"Temperature","valor":36.5},{"identificador":"/lpc/it8688e/0/control/0","nombre":"CPU Fan","tipo":"Control","valor":null}],"subcomponentes":[]}]},{"identificador":"/ram","nombre":"Total Memory","sensores":[],"subcomponentes":[]}]}"#;
    let instalacion = Instalacion::con_guion(&[respuesta]);

    let instantanea = pedir(&mut instalacion.fuente()).unwrap();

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
fn las_limitaciones_dicen_que_falta_para_leer_todos_los_sensores() {
    const ADMIN: &str = "sin_admin";
    const FALTA: &str = "driver_no_instalado";
    const NO_RESPONDE: &str = "driver_no_responde";
    let sin_version = Some(PawnIo {
        version: None,
        abre: true,
    });
    let casos: [(bool, Option<PawnIo>, &[&str]); 14] = [
        (true, pawnio("2.1.0.0", true), &[]),
        (true, pawnio("2.0.0.0", true), &[]),
        (true, pawnio("10.0", true), &[]),
        (true, None, &[FALTA]),
        (true, pawnio("2.1.0.0", false), &[NO_RESPONDE]),
        (true, pawnio("1.9.9.0", true), &[NO_RESPONDE]),
        (true, pawnio("1.2.0.0", false), &[NO_RESPONDE]),
        // Si anda, no se avisa nada por no saber la versión.
        (true, sin_version, &[]),
        (true, pawnio("rara", true), &[]),
        (true, pawnio("rara", false), &[NO_RESPONDE]),
        // Sin admin no se puede saber si el driver responde.
        (false, pawnio("2.1.0.0", true), &[ADMIN]),
        (false, pawnio("2.1.0.0", false), &[ADMIN]),
        (false, pawnio("1.2.0.0", false), &[ADMIN]),
        (false, None, &[ADMIN, FALTA]),
    ];
    for (admin, pawnio, esperadas) in casos {
        let sistema = Sistema { admin, pawnio };
        let caso = format!("{sistema:?}");
        let instalacion = Instalacion::con_guion(&[&respuesta_con(1)]);

        let instantanea = pedir(&mut instalacion.fuente_en(sistema)).unwrap();

        let codigos = instantanea.limitaciones.iter().map(|l| l.codigo.as_str());
        assert_eq!(codigos.collect::<Vec<_>>(), esperadas, "{caso}");
    }
}

#[test]
fn las_limitaciones_siguen_en_cada_instantanea_aunque_se_relance_el_auxiliar() {
    let respuesta = respuesta_con(1);
    // Cada lanzamiento responde dos veces y se cierra.
    let instalacion = Instalacion::con_guion(&[&respuesta, &respuesta]);
    let mut fuente = instalacion.fuente_en(Sistema {
        admin: false,
        pawnio: None,
    });

    let cantidades = [(); 4].map(|()| pedir(&mut fuente).unwrap().limitaciones.len());

    assert_eq!(cantidades, [2; 4]);
    assert_eq!(instalacion.lanzamientos().len(), 2);
}

#[test]
fn cada_pedido_trae_las_lecturas_de_ese_momento() {
    let instalacion = Instalacion::con_guion(&[&respuesta_con(10), &respuesta_con(20)]);
    let mut fuente = instalacion.fuente();

    let mut lectura = || pedir(&mut fuente).unwrap().componentes[0].sensores[0].lectura;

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
    let mut pedir_ids = || ids(&pedir(&mut fuente).unwrap().componentes);

    let primero = pedir_ids();
    assert_eq!(primero.len(), 8);
    assert_eq!(primero.iter().collect::<HashSet<_>>().len(), 8);
    assert_eq!(primero, pedir_ids());
    // Que desaparezca GPU Memory no le cambia el id a GPU Bus.
    assert_eq!(primero[2], pedir_ids()[1]);
}

/// Dos respuestas seguidas del auxiliar real, como administrador, en la PC de
/// referencia. La hizo `examples/grabar_lhm.rs`.
const GRABACION: &str = include_str!("grabaciones/pc-de-referencia.jsonl");

/// Todos los Sensores, con el nombre de su Componente.
fn aplanar(componentes: &[Componente]) -> Vec<(&str, &Sensor)> {
    componentes
        .iter()
        .flat_map(|c| {
            let propios = c.sensores.iter().map(|s| (c.nombre.as_str(), s));
            propios.chain(aplanar(&c.subcomponentes))
        })
        .collect()
}

fn buscar<'a>(
    componentes: &'a [Componente],
    componente: &str,
    sensor: &str,
    tipo: TipoDeSensor,
) -> &'a Sensor {
    let mut sensores = aplanar(componentes).into_iter();
    let encontrado =
        sensores.find(|(c, s)| *c == componente && s.nombre == sensor && s.tipo == tipo);
    encontrado
        .unwrap_or_else(|| panic!("no está {sensor} de {componente}"))
        .1
}

#[test]
fn la_grabacion_de_la_pc_de_referencia_llega_entera_a_la_instantanea() {
    let instalacion = Instalacion::con_guion(&GRABACION.lines().collect::<Vec<_>>());
    let mut fuente = instalacion.fuente();
    let primera = pedir(&mut fuente).unwrap().componentes;
    let segunda = pedir(&mut fuente).unwrap().componentes;

    // El Super I/O es un subcomponente de la placa madre.
    assert_eq!(primera.len(), 10);
    assert_eq!(primera[0].nombre, "Gigabyte B550M AORUS ELITE");
    assert_eq!(primera[0].subcomponentes[0].nombre, "ITE IT8688E");
    assert_eq!(aplanar(&primera).len(), 200);

    // LHM les pone `/gpu-nvidia/0/load/3` a los dos.
    let gpu = |nombre| {
        let gpu = "NVIDIA GeForce GTX 1660 SUPER";
        &buscar(&primera, gpu, nombre, TipoDeSensor::Carga).id
    };
    assert_ne!(gpu("GPU Bus"), gpu("GPU Memory"));
    let ids_primera = ids(&primera);
    assert_eq!(ids_primera.len(), 11 + 200);
    assert_eq!(ids_primera.iter().collect::<HashSet<_>>().len(), 11 + 200);
    assert_eq!(ids_primera, ids(&segunda));

    let casos = [
        // Necesitan administrador y PawnIO.
        (
            "AMD Ryzen 7 3700X",
            "Core (Tctl/Tdie)",
            TipoDeSensor::Temperatura,
            Some("54.8 °C"),
        ),
        (
            "ITE IT8688E",
            "System Fan #1",
            TipoDeSensor::Ventilador,
            Some("1090 RPM"),
        ),
        // Estáticos.
        (
            "Corsair - CMW16GX4M2C3200C16 (#2)",
            "Capacity",
            TipoDeSensor::Datos,
            Some("8.0 GB"),
        ),
        (
            "NVIDIA GeForce GTX 1660 SUPER",
            "GPU Memory Total",
            TipoDeSensor::Datos,
            Some("6.0 GB"),
        ),
        // Sin Lectura.
        (
            "ITE IT8688E",
            "CPU Fan",
            TipoDeSensor::ControlDeVentilador,
            None,
        ),
        (
            "ST1000DM010-2EP102",
            "Read Rate",
            TipoDeSensor::Throughput,
            None,
        ),
    ];
    for (componente, sensor, tipo, esperado) in casos {
        let lectura = buscar(&primera, componente, sensor, tipo).lectura;
        let lectura = lectura.map(|lectura| tipo.formatear(lectura));
        assert_eq!(lectura.as_deref(), esperado, "{componente}, {sensor}");
    }
    let sin_lectura = |c| {
        aplanar(c)
            .iter()
            .filter(|(_, s)| s.lectura.is_none())
            .count()
    };
    assert_eq!((sin_lectura(&primera), sin_lectura(&segunda)), (9, 3));
}

/// Los Sensores que tienen un papel, con el nombre de su Componente.
fn papeles(componentes: &[Componente]) -> Vec<(&str, &str, Papel)> {
    aplanar(componentes)
        .into_iter()
        .filter_map(|(componente, s)| Some((componente, s.nombre.as_str(), s.papel?)))
        .collect()
}

#[test]
fn cada_componente_de_la_pc_de_referencia_lleva_su_clase() {
    use ClaseDeComponente::*;
    let instalacion = Instalacion::con_guion(&GRABACION.lines().collect::<Vec<_>>());

    let componentes = pedir(&mut instalacion.fuente()).unwrap().componentes;

    let clases: Vec<_> = componentes
        .iter()
        .map(|c| (c.nombre.trim(), c.clase))
        .collect();
    assert_eq!(
        clases,
        [
            ("Gigabyte B550M AORUS ELITE", PlacaMadre),
            ("AMD Ryzen 7 3700X", Cpu),
            ("Virtual Memory", Ram),
            ("Total Memory", Ram),
            ("Corsair - CMW16GX4M2C3200C16 (#2)", Ram),
            ("Corsair - CMW16GX4M2C3200C16 (#3)", Ram),
            ("NVIDIA GeForce GTX 1660 SUPER", Gpu),
            ("ST1000DM010-2EP102", Disco),
            ("GIGABYTE GP-GSTFS31120GNTD", Disco),
            ("KINGSTON SA400S37960G", Disco),
        ]
    );
}

#[test]
fn cada_sensor_principal_de_la_pc_de_referencia_lleva_su_papel() {
    use Papel::*;
    let instalacion = Instalacion::con_guion(&GRABACION.lines().collect::<Vec<_>>());

    let componentes = pedir(&mut instalacion.fuente()).unwrap().componentes;

    // Los que no están en la lista no tienen papel: la memoria virtual, los módulos
    // de RAM y las otras temperaturas del CPU, por ejemplo.
    let super_io = "ITE IT8688E";
    let cpu = "AMD Ryzen 7 3700X";
    let gpu = "NVIDIA GeForce GTX 1660 SUPER";
    let mut esperados = vec![
        (super_io, "CPU Fan", ControlDeVentiladorDeCpu),
        (super_io, "System Fan #1", ControlDeVentilador),
        (super_io, "System Fan #2", ControlDeVentilador),
        (super_io, "System", Temperatura),
        (super_io, "VSoC MOS", Temperatura),
        (super_io, "CPU", Temperatura),
        (super_io, "VRM MOS", Temperatura),
        (super_io, "Chipset", Temperatura),
        (super_io, "CPU Fan", VentiladorDeCpu),
        (super_io, "System Fan #1", Ventilador),
        (super_io, "System Fan #2", Ventilador),
        (cpu, "CPU Total", Uso),
        (cpu, "Package", Consumo),
        (cpu, "Core #1", Reloj),
        (cpu, "Core (Tctl/Tdie)", Temperatura),
        ("Total Memory", "Memory Used", MemoriaUsada),
        ("Total Memory", "Memory Available", MemoriaDisponible),
        ("Total Memory", "Memory", Uso),
        (gpu, "GPU Core", Temperatura),
        (gpu, "GPU Fan", Ventilador),
        (gpu, "GPU Fan", ControlDeVentilador),
        (gpu, "GPU Core", Uso),
        (gpu, "GPU Memory Free", MemoriaDisponible),
        (gpu, "GPU Memory Used", MemoriaUsada),
        (gpu, "GPU Package", Consumo),
    ];
    for disco in [
        "ST1000DM010-2EP102",
        "GIGABYTE GP-GSTFS31120GNTD",
        "KINGSTON SA400S37960G ",
    ] {
        esperados.extend([
            (disco, "Temperature", Temperatura),
            (disco, "Read Rate", LecturaDeDisco),
            (disco, "Write Rate", EscrituraDeDisco),
        ]);
    }
    assert_eq!(papeles(&componentes), esperados);
}

/// Un Componente de LHM con esos Sensores: `(nombre, tipo)`.
fn componente_lhm(identificador: &str, sensores: &[(&str, &str)]) -> String {
    let sensores = sensores.iter().enumerate().map(|(i, (nombre, tipo))| {
        format!(
            r#"{{"identificador":"{identificador}/{i}","nombre":"{nombre}","tipo":"{tipo}","valor":1}}"#
        )
    });
    let sensores = sensores.collect::<Vec<_>>().join(",");
    format!(
        r#"{{"identificador":"{identificador}","nombre":"X","sensores":[{sensores}],"subcomponentes":[]}}"#
    )
}

#[test]
fn lo_que_no_se_reconoce_queda_sin_papel_y_en_la_clase_otro() {
    let componentes = [
        // Los nombres están bien, pero cambia el Tipo de sensor o el Componente.
        componente_lhm("/gpu-nvidia/0", &[("GPU Core", "Voltage"), ("Algo", "Fan")]),
        componente_lhm("/amdcpu/0", &[("CCD1 (Tdie)", "Temperature")]),
        componente_lhm("/motherboard", &[("Temperature #1", "Temperature")]),
        componente_lhm("/nic/x", &[("CPU Total", "Load")]),
        componente_lhm("/gpu-powermonitor/0", &[("GPU Core", "Temperature")]),
        componente_lhm("sin barra", &[("Temperature", "Temperature")]),
    ];
    let respuesta = format!(r#"{{"componentes":[{}]}}"#, componentes.join(","));
    let instalacion = Instalacion::con_guion(&[&respuesta]);

    let componentes = pedir(&mut instalacion.fuente()).unwrap().componentes;

    assert_eq!(papeles(&componentes), []);
    let clases = componentes[3..].iter().map(|c| c.clase);
    assert_eq!(clases.collect::<Vec<_>>(), [ClaseDeComponente::Otro; 3]);
}

#[test]
fn si_hay_varios_nombres_posibles_un_solo_sensor_lleva_el_papel() {
    let casos = [
        // Un Threadripper informa las dos: `Tctl` tiene un corrimiento.
        (
            componente_lhm(
                "/amdcpu/0",
                &[
                    ("Core (Tctl)", "Temperature"),
                    ("Core (Tdie)", "Temperature"),
                ],
            ),
            vec![("X", "Core (Tdie)", Papel::Temperatura)],
        ),
        (
            componente_lhm(
                "/intelcpu/0",
                &[
                    ("CPU Core #1", "Temperature"),
                    ("CPU Package", "Temperature"),
                    ("CPU Package", "Power"),
                    ("P-Core #1", "Clock"),
                ],
            ),
            vec![
                ("X", "CPU Package", Papel::Temperatura),
                ("X", "CPU Package", Papel::Consumo),
                ("X", "P-Core #1", Papel::Reloj),
            ],
        ),
        (
            componente_lhm(
                "/nvme/0",
                &[
                    ("Temperature #1", "Temperature"),
                    ("Composite Temperature", "Temperature"),
                ],
            ),
            vec![("X", "Composite Temperature", Papel::Temperatura)],
        ),
        (
            componente_lhm("/gpu-amd/0", &[("GPU Fan 1", "Fan"), ("GPU Fan 2", "Fan")]),
            vec![("X", "GPU Fan 1", Papel::Ventilador)],
        ),
    ];
    for (componente, esperado) in casos {
        let respuesta = format!(r#"{{"componentes":[{componente}]}}"#);
        let instalacion = Instalacion::con_guion(&[&respuesta]);

        let componentes = pedir(&mut instalacion.fuente()).unwrap().componentes;

        assert_eq!(papeles(&componentes), esperado);
    }
}

/// Así responde LHM en la PC de referencia sin permisos de administrador.
#[test]
fn el_cero_que_lhm_pone_cuando_no_puede_leer_el_cpu_queda_sin_lectura() {
    let sensor = |i, nombre, tipo, valor| {
        format!(
            r#"{{"identificador":"/amdcpu/0/{i}","nombre":"{nombre}","tipo":"{tipo}","valor":{valor}}}"#
        )
    };
    let sensores = [
        sensor(0, "Core (Tctl/Tdie)", "Temperature", "0"),
        sensor(1, "Package", "Power", "0"),
        sensor(2, "Core #1", "Clock", "null"),
        // Un CPU sin trabajo sí puede estar en 0 %.
        sensor(3, "CPU Total", "Load", "0"),
    ];
    let respuesta = format!(
        r#"{{"componentes":[{{"identificador":"/amdcpu/0","nombre":"X","sensores":[{}],"subcomponentes":[]}}]}}"#,
        sensores.join(",")
    );
    let instalacion = Instalacion::con_guion(&[&respuesta]);

    let componentes = pedir(&mut instalacion.fuente()).unwrap().componentes;

    let lecturas = componentes[0].sensores.iter().map(|s| s.lectura);
    assert_eq!(lecturas.collect::<Vec<_>>(), [None, None, None, Some(0.0)]);
}

fn error_de(instalacion: &Instalacion) -> String {
    let error = pedir(&mut instalacion.fuente()).unwrap_err();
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

fn lectura(instantanea: &Instantanea) -> Option<f64> {
    instantanea.componentes[0].sensores[0].lectura
}

/// Las tres maneras de caerse, y lo que dice el error si pasa dos veces. Cerrarse
/// es no tener más líneas.
const CAIDAS: [(&[&str], &str); 3] = [
    (&[], "se cerró sin responder"),
    (&["!colgarse"], "no respondió a tiempo"),
    (&["basura"], "no se entiende"),
];

#[test]
fn si_el_auxiliar_se_cae_una_vez_se_relanza_y_no_se_nota() {
    for (caida, _) in CAIDAS {
        let (antes, despues, ultima) = (respuesta_con(1), respuesta_con(2), respuesta_con(3));
        let mut guion = vec![antes.as_str()];
        guion.extend(caida);
        guion.extend(["!al-relanzar", &despues, &ultima]);
        let instalacion = Instalacion::con_guion(&guion);
        let mut fuente = instalacion.fuente_impaciente();

        let instantaneas = [(); 3].map(|()| pedir(&mut fuente).unwrap());

        let lecturas = instantaneas.each_ref().map(lectura);
        assert_eq!(lecturas, [Some(1.0), Some(2.0), Some(3.0)], "{caida:?}");
        // Los Mín/Máx se acumulan por id.
        let [antes, despues, _] = instantaneas.map(|i| ids(&i.componentes));
        assert_eq!(antes, despues, "{caida:?}");
        assert_eq!(instalacion.lanzamientos().len(), 2, "{caida:?}");
    }
}

/// Un proceso abierto, para poder preguntar por él aunque haya terminado.
struct Proceso(OwnedHandle);

impl Proceso {
    fn abrir(pid: u32) -> Self {
        // SAFETY: devuelve un handle nuevo o nulo, y se comprueba.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            assert!(!handle.is_null(), "{}", io::Error::last_os_error());
            Self(OwnedHandle::from_raw_handle(handle))
        }
    }

    /// Cuándo empezó y cuándo terminó, según Windows. Si no terminó, lo segundo es 0.
    fn horas(&self) -> (u64, u64) {
        let [mut inicio, mut fin, mut kernel, mut usuario] = [FILETIME::default(); 4];
        // SAFETY: el handle está abierto y los punteros valen durante la llamada.
        let anduvo = unsafe {
            GetProcessTimes(
                self.0.as_raw_handle(),
                &mut inicio,
                &mut fin,
                &mut kernel,
                &mut usuario,
            )
        };
        assert_ne!(anduvo, 0, "{}", io::Error::last_os_error());
        let numero =
            |hora: FILETIME| u64::from(hora.dwHighDateTime) << 32 | u64::from(hora.dwLowDateTime);
        (numero(inicio), numero(fin))
    }
}

#[test]
fn un_auxiliar_colgado_termina_antes_de_que_arranque_el_otro() {
    let respuesta = respuesta_con(1);
    let instalacion = Instalacion::con_guion(&[&respuesta, "!colgarse"]);
    let mut fuente = instalacion.fuente_impaciente();
    pedir(&mut fuente).unwrap();
    let colgado = Proceso::abrir(instalacion.lanzamientos()[0]);

    pedir(&mut fuente).unwrap();

    let nuevo = Proceso::abrir(instalacion.lanzamientos()[1]);
    let (_, fin_del_colgado) = colgado.horas();
    let (inicio_del_nuevo, _) = nuevo.horas();
    assert_ne!(fin_del_colgado, 0, "sigue corriendo");
    assert!(fin_del_colgado <= inicio_del_nuevo);
}

#[test]
fn si_el_auxiliar_se_cae_dos_veces_es_un_error_fatal() {
    for (caida, motivo) in CAIDAS {
        let respuesta = respuesta_con(1);
        let mut guion = vec![respuesta.as_str()];
        guion.extend(caida);
        let instalacion = Instalacion::con_guion(&guion);
        let mut fuente = instalacion.fuente_impaciente();
        pedir(&mut fuente).unwrap();
        // Entre las dos caídas anduvo bien.
        pedir(&mut fuente).unwrap();

        let error = pedir(&mut fuente).unwrap_err().to_string();

        assert!(error.contains(motivo), "{caida:?}: {error}");
        assert!(error.contains("dos veces"), "{caida:?}: {error}");
        assert_eq!(instalacion.lanzamientos().len(), 2, "{caida:?}");
    }
}

#[test]
fn ante_el_error_fatal_la_app_deja_la_terminal_como_estaba_y_sale_con_error() {
    let instalacion = Instalacion::con_guion(&[&respuesta_con(1)]);
    let app = instalacion.0.join("pcmonitor.exe");
    fs::copy(env!("CARGO_BIN_EXE_pcmonitor"), &app).unwrap();

    // Con una consola propia que no se ve, para no tocar la de quien corre los tests.
    let salida = Command::new(app)
        // Sin la opción, le pediría permisos de administrador a quien corre los tests.
        .args(["real", "--no-elevate"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .unwrap();

    assert_eq!(salida.status.code(), Some(1));
    let error = String::from_utf8(salida.stderr).unwrap();
    assert!(error.starts_with("pcmonitor: El auxiliar"), "{error}");
    assert!(error.contains("se cerró sin responder"), "{error}");
    let pantalla = String::from_utf8(salida.stdout).unwrap();
    // Los códigos para entrar y salir de la pantalla alternativa, y para volver a
    // mostrar el cursor.
    assert!(pantalla.contains("\x1b[?1049h"), "{pantalla:?}");
    let al_salir = pantalla.rsplit("\x1b[?1049l").next().unwrap();
    assert!(al_salir.len() < 20, "sigue dibujando: {al_salir:?}");
    assert!(pantalla.rfind("\x1b[?25h") > pantalla.rfind("\x1b[?25l"));
}

/// Con ellas, un programa sin permisos puede hacer que .NET cargue una DLL suya.
#[test]
fn el_auxiliar_no_hereda_las_variables_de_entorno() {
    let instalacion = Instalacion::con_guion(&[&respuesta_con(1)]);
    pedir(&mut instalacion.fuente()).unwrap();

    let entorno = fs::read_to_string(instalacion.auxiliar().with_file_name("entorno.txt"));
    assert_eq!(entorno.unwrap(), r#"["SystemRoot"]"#);
}

#[test]
fn el_primer_pedido_de_cada_lanzamiento_tiene_mas_margen() {
    let respuesta = respuesta_con(1);
    // Más que la espera de los siguientes.
    let lento = ["!demorar 1000", &respuesta, "basura"];
    let instalacion = Instalacion::con_guion(&lento);
    let mut fuente = instalacion.fuente_impaciente();

    pedir(&mut fuente).unwrap();
    pedir(&mut fuente).unwrap();

    assert_eq!(instalacion.lanzamientos().len(), 2);
}

#[test]
fn pedir_no_espera_a_un_auxiliar_que_no_contesta() {
    let instalacion = Instalacion::con_guion(&["!colgarse"]);
    let mut fuente = instalacion.fuente();

    let inicio = Instant::now();
    assert!(fuente.instantanea().is_none());
    assert!(fuente.instantanea().is_none());

    assert!(inicio.elapsed() < Duration::from_secs(1));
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
    // Windows no deja escribir en el ejecutable de un proceso que está corriendo.
    let abrir = || File::options().write(true).open(instalacion.auxiliar());
    insistir(|| abrir().map(drop)).expect("el auxiliar no se cerró");

    let error = pedir(&mut fuente).unwrap_err().to_string();

    assert!(error.contains("falta una DLL"), "{error}");
}

#[test]
fn el_auxiliar_no_queda_corriendo_aunque_este_colgado() {
    let instalacion = Instalacion::con_guion(&[r#"{"componentes":[]}"#, "!colgarse"]);
    let mut fuente = instalacion.fuente();
    pedir(&mut fuente).unwrap();
    let borrar = || fs::remove_file(instalacion.auxiliar());
    assert!(borrar().is_err(), "el auxiliar tendría que seguir abierto");

    drop(fuente);

    insistir(borrar).expect("el auxiliar sigue corriendo");
}

/// Corre `examples/grabar_lhm.rs` con un arranque de dos pedidos, como si la PC
/// se llamara `MI-PC`. Devuelve si terminó bien.
fn grabar(instalacion: &Instalacion) -> bool {
    Command::new(example("grabar_lhm.exe"))
        .args([instalacion.0.as_os_str(), "1".as_ref(), "2".as_ref()])
        .env("COMPUTERNAME", "MI-PC")
        .status()
        .unwrap()
        .success()
}

#[test]
fn la_grabadora_guarda_la_respuesta_cruda_y_otra_sin_redes_ni_uso_de_los_discos() {
    let red =
        r#"{"identificador":"/nic/%7B0A%7D","nombre":"Mi VPN","sensores":[],"subcomponentes":[]}"#;
    let otro = componente_json(
        r#"{"identificador":"/x/0/load/0","nombre":"Total","tipo":"Load","valor":0.25}"#,
    );
    let disco = |sensores: &str| {
        format!(
            r#"{{"identificador":"/nvme/0","nombre":"Disco","sensores":[{sensores}],"subcomponentes":[]}}"#
        )
    };
    let temperatura = r#"{"identificador":"/nvme/0/temperature/0","nombre":"Temperature","tipo":"Temperature","valor":40.5}"#;
    let horas = r#"{"identificador":"/nvme/0/factor/24","nombre":"Power On Hours","tipo":"Factor","valor":100}"#;
    let disco_crudo = disco(&format!("{temperatura},{horas}"));
    let cruda = format!(r#"{{"componentes":[{red},{otro},{disco_crudo}]}}"#);
    let instalacion = Instalacion::con_guion(&[&cruda, &cruda]);

    assert!(grabar(&instalacion));

    let leer = |archivo: &str| fs::read_to_string(instalacion.0.join("grabacion").join(archivo));
    assert_eq!(leer("cruda.jsonl").unwrap(), format!("{cruda}\n{cruda}\n"));
    let limpia = format!(r#"{{"componentes":[{otro},{}]}}"#, disco(temperatura));
    assert_eq!(
        leer("limpia.jsonl").unwrap(),
        format!("{limpia}\n{limpia}\n")
    );
    let informe = leer("informe.txt").unwrap();
    assert!(informe.contains("Primer pedido"), "{informe}");
    assert!(informe.contains("Siguientes"), "{informe}");
}

#[test]
fn la_grabadora_no_deja_una_limpia_si_aparece_el_nombre_de_la_maquina() {
    let respuesta = r#"{"componentes":[{"identificador":"/x","nombre":"Disco de mi-pc","sensores":[],"subcomponentes":[]}]}"#;
    let instalacion = Instalacion::con_guion(&[respuesta, respuesta]);
    let grabacion = instalacion.0.join("grabacion");
    fs::create_dir(&grabacion).unwrap();
    fs::write(grabacion.join("limpia.jsonl"), "de una corrida anterior").unwrap();

    assert!(!grabar(&instalacion));

    assert!(!grabacion.join("limpia.jsonl").exists());
    let informe = fs::read_to_string(grabacion.join("informe.txt")).unwrap();
    assert!(informe.contains("nombre de la máquina"), "{informe}");
}
