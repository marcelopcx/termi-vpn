mod app;
mod estado;
mod motor;
mod tipos;
mod ui;

use crate::app::{construir_lista_perfiles, App};
use crate::estado::ConfigApp;
use crate::motor::{conectar, consultar_estado, desconectar, necesita_sudo_interactivo};
use crate::tipos::EstadoConexion;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::Terminal;
use std::io;
use std::process::Command;
use std::time::Duration;

fn main() -> io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(first) = args.first().map(|s| s.as_str()) {
        match first {
            "-h" | "--help" => {
                println!(
                    "termi-vpn {} — Gestor de conexiones VPN para la terminal\n\n\
                     Uso:\n  \
                     termi-vpn                         Abre la interfaz interactiva\n  \
                     termi-vpn status                  Muestra el estado de todas tus VPNs\n  \
                     termi-vpn up <alias|nombre>       Conecta una VPN (ej. ts, wg, aws)\n  \
                     termi-vpn down <alias|nombre>     Desconecta una VPN\n  \
                     termi-vpn toggle <alias|nombre>   Alterna una VPN\n  \
                     termi-vpn --demo                  Vista interactiva con datos de ejemplo",
                    env!("CARGO_PKG_VERSION")
                );
                return Ok(());
            }
            "-v" | "--version" => {
                println!("termi-vpn {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "status" => {
                ejecutar_cli_status();
                return Ok(());
            }
            "up" | "down" | "toggle" => {
                let target = args.get(1).map(|s| s.as_str()).unwrap_or("");
                if target.is_empty() {
                    eprintln!("Uso: termi-vpn {first} <alias|nombre>");
                    std::process::exit(1);
                }
                ejecutar_cli_accion(first, target);
                return Ok(());
            }
            "--demo" => {
                return ejecutar_tui(true);
            }
            _ => {
                // Atajo directo: `termi-vpn ts` / `termi-vpn wg` / `termi-vpn aws` alterna esa VPN
                ejecutar_cli_accion("toggle", first);
                return Ok(());
            }
        }
    }

    ejecutar_tui(false)
}

fn ejecutar_cli_status() {
    let cfg = ConfigApp::cargar();
    let perfiles = construir_lista_perfiles(&cfg);
    for p in perfiles {
        let rt = consultar_estado(&p);
        let (dot, txt) = match rt.estado {
            EstadoConexion::Conectada => ("\x1b[32m●\x1b[0m", "\x1b[32mactiva\x1b[0m"),
            EstadoConexion::Conectando => ("\x1b[33m◐\x1b[0m", "\x1b[33mconectando\x1b[0m"),
            _ => ("\x1b[31m○\x1b[0m", "\x1b[2mapagada\x1b[0m"),
        };
        let ip_s = rt.ip.map(|i| format!("  ({i})")).unwrap_or_default();
        println!("{dot} {:<26} [{:<4}] {txt}{ip_s}", p.nombre, p.alias);
    }
}

fn ejecutar_cli_accion(accion: &str, target: &str) {
    let cfg = ConfigApp::cargar();
    let perfiles = construir_lista_perfiles(&cfg);
    let q = target.to_lowercase();
    let Some(perfil) = perfiles.into_iter().find(|p| {
        p.alias.to_lowercase() == q
            || p.nombre.to_lowercase() == q
            || p.nombre.to_lowercase().contains(&q)
    }) else {
        eprintln!("No se encontró ninguna VPN con alias o nombre '{target}'.");
        std::process::exit(1);
    };

    let rt = consultar_estado(&perfil);
    let quiere_conectar = match accion {
        "up" => true,
        "down" => false,
        _ => rt.estado != EstadoConexion::Conectada,
    };

    if necesita_sudo_interactivo(&perfil) {
        println!("Se requieren permisos de administrador para {}...", perfil.nombre);
        let ok = Command::new("sudo")
            .arg("-v")
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            eprintln!("Autenticación cancelada.");
            std::process::exit(1);
        }
    }

    let res = if quiere_conectar {
        conectar(&perfil)
    } else {
        desconectar(&perfil)
    };
    match res {
        Ok(msg) => println!("✔ {msg}"),
        Err(e) => {
            eprintln!("✖ {e}");
            std::process::exit(1);
        }
    }
}

fn ejecutar_tui(es_demo: bool) -> io::Result<()> {
    let mut app = App::nuevo(es_demo);

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = ejecutar_bucle(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
    terminal.show_cursor()?;
    res
}

fn ejecutar_bucle(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    while !app.salir {
        app.tick_update();
        terminal.draw(|f| ui::dibujar(f, app))?;

        if let Some(pend) = app.sudo_pendiente.take() {
            disable_raw_mode()?;
            execute!(terminal.backend_mut(), LeaveAlternateScreen, DisableMouseCapture)?;
            terminal.show_cursor()?;

            println!(
                "\nPermisos de administrador necesarios para {} (OpenVPN/WireGuard)...",
                pend.perfil.nombre
            );
            let ok = Command::new("sudo")
                .arg("-v")
                .status()
                .map(|s| s.success())
                .unwrap_or(false);

            enable_raw_mode()?;
            execute!(terminal.backend_mut(), EnterAlternateScreen, EnableMouseCapture)?;
            terminal.clear()?;

            if ok {
                app.ejecutar_accion_bg(pend.perfil, pend.conectar);
            } else {
                app.toast("Autenticación sudo cancelada");
            }
            continue;
        }

        if event::poll(Duration::from_millis(33))? {
            match event::read()? {
                Event::Key(k) => app.manejar_tecla(k),
                Event::Mouse(m) => app.manejar_raton(m),
                _ => {}
            }
        }
    }
    Ok(())
}
