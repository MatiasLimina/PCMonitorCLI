use std::error::Error;
use std::process::ExitCode;
use std::time::Instant;

use pcmonitor::dashboard::{Dashboard, Orden};
use pcmonitor::fuente::ErrorFatal;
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

#[cfg(debug_assertions)]
fn abrir_dashboard() -> Result<Dashboard, ErrorFatal> {
    use pcmonitor::fuente_falsa::{Escenario, FuenteFalsa};

    let escenario = match std::env::args().nth(1) {
        Some(nombre) => Escenario::con_nombre(&nombre)?,
        None => Escenario::Normal,
    };
    Ok(Dashboard::new(
        Box::new(FuenteFalsa::new(escenario)),
        Some(escenario.nombre().into()),
    ))
}

#[cfg(not(debug_assertions))]
fn abrir_dashboard() -> Result<Dashboard, ErrorFatal> {
    Err(ErrorFatal(
        "esta versión todavía no lee los Sensores reales".into(),
    ))
}
