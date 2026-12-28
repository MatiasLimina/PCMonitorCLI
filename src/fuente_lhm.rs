//! La Fuente real: lee el hardware con el auxiliar C# de `auxiliar/`. Ver ADR-0001.

use std::collections::HashSet;
use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Write};
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;
use windows_sys::Win32::Foundation::MAX_PATH;
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_BASIC_LIMIT_INFORMATION, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::fuente::{
    ClaseDeComponente, Componente, ErrorFatal, FuenteDeSensores, Id, Instantanea, Limitacion,
    Sensor, TipoDeSensor,
};
use crate::principales_lhm;
use crate::sistema::Sistema;

/// Cuánto se espera al auxiliar antes de darlo por colgado.
#[derive(Debug, Clone, Copy)]
pub struct Esperas {
    /// Desde que se lanza: antes de responder tiene que detectar el hardware.
    pub primer_pedido: Duration,
    pub siguientes: Duration,
}

impl Esperas {
    /// Salen de medir LHM en la PC de referencia (#22): hasta 6 s el primer pedido
    /// y 0,3 s los siguientes. El margen es para una PC ocupada.
    pub const MEDIDAS: Self = Self {
        primer_pedido: Duration::from_secs(30),
        siguientes: Duration::from_secs(10),
    };
}

/// Cuánto se espera a que Windows termine un auxiliar caído. Puede tardar si quedó
/// trabado dentro de un driver.
const ESPERA_DEL_CIERRE: Duration = Duration::from_secs(10);

/// Lee el hardware con el auxiliar. Si se cae lo relanza, una sola vez.
pub struct FuenteLhm {
    ruta: PathBuf,
    esperas: Esperas,
    auxiliar: Auxiliar,
    estado: Estado,
    relanzado: bool,
    /// Las del arranque de la app: el sistema no se vuelve a revisar.
    limitaciones: Vec<Limitacion>,
}

#[derive(Clone, Copy)]
enum Estado {
    /// Sin pedidos pendientes. Hay `limite` solo antes del primer pedido, porque el
    /// suyo cuenta desde el lanzamiento.
    Libre { limite: Option<Instant> },
    /// Con un pedido hecho.
    Esperando { limite: Instant },
    /// El auxiliar se cayó y falta que Windows confirme que terminó.
    Cerrando { limite: Instant },
}

impl FuenteLhm {
    /// `carpeta` es la del ejecutable de la app. El auxiliar no se busca en
    /// ningún otro lado: corre con los permisos de la app, que pueden ser de
    /// administrador.
    pub fn lanzar(carpeta: &Path) -> Result<Self, ErrorFatal> {
        Self::lanzar_con(carpeta, Esperas::MEDIDAS, Sistema::revisar())
    }

    /// Como `lanzar`, para los tests: no pueden esperar tanto ni depender de la
    /// máquina que los corre.
    pub fn lanzar_con(
        carpeta: &Path,
        esperas: Esperas,
        sistema: Sistema,
    ) -> Result<Self, ErrorFatal> {
        let ruta = carpeta.join("auxiliar").join("pcmonitor-auxiliar.exe");
        Ok(Self {
            auxiliar: Auxiliar::lanzar(&ruta)?,
            estado: recien_lanzado(esperas),
            ruta,
            esperas,
            relanzado: false,
            limitaciones: sistema.limitaciones(),
        })
    }

    /// `None` si todavía hay que esperar. El error es cómo se cayó.
    fn respuesta(&self, limite: Instant) -> Option<Result<Vec<Componente>, String>> {
        match self.auxiliar.respuestas.try_recv() {
            Ok(linea) => Some(leer(&linea)),
            Err(TryRecvError::Disconnected) => Some(Err("se cerró sin responder".into())),
            Err(TryRecvError::Empty) if Instant::now() < limite => None,
            Err(TryRecvError::Empty) => Some(Err("no respondió a tiempo".into())),
        }
    }
}

fn recien_lanzado(esperas: Esperas) -> Estado {
    Estado::Libre {
        limite: Some(Instant::now() + esperas.primer_pedido),
    }
}

impl FuenteDeSensores for FuenteLhm {
    fn instantanea(&mut self) -> Option<Result<Instantanea, ErrorFatal>> {
        match self.estado {
            Estado::Libre { limite } => {
                self.auxiliar.pedir();
                let limite = limite.unwrap_or_else(|| Instant::now() + self.esperas.siguientes);
                self.estado = Estado::Esperando { limite };
                None
            }
            Estado::Esperando { limite } => match self.respuesta(limite)? {
                Ok(componentes) => {
                    self.estado = Estado::Libre { limite: None };
                    Some(Ok(Instantanea {
                        componentes,
                        limitaciones: self.limitaciones.clone(),
                    }))
                }
                Err(motivo) if self.relanzado => Some(Err(ErrorFatal(format!(
                    "El auxiliar que lee los Sensores falló dos veces. La última, {motivo}"
                )))),
                Err(_) => {
                    self.auxiliar.matar();
                    self.estado = Estado::Cerrando {
                        limite: Instant::now() + ESPERA_DEL_CIERRE,
                    };
                    None
                }
            },
            Estado::Cerrando { .. } if self.auxiliar.ya_termino() => {
                match Auxiliar::lanzar(&self.ruta) {
                    Ok(auxiliar) => self.auxiliar = auxiliar,
                    Err(error) => return Some(Err(error)),
                }
                self.relanzado = true;
                self.estado = recien_lanzado(self.esperas);
                None
            }
            Estado::Cerrando { limite } if Instant::now() < limite => None,
            Estado::Cerrando { .. } => Some(Err(ErrorFatal(
                "El auxiliar que lee los Sensores falló y Windows no lo pudo terminar".into(),
            ))),
        }
    }
}

