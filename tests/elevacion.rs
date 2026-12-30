//! La decisión de pedir permisos de administrador y lo que recibe la copia elevada.
//! El pedido de Windows (UAC) se prueba a mano.

use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use pcmonitor::elevacion::Argumentos;
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::System::Threading::DETACHED_PROCESS;
use windows_sys::Win32::UI::Shell::CommandLineToArgvW;

fn argumentos(lista: &[&str]) -> Argumentos {
    Argumentos::new(lista.iter().map(Into::into))
}

#[test]
fn sin_admin_pide_permiso() {
    assert!(argumentos(&[]).hay_que_pedir_permiso(false));
}

#[test]
fn si_ya_es_admin_no_pide_nada() {
    assert!(!argumentos(&[]).hay_que_pedir_permiso(true));
}

#[test]
fn con_no_elevate_no_pide_nada() {
    assert!(!argumentos(&["--no-elevate"]).hay_que_pedir_permiso(false));
    assert!(!argumentos(&["real", "--no-elevate"]).hay_que_pedir_permiso(false));
}

#[test]
fn la_copia_elevada_no_vuelve_a_pedir_aunque_siga_sin_admin() {
    assert!(!argumentos(&["--elevada"]).hay_que_pedir_permiso(false));
}

#[test]
fn el_escenario_se_encuentra_entre_las_opciones() {
    let con_opciones = argumentos(&["--elevada", "--no-elevate", "real"]);
    assert_eq!(con_opciones.escenario().unwrap(), "real");
    assert_eq!(argumentos(&["--no-elevate"]).escenario(), None);
}

/// Separa los argumentos como lo hace Windows, sin el nombre del ejecutable.
fn separar(linea: &OsString) -> Vec<OsString> {
    let mut completa: Vec<u16> = "pcmonitor.exe ".encode_utf16().collect();
    completa.extend(linea.encode_wide());
    completa.push(0);
    let mut cantidad = 0;
    // SAFETY: `completa` termina en 0. Windows devuelve `cantidad` punteros a textos
    // terminados en 0, que se copian antes de liberarlos.
    unsafe {
        let lista = CommandLineToArgvW(completa.as_ptr(), &mut cantidad);
        assert!(!lista.is_null());
        let separados = (1..cantidad as usize)
            .map(|i| {
                let texto = *lista.add(i);
                let largo = (0..).take_while(|&n| *texto.add(n) != 0).count();
                OsString::from_wide(std::slice::from_raw_parts(texto, largo))
            })
            .collect();
        LocalFree(lista.cast());
        separados
    }
}

#[test]
fn la_copia_elevada_recibe_la_marca_y_los_mismos_argumentos() {
    let recibidos = [
        "real",
        "con espacio",
        "con\ttabulación",
        "",
        "dice \"hola\"",
        "\"",
        r"C:\carpeta\",
        r"C:\con espacio\",
        r"C:\con espacio\\",
        "barra y comilla \\\"",
        "\\\\\" --otro",
        "ñandú 🌡",
        "%PATH% & calc | ^",
    ];
    let linea = argumentos(&recibidos).para_la_copia_elevada();
    let mut esperados = vec!["--elevada"];
    esperados.extend(recibidos);
    assert_eq!(separar(&linea), esperados);
}

#[test]
fn conserva_los_argumentos_que_no_son_unicode_valido() {
    // Medio par sustituto: Windows lo permite en un nombre de archivo.
    let raro = OsString::from_wide(&[0x61, 0xD800, 0x20, 0x62]);
    let linea = Argumentos::new([raro.clone()]).para_la_copia_elevada();
    assert_eq!(separar(&linea), ["--elevada".into(), raro]);
}

