//! La Fuente real: lee el hardware con el auxiliar C# de `auxiliar/`. Ver ADR-0001.

use std::collections::HashSet;
use std::io::{self, BufRead, BufReader, Write};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde::Deserialize;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_LIMIT_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::fuente::{
    Componente, ErrorFatal, FuenteDeSensores, Id, Instantanea, Sensor, TipoDeSensor,
};

/// Habla con el auxiliar por stdin/stdout: una línea por pedido y una por respuesta.
pub struct FuenteLhm {
    pedidos: ChildStdin,
    respuestas: BufReader<ChildStdout>,
    /// Mientras exista, el auxiliar puede correr.
    _atadura: OwnedHandle,
}

impl FuenteLhm {
    /// `carpeta` es la del ejecutable de la app. El auxiliar no se busca en
    /// ningún otro lado: corre con los permisos de la app, que pueden ser de
    /// administrador.
    pub fn lanzar(carpeta: &Path) -> Result<Self, ErrorFatal> {
        let carpeta = carpeta.join("auxiliar");
        let ruta = carpeta.join("pcmonitor-auxiliar.exe");
        if !ruta.is_file() {
            return Err(ErrorFatal(format!(
                "Instalación incompleta: falta `{}`. Volvé a instalar la app",
                ruta.display()
            )));
        }
        let no_abre = |error: io::Error| {
            ErrorFatal(format!(
                "No se pudo abrir el auxiliar `{}`: {error}",
                ruta.display()
            ))
        };
        let mut proceso = Command::new(&ruta)
            // Para que tampoco cargue una DLL de la carpeta actual.
            .current_dir(&carpeta)
            // Sin la consola de la app no puede escribir encima del dashboard.
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(no_abre)?;
        let atadura = atar(&proceso).map_err(|error| {
            // Todavía no está atado: hay que terminarlo a mano.
            let _ = proceso.kill();
            no_abre(error)
        })?;
        Ok(Self {
            pedidos: proceso.stdin.take().expect("stdin es un pipe"),
            respuestas: BufReader::new(proceso.stdout.take().expect("stdout es un pipe")),
            _atadura: atadura,
        })
    }

    /// La línea que responde el auxiliar, vacía si se cerró sin responder.
    fn pedir(&mut self) -> io::Result<Vec<u8>> {
        // Falla si el auxiliar ya se cerró, pero puede haber dejado escrito el motivo.
        let _ = self.pedidos.write_all(b"\n");
        let mut linea = Vec::new();
        self.respuestas.read_until(b'\n', &mut linea)?;
        Ok(linea)
    }
}

impl FuenteDeSensores for FuenteLhm {
    fn instantanea(&mut self) -> Result<Instantanea, ErrorFatal> {
        let linea = self.pedir().unwrap_or_default();
        if linea.is_empty() {
            return Err(ErrorFatal(
                "El auxiliar que lee los Sensores se cerró sin responder".into(),
            ));
        }
        match serde_json::from_slice(&linea) {
            Ok(Respuesta::Componentes(componentes)) => Ok(Instantanea {
                componentes: Traduccion::default().componentes(componentes),
                limitaciones: vec![],
            }),
            Ok(Respuesta::Error(motivo)) => Err(ErrorFatal(format!(
                "El auxiliar no pudo leer los Sensores: {motivo}"
            ))),
            Err(error) => Err(ErrorFatal(format!(
                "La respuesta del auxiliar que lee los Sensores no se entiende: {error}"
            ))),
        }
    }
}