/// El error completa la frase "El auxiliar que lee los Sensores...".
fn leer(linea: &[u8]) -> Result<Vec<Componente>, String> {
    match serde_json::from_slice(linea) {
        Ok(Respuesta::Componentes(componentes)) => {
            Ok(Traduccion::default().primer_nivel(componentes))
        }
        Ok(Respuesta::Error(motivo)) => Err(format!("no pudo leerlos: {motivo}")),
        Err(error) => Err(format!("respondió algo que no se entiende: {error}")),
    }
}

/// El auxiliar corriendo. Habla por stdin/stdout: una línea por pedido y una por
/// respuesta.
struct Auxiliar {
    proceso: Child,
    pedidos: ChildStdin,
    /// Se desconecta cuando el auxiliar se cierra.
    respuestas: Receiver<Vec<u8>>,
    /// Mientras exista, el auxiliar puede correr.
    _atadura: OwnedHandle,
}

impl Auxiliar {
    fn lanzar(ruta: &Path) -> Result<Self, ErrorFatal> {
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
        let mut proceso = Command::new(ruta)
            // Para que tampoco cargue una DLL de la carpeta actual.
            .current_dir(ruta.parent().expect("la ruta tiene carpeta"))
            // Un programa sin permisos puede definir variables para la app elevada, y con
            // algunas (`COR_PROFILER`) .NET carga la DLL que digan. Sin `SystemRoot`,
            // .NET no arranca.
            .env_clear()
            .env("SystemRoot", carpeta_de_windows().map_err(no_abre)?)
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
            respuestas: escuchar(proceso.stdout.take().expect("stdout es un pipe")),
            proceso,
            _atadura: atadura,
        })
    }

    fn pedir(&mut self) {
        // Falla si el auxiliar ya se cerró, pero puede haber dejado escrito el motivo.
        let _ = self.pedidos.write_all(b"\n");
    }

    fn matar(&mut self) {
        // Si no se pudo, `ya_termino` no lo confirma.
        let _ = self.proceso.kill();
    }

    fn ya_termino(&mut self) -> bool {
        matches!(self.proceso.try_wait(), Ok(Some(_)))
    }
}

/// Se la pide a Windows porque la variable de entorno también se puede cambiar.
fn carpeta_de_windows() -> io::Result<OsString> {
    let mut ruta = [0; MAX_PATH as usize];
    // SAFETY: el tamaño es el de `ruta`.
    let largo = unsafe { GetSystemWindowsDirectoryW(ruta.as_mut_ptr(), MAX_PATH) } as usize;
    match ruta.get(..largo) {
        Some([]) => Err(io::Error::last_os_error()),
        Some(ruta) => Ok(OsString::from_wide(ruta)),
        None => Err(io::ErrorKind::InvalidData.into()),
    }
}

/// Leer un pipe no tiene límite de tiempo: lo hace otro hilo, que termina cuando el
/// auxiliar se cierra.
fn escuchar(salida: ChildStdout) -> Receiver<Vec<u8>> {
    let (envio, respuestas) = mpsc::channel();
    thread::spawn(move || {
        let mut salida = BufReader::new(salida);
        loop {
            let mut linea = Vec::new();
            match salida.read_until(b'\n', &mut linea) {
                Ok(leido) if leido > 0 && envio.send(linea).is_ok() => {}
                _ => return,
            }
        }
    });
    respuestas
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
    /// Los Componentes de primer nivel, con su clase y sus Sensores principales.
    fn primer_nivel(&mut self, lhm: Vec<ComponenteLhm>) -> Vec<Componente> {
        let identificadores: Vec<_> = lhm.iter().map(|c| c.identificador.clone()).collect();
        let mut componentes = self.componentes(lhm);
        for (componente, identificador) in componentes.iter_mut().zip(&identificadores) {
            principales_lhm::marcar(componente, identificador);
        }
        componentes
    }

    fn componentes(&mut self, lhm: Vec<ComponenteLhm>) -> Vec<Componente> {
        let traducir = |lhm: ComponenteLhm| Componente {
            id: self.id(&lhm.identificador, &lhm.nombre),
            nombre: lhm.nombre,
            clase: ClaseDeComponente::Otro,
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
            papel: None,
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
