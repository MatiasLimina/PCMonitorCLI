//! Lo que hace falta de Windows para leer todos los Sensores: permisos de
//! administrador y el driver PawnIO. LHM no avisa si le falta alguno. También da la
//! hora local, que la biblioteca estándar no trae, y la preferencia sobre animaciones.

use std::fs::File;

use windows_registry::LOCAL_MACHINE;
use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::UI::Shell::IsUserAnAdmin;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
};
use windows_sys::core::BOOL;

use crate::fuente::Limitacion;

const REGISTRO_DE_PAWNIO: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\PawnIO";
/// La misma ruta que abre LHM.
const DISPOSITIVO_DE_PAWNIO: &str = r"\\?\GLOBALROOT\Device\PawnIO";
/// `HRESULT` de `ERROR_FILE_NOT_FOUND`: la clave no existe.
const NO_EXISTE: i32 = 0x8007_0002_u32 as i32;

/// Cómo está Windows en un momento dado.
#[derive(Debug, Clone)]
pub struct Sistema {
    pub admin: bool,
    /// `None` si no figura en el registro de Windows.
    pub pawnio: Option<PawnIo>,
}

#[derive(Debug, Clone)]
pub struct PawnIo {
    /// Como figura en el registro. `None` si no se pudo leer.
    pub version: Option<String>,
    /// Si se pudo abrir. Sin admin no quiere decir nada: Windows no lo permite.
    pub abre: bool,
}

pub fn es_admin() -> bool {
    // SAFETY: no recibe nada ni tiene condiciones.
    unsafe { IsUserAnAdmin() != 0 }
}

/// La hora del reloj de la PC, como "17:30:21".
pub fn hora_local() -> String {
    let mut ahora = SYSTEMTIME::default();
    // SAFETY: `ahora` vive durante la llamada, que siempre la completa.
    unsafe { GetLocalTime(&raw mut ahora) };
    format!(
        "{:02}:{:02}:{:02}",
        ahora.wHour, ahora.wMinute, ahora.wSecond
    )
}

/// Si están activados los efectos de animación, en Accesibilidad. Si no se puede saber,
/// que sí: es como viene Windows.
pub fn con_animaciones() -> bool {
    let mut activadas: BOOL = 1;
    // SAFETY: con esta acción, Windows escribe un `BOOL` en `activadas`, que vive durante
    // la llamada.
    let pudo = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            (&raw mut activadas).cast(),
            0,
        )
    };
    pudo == 0 || activadas != 0
}

impl Sistema {
    /// Solo mira: no instala, arranca ni modifica nada.
    pub fn revisar() -> Self {
        Self {
            admin: es_admin(),
            pawnio: PawnIo::revisar(),
        }
    }

    pub fn limitaciones(&self) -> Vec<Limitacion> {
        let mut limitaciones = vec![];
        if !self.admin {
            limitaciones.push(Limitacion::sin_admin());
        }
        match &self.pawnio {
            None => limitaciones.push(Limitacion::driver_no_instalado()),
            Some(pawnio) if self.admin && !pawnio.responde() => {
                limitaciones.push(Limitacion::driver_no_responde());
            }
            Some(_) => {}
        }
        limitaciones
    }
}

impl PawnIo {
    fn revisar() -> Option<Self> {
        let version = match LOCAL_MACHINE.open(REGISTRO_DE_PAWNIO) {
            Ok(clave) => clave.get_string("DisplayVersion").ok(),
            Err(error) if error.code().0 == NO_EXISTE => return None,
            // Está, aunque no se pueda leer.
            Err(_) => None,
        };
        let abre = File::options()
            .read(true)
            .write(true)
            .open(DISPOSITIVO_DE_PAWNIO)
            .is_ok();
        Some(Self { version, abre })
    }

    /// LHM necesita la 2.0 o posterior.
    fn responde(&self) -> bool {
        let version = self.version.as_deref();
        let mayor = version.and_then(|v| v.split('.').next()?.parse::<u32>().ok());
        self.abre && mayor.is_none_or(|mayor| mayor >= 2)
    }
}
