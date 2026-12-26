//! Reabrir la app con permisos de administrador. Ver ADR-0001.

use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::{io, iter, ptr};

use windows_sys::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx,
};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Evita el pedido de permisos.
const NO_ELEVATE: &str = "--no-elevate";
/// Interna: la recibe la copia que se abrió con el pedido. Que nunca vuelva a
/// pedir es lo que impide un ciclo de reaperturas.
const ELEVADA: &str = "--elevada";

/// Muestra la versión y termina.
const VERSION: &str = "--version";

/// Los que recibió la app, sin el nombre del ejecutable.
#[derive(Debug, Clone)]
pub struct Argumentos(Vec<OsString>);

impl Argumentos {
    pub fn new(argumentos: impl IntoIterator<Item = OsString>) -> Self {
        Self(argumentos.into_iter().collect())
    }

    pub fn hay_que_pedir_permiso(&self, admin: bool) -> bool {
        !admin && !self.tiene(NO_ELEVATE) && !self.es_la_copia_elevada()
    }

    pub fn pide_la_version(&self) -> bool {
        self.tiene(VERSION)
    }

    pub fn es_la_copia_elevada(&self) -> bool {
        self.tiene(ELEVADA)
    }

    /// El primero que no es una opción de este módulo.
    pub fn escenario(&self) -> Option<&OsStr> {
        let es_opcion = |a: &OsStr| [NO_ELEVATE, ELEVADA, VERSION].iter().any(|o| a == *o);
        self.0
            .iter()
            .map(OsString::as_os_str)
            .find(|a| !es_opcion(a))
    }

    /// Los que recibe la copia elevada: los mismos, con la marca adelante. Es una
    /// sola línea porque así los pide Windows.
    pub fn para_la_copia_elevada(&self) -> OsString {
        let mut linea = OsString::from(ELEVADA);
        for argumento in &self.0 {
            linea.push(" ");
            linea.push(entre_comillas(argumento));
        }
        linea
    }

    fn tiene(&self, opcion: &str) -> bool {
        self.0.iter().any(|a| a == opcion)
    }
}

/// Con las reglas de `CommandLineToArgvW`: una barra vale por sí misma, salvo las que
/// están justo antes de una comilla, que van dobles.
fn entre_comillas(argumento: &OsStr) -> OsString {
    const COMILLA: u16 = b'"' as u16;
    const BARRA: u16 = b'\\' as u16;
    let mut salida = vec![COMILLA];
    let mut barras = 0;
    for unidad in argumento.encode_wide() {
        if unidad == COMILLA {
            // Las barras otra vez, y una más para la comilla.
            salida.extend(iter::repeat_n(BARRA, barras + 1));
        }
        barras = if unidad == BARRA { barras + 1 } else { 0 };
        salida.push(unidad);
    }
    salida.extend(iter::repeat_n(BARRA, barras));
    salida.push(COMILLA);
    OsString::from_wide(&salida)
}

/// Abre este mismo ejecutable como administrador, en una consola nueva. Vuelve
/// recién cuando el usuario contesta el pedido, y rechazarlo también es un error.
pub fn abrir_copia_elevada(argumentos: &Argumentos) -> io::Result<()> {
    // Siempre la ruta completa: con un nombre suelto, Windows lo buscaría.
    let ejecutable = std::env::current_exe()?;
    let carpeta = ejecutable.parent().ok_or(io::ErrorKind::NotFound)?;

    let verbo = terminado_en_0("runas".as_ref());
    let archivo = terminado_en_0(ejecutable.as_os_str());
    let parametros = terminado_en_0(&argumentos.para_la_copia_elevada());
    // No la actual, que puede tener una DLL ajena.
    let carpeta = terminado_en_0(carpeta.as_os_str());
    let mut pedido = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // Que termine antes de volver, porque la app se cierra enseguida, y que no
        // muestre una ventana de error: si falla, la app sigue sin permisos.
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: verbo.as_ptr(),
        lpFile: archivo.as_ptr(),
        lpParameters: parametros.as_ptr(),
        lpDirectory: carpeta.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // SAFETY: los textos terminan en 0 y viven durante la llamada, y el tamaño es el
    // de la estructura. `ShellExecuteExW` pide COM iniciado en el hilo; si no se pudo,
    // igual funciona en casi todos los casos.
    unsafe {
        CoInitializeEx(
            ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        if ShellExecuteExW(&mut pedido) == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

fn terminado_en_0(texto: &OsStr) -> Vec<u16> {
    texto.encode_wide().chain([0]).collect()
}