/// Hace que Windows termine el proceso cuando se cierra lo que devuelve. Eso pasa
/// siempre que la app termina, también si cierran la ventana, y vale aunque el
/// auxiliar esté colgado.
fn atar(proceso: &Child) -> io::Result<OwnedHandle> {
    let limites = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
        BasicLimitInformation: JOBOBJECT_BASIC_LIMIT_INFORMATION {
            LimitFlags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: los punteros nulos son válidos (sin nombre, seguridad por defecto),
    // `limites` vive durante la llamada y el tamaño es el suyo, y los dos handles
    // están abiertos.
    unsafe {
        let trabajo = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if trabajo.is_null() {
            return Err(io::Error::last_os_error());
        }
        let trabajo = OwnedHandle::from_raw_handle(trabajo);
        let configurado = SetInformationJobObject(
            trabajo.as_raw_handle(),
            JobObjectExtendedLimitInformation,
            (&raw const limites).cast(),
            size_of_val(&limites) as u32,
        );
        if configurado == 0
            || AssignProcessToJobObject(trabajo.as_raw_handle(), proceso.as_raw_handle()) == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(trabajo)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Respuesta {
    Componentes(Vec<ComponenteLhm>),
    /// Por qué no pudo leer el hardware.
    Error(String),
}

#[derive(Deserialize)]
struct ComponenteLhm {
    identificador: String,
    nombre: String,
    sensores: Vec<SensorLhm>,
    subcomponentes: Vec<ComponenteLhm>,
}

#[derive(Deserialize)]
struct SensorLhm {
    identificador: String,
    nombre: String,
    /// El nombre del `SensorType` de LHM.
    tipo: String,
    valor: Option<f64>,
}

/// La de una respuesta entera, para que los ids no se repitan en toda la Instantánea.
#[derive(Default)]
struct Traduccion {
    usados: HashSet<String>,
}

impl Traduccion {
    fn componentes(&mut self, lhm: Vec<ComponenteLhm>) -> Vec<Componente> {
        let traducir = |lhm: ComponenteLhm| Componente {
            id: self.id(&lhm.identificador, &lhm.nombre),
            nombre: lhm.nombre,
            sensores: lhm.sensores.into_iter().map(|s| self.sensor(s)).collect(),
            subcomponentes: self.componentes(lhm.subcomponentes),
        };
        lhm.into_iter().map(traducir).collect()
    }

    fn sensor(&mut self, lhm: SensorLhm) -> Sensor {
        let (tipo, por_unidad) = traducir_tipo(&lhm.tipo);
        Sensor {
            id: self.id(&lhm.identificador, &lhm.nombre),
            nombre: lhm.nombre,
            tipo,
            lectura: lhm.valor.map(|valor| valor / por_unidad),
        }
    }

    /// LHM repite identificadores entre Sensores con distinto nombre. Si también
    /// se repite el nombre, los distingue el orden.
    fn id(&mut self, identificador: &str, nombre: &str) -> Id {
        let base = format!("{identificador} {nombre}");
        let mut id = base.clone();
        let mut repeticion = 1;
        while !self.usados.insert(id.clone()) {
            repeticion += 1;
            id = format!("{base} #{repeticion}");
        }
        Id::new(id)
    }
}

/// El Tipo de sensor y cuántas unidades de LHM entran en una de las de ese Tipo.
fn traducir_tipo(tipo_lhm: &str) -> (TipoDeSensor, f64) {
    match tipo_lhm {
        "Temperature" => (TipoDeSensor::Temperatura, 1.0),
        "Power" => (TipoDeSensor::Consumo, 1.0),
        "Fan" => (TipoDeSensor::Ventilador, 1.0),
        "Control" => (TipoDeSensor::ControlDeVentilador, 1.0),
        "Load" => (TipoDeSensor::Carga, 1.0),
        "Clock" => (TipoDeSensor::Reloj, 1.0),
        "Voltage" => (TipoDeSensor::Voltaje, 1.0),
        "Current" => (TipoDeSensor::Corriente, 1.0),
        "Data" => (TipoDeSensor::Datos, 1.0),
        // LHM usa múltiplos de 1024: MB a GB y bytes a MB.
        "SmallData" => (TipoDeSensor::Datos, 1024.0),
        "Throughput" => (TipoDeSensor::Throughput, 1024.0 * 1024.0),
        // Segundos a horas.
        "TimeSpan" => (TipoDeSensor::Tiempo, 3600.0),
        "Timing" => (TipoDeSensor::Timing, 1.0),
        "Level" => (TipoDeSensor::Nivel, 1.0),
        _ => (TipoDeSensor::Otro, 1.0),
    }
}
