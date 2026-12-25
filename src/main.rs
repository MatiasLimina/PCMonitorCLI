use std::error::Error;
use std::process::ExitCode;
use std::time::Instant;

use pcmonitor::dashboard::{Dashboard, Orden};
use pcmonitor::fuente_lhm::FuenteLhm;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event};

fn main() -> ExitCode {
    match correr() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("pcmonitor: {error}");
            ExitCode::FAILURE
        }
    }
}

fn correr() -> Result<(), Box<dyn Error>> {
    let mut dashboard = abrir_dashboard()?;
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

/// En desarrollo, el primer argumento elige el escenario falso, o `real` para
/// leer esta PC.
#[cfg(debug_assertions)]
fn abrir_dashboard() -> Result<Dashboard, Box<dyn Error>> {
    use pcmonitor::fuente_falsa::{Escenario, FuenteFalsa};

    let escenario = match std::env::args().nth(1).as_deref() {
        Some("real") => return abrir_dashboard_real(),
        Some(nombre) => Escenario::con_nombre(nombre)?,
        None => Escenario::Normal,
    };
    Ok(Dashboard::new(
        Box::new(FuenteFalsa::new(escenario)),
        Some(escenario.nombre().into()),
    ))
}

#[cfg(not(debug_assertions))]
fn abrir_dashboard() -> Result<Dashboard, Box<dyn Error>> {
    abrir_dashboard_real()
}

fn abrir_dashboard_real() -> Result<Dashboard, Box<dyn Error>> {
    let ejecutable = std::env::current_exe()?;
    let carpeta = ejecutable
        .parent()
        .ok_or("el ejecutable no tiene carpeta")?;
    Ok(Dashboard::new(Box::new(FuenteLhm::lanzar(carpeta)?), None))
}
