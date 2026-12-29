use std::error::Error;
use std::process::ExitCode;
use std::time::Instant;
use std::{io, panic};

use pcmonitor::dashboard::{Dashboard, Orden};
use pcmonitor::elevacion::{self, Argumentos};
use pcmonitor::fuente_lhm::FuenteLhm;
use pcmonitor::registro::RegistroDeWindows;
use pcmonitor::sistema;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event};

fn main() -> ExitCode {
    let argumentos = Argumentos::new(std::env::args_os().skip(1));
    // Antes que nada: no tiene que pedir permisos.
    if argumentos.pide_la_version() {
        println!("pcmonitor {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    // Si el usuario lo rechaza o Windows no puede, la app corre acá mismo y un banner
    // avisa que faltan permisos.
    if lee_esta_pc(&argumentos)
        && argumentos.hay_que_pedir_permiso(sistema::es_admin())
        && elevacion::abrir_copia_elevada(&argumentos).is_ok()
    {
        println!("pcmonitor se abrió como administrador en otra ventana.");
        return ExitCode::SUCCESS;
    }

    // Un panic ya mostró su mensaje al llegar acá.
    let termino_bien = panic::catch_unwind(|| match correr(&argumentos) {
        Ok(()) => true,
        Err(error) => {
            eprintln!("pcmonitor: {error}");
            false
        }
    })
    .unwrap_or(false);
    if termino_bien {
        return ExitCode::SUCCESS;
    }
    if argumentos.es_la_copia_elevada() {
        // Su ventana se cierra con la app y se llevaría el mensaje.
        eprintln!("\nApretá Enter para cerrar.");
        let _ = io::stdin().read_line(&mut String::new());
    }
    ExitCode::FAILURE
}

fn correr(argumentos: &Argumentos) -> Result<(), Box<dyn Error>> {
    let mut dashboard = abrir_dashboard(argumentos)?;
    // Restaura la terminal al volver, también con un error o un panic.
    ratatui::run(|terminal| mostrar(terminal, &mut dashboard))
}

fn mostrar(
    terminal: &mut DefaultTerminal,
    dashboard: &mut Dashboard,
) -> Result<(), Box<dyn Error>> {
    loop {
        dashboard.avanzar(Instant::now())?;
        terminal.draw(|frame| dashboard.dibujar(frame))?;
        if event::poll(dashboard.espera(Instant::now()))?
            && let Event::Key(tecla) = event::read()?
            && dashboard.tecla(tecla) == Orden::Salir
        {
            return Ok(());
        }
    }
}

/// En desarrollo, el primer argumento que no es una opción elige el escenario falso,
/// o `real` para leer esta PC.
#[cfg(debug_assertions)]
fn abrir_dashboard(argumentos: &Argumentos) -> Result<Dashboard, Box<dyn Error>> {
    use pcmonitor::fuente_falsa::{Escenario, FuenteFalsa};

    let escenario = match argumentos.escenario() {
        Some(_) if lee_esta_pc(argumentos) => return abrir_dashboard_real(),
        Some(nombre) => Escenario::con_nombre(&nombre.to_string_lossy())?,
        None => Escenario::Normal,
    };
    Ok(Dashboard::new(
        Box::new(FuenteFalsa::new(escenario)),
        Some(escenario.nombre().into()),
        sistema::hora_local,
        sistema::con_animaciones(),
        None,
    ))
}

/// Los datos falsos no necesitan permisos.
#[cfg(debug_assertions)]
fn lee_esta_pc(argumentos: &Argumentos) -> bool {
    argumentos.escenario().is_some_and(|e| e == "real")
}

#[cfg(not(debug_assertions))]
fn lee_esta_pc(_: &Argumentos) -> bool {
    true
}

#[cfg(not(debug_assertions))]
fn abrir_dashboard(_: &Argumentos) -> Result<Dashboard, Box<dyn Error>> {
    abrir_dashboard_real()
}

fn abrir_dashboard_real() -> Result<Dashboard, Box<dyn Error>> {
    let ejecutable = std::env::current_exe()?;
    let carpeta = ejecutable
        .parent()
        .ok_or("el ejecutable no tiene carpeta")?;
    let fuente = Box::new(FuenteLhm::lanzar(carpeta)?);
    Ok(Dashboard::new(
        fuente,
        None,
        sistema::hora_local,
        sistema::con_animaciones(),
        Some(Box::new(RegistroDeWindows::default())),
    ))
}