/// Se borra al terminar el test, también si falla.
struct Carpeta(PathBuf);

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Corre la app en una carpeta sin auxiliar: con `real` falla siempre, y sin llegar
/// a tocar la terminal.
fn app_sin_auxiliar(nombre: &str, argumentos: &[&str], probar: impl FnOnce(Command)) {
    let carpeta = std::env::temp_dir().join(format!("pcmonitor-{nombre}-{}", std::process::id()));
    let carpeta = Carpeta(carpeta);
    fs::create_dir_all(&carpeta.0).unwrap();
    let ejecutable = carpeta.0.join("pcmonitor.exe");
    fs::copy(env!("CARGO_BIN_EXE_pcmonitor"), &ejecutable).unwrap();
    let mut app = Command::new(&ejecutable);
    app.args(argumentos)
        // Sin consola, tampoco puede tocar la de quien corre los tests.
        .creation_flags(DETACHED_PROCESS)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    probar(app);
}

/// Lee hasta que la app pide Enter, revisa que siga abierta y recién ahí lo aprieta.
fn falla_y_espera_enter(mut app: Command) -> (String, Option<i32>) {
    let mut app = app.spawn().unwrap();
    let mut leido = String::new();
    let mut errores = BufReader::new(app.stderr.take().unwrap());
    while !leido.contains("Enter") {
        assert_ne!(errores.read_line(&mut leido).unwrap(), 0, "{leido}");
    }
    std::thread::sleep(std::time::Duration::from_millis(300));
    assert!(app.try_wait().unwrap().is_none(), "se cerró sin esperar");
    app.stdin.take().unwrap().write_all(b"\r\n").unwrap();
    (leido, app.wait().unwrap().code())
}

#[test]
fn si_la_copia_elevada_falla_el_error_queda_a_la_vista() {
    app_sin_auxiliar("error", &["--elevada", "real"], |app| {
        let (leido, codigo) = falla_y_espera_enter(app);
        assert!(leido.contains("Instalación incompleta"), "{leido}");
        assert_eq!(codigo, Some(1));
    });
}

/// Lo único que le pasa el acceso del menú Inicio, que pone el instalador.
#[test]
fn desde_el_acceso_el_error_queda_a_la_vista() {
    app_sin_auxiliar("acceso", &["--elevada"], |app| {
        let (_, codigo) = falla_y_espera_enter(app);
        assert_eq!(codigo, Some(1));
    });
}

/// Los datos falsos existen solo en desarrollo. Sin consola, `ratatui` entra en
/// pánico al abrir la terminal.
#[cfg(debug_assertions)]
#[test]
fn si_la_copia_elevada_entra_en_panico_el_error_queda_a_la_vista() {
    app_sin_auxiliar("panico", &["--elevada", "normal"], |app| {
        let (leido, codigo) = falla_y_espera_enter(app);
        assert!(leido.contains("panicked"), "{leido}");
        assert_eq!(codigo, Some(1));
    });
}

#[test]
fn en_la_terminal_del_usuario_el_error_no_espera_nada() {
    app_sin_auxiliar("directo", &["--no-elevate", "real"], |mut app| {
        let Output { status, stderr, .. } = app.stdin(Stdio::null()).output().unwrap();
        let leido = String::from_utf8(stderr).unwrap();
        assert!(leido.contains("Instalación incompleta"), "{leido}");
        assert!(!leido.contains("Enter"), "{leido}");
        assert_eq!(status.code(), Some(1));
    });
}

/// Sin `--no-elevate`: si pidiera permisos, el test se quedaría esperando al usuario.
#[test]
fn con_version_muestra_el_numero_y_no_pide_permisos() {
    for argumentos in [&["--version"][..], &["real", "--version"]] {
        app_sin_auxiliar("version", argumentos, |mut app| {
            let Output { status, stdout, .. } = app.stdin(Stdio::null()).output().unwrap();
            let esperado = concat!("pcmonitor ", env!("CARGO_PKG_VERSION"), "\n");
            assert_eq!(String::from_utf8(stdout).unwrap(), esperado);
            assert_eq!(status.code(), Some(0));
        });
    }
}
