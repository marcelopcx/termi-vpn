use ratatui::style::Color;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tema {
    VpnDark,
    CatppuccinMocha,
    TokyoNight,
    GruvboxDark,
    Nord,
}

impl Tema {
    pub fn siguiente(self) -> Self {
        match self {
            Self::VpnDark => Self::CatppuccinMocha,
            Self::CatppuccinMocha => Self::TokyoNight,
            Self::TokyoNight => Self::GruvboxDark,
            Self::GruvboxDark => Self::Nord,
            Self::Nord => Self::VpnDark,
        }
    }

    pub fn nombre(self) -> &'static str {
        match self {
            Self::VpnDark => "VPN Dark",
            Self::CatppuccinMocha => "Catppuccin",
            Self::TokyoNight => "Tokyo Night",
            Self::GruvboxDark => "Gruvbox",
            Self::Nord => "Nord",
        }
    }

    pub fn paleta(self) -> Paleta {
        match self {
            Self::VpnDark => Paleta {
                canvas: Color::Rgb(15, 19, 26),
                sidebar: Color::Rgb(19, 24, 33),
                panel: Color::Rgb(26, 33, 45),
                sel: Color::Rgb(35, 50, 68),
                borde: Color::Rgb(46, 58, 76),
                borde_activo: Color::Rgb(52, 211, 153),
                texto: Color::Rgb(233, 238, 246),
                tenue: Color::Rgb(136, 150, 171),
                acento: Color::Rgb(52, 211, 153),
                acento_oscuro: Color::Rgb(13, 24, 22),
                azul: Color::Rgb(96, 165, 250),
                exito: Color::Rgb(74, 222, 128),
                aviso: Color::Rgb(251, 191, 36),
                peligro: Color::Rgb(248, 113, 113),
                morado: Color::Rgb(192, 132, 252),
            },
            Self::CatppuccinMocha => Paleta {
                canvas: Color::Rgb(30, 30, 46),
                sidebar: Color::Rgb(24, 24, 37),
                panel: Color::Rgb(36, 36, 54),
                sel: Color::Rgb(49, 50, 68),
                borde: Color::Rgb(69, 71, 90),
                borde_activo: Color::Rgb(166, 227, 161),
                texto: Color::Rgb(205, 214, 244),
                tenue: Color::Rgb(147, 153, 178),
                acento: Color::Rgb(166, 227, 161),
                acento_oscuro: Color::Rgb(24, 24, 37),
                azul: Color::Rgb(137, 180, 250),
                exito: Color::Rgb(166, 227, 161),
                aviso: Color::Rgb(249, 226, 175),
                peligro: Color::Rgb(243, 139, 168),
                morado: Color::Rgb(203, 166, 247),
            },
            Self::TokyoNight => Paleta {
                canvas: Color::Rgb(26, 27, 38),
                sidebar: Color::Rgb(22, 22, 30),
                panel: Color::Rgb(36, 40, 59),
                sel: Color::Rgb(49, 56, 86),
                borde: Color::Rgb(65, 72, 104),
                borde_activo: Color::Rgb(115, 218, 202),
                texto: Color::Rgb(192, 202, 245),
                tenue: Color::Rgb(120, 128, 168),
                acento: Color::Rgb(115, 218, 202),
                acento_oscuro: Color::Rgb(22, 22, 30),
                azul: Color::Rgb(122, 162, 247),
                exito: Color::Rgb(158, 206, 106),
                aviso: Color::Rgb(224, 175, 104),
                peligro: Color::Rgb(247, 118, 142),
                morado: Color::Rgb(187, 154, 247),
            },
            Self::GruvboxDark => Paleta {
                canvas: Color::Rgb(29, 32, 33),
                sidebar: Color::Rgb(40, 40, 40),
                panel: Color::Rgb(50, 48, 47),
                sel: Color::Rgb(69, 64, 61),
                borde: Color::Rgb(80, 73, 69),
                borde_activo: Color::Rgb(184, 187, 38),
                texto: Color::Rgb(235, 219, 178),
                tenue: Color::Rgb(168, 153, 132),
                acento: Color::Rgb(184, 187, 38),
                acento_oscuro: Color::Rgb(29, 32, 33),
                azul: Color::Rgb(131, 165, 152),
                exito: Color::Rgb(184, 187, 38),
                aviso: Color::Rgb(250, 189, 47),
                peligro: Color::Rgb(251, 73, 52),
                morado: Color::Rgb(211, 134, 155),
            },
            Self::Nord => Paleta {
                canvas: Color::Rgb(46, 52, 64),
                sidebar: Color::Rgb(38, 44, 54),
                panel: Color::Rgb(59, 66, 82),
                sel: Color::Rgb(67, 76, 94),
                borde: Color::Rgb(76, 86, 106),
                borde_activo: Color::Rgb(163, 190, 140),
                texto: Color::Rgb(236, 239, 244),
                tenue: Color::Rgb(148, 160, 180),
                acento: Color::Rgb(163, 190, 140),
                acento_oscuro: Color::Rgb(38, 44, 54),
                azul: Color::Rgb(136, 192, 208),
                exito: Color::Rgb(163, 190, 140),
                aviso: Color::Rgb(235, 203, 139),
                peligro: Color::Rgb(191, 97, 106),
                morado: Color::Rgb(180, 142, 173),
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct Paleta {
    pub canvas: Color,
    pub sidebar: Color,
    pub panel: Color,
    pub sel: Color,
    pub borde: Color,
    pub borde_activo: Color,
    pub texto: Color,
    pub tenue: Color,
    pub acento: Color,
    pub acento_oscuro: Color,
    pub azul: Color,
    pub exito: Color,
    pub aviso: Color,
    pub peligro: Color,
    pub morado: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TipoVpn {
    Tailscale,
    WireGuardScutil,
    WireGuardConf,
    OpenVpn,
    MacOsVpn,
    Comando,
}

impl TipoVpn {
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Tailscale => "Tailscale",
            Self::WireGuardScutil => "WireGuard (macOS)",
            Self::WireGuardConf => "WireGuard (.conf)",
            Self::OpenVpn => "OpenVPN / AWS VPN",
            Self::MacOsVpn => "VPN del sistema (macOS)",
            Self::Comando => "Comando personalizado",
        }
    }

    pub fn insignia(self) -> &'static str {
        match self {
            Self::Tailscale => "TS",
            Self::WireGuardScutil | Self::WireGuardConf => "WG",
            Self::OpenVpn => "OVPN",
            Self::MacOsVpn => "MAC",
            Self::Comando => "CMD",
        }
    }

    pub fn siguiente(self) -> Self {
        match self {
            Self::OpenVpn => Self::WireGuardScutil,
            Self::WireGuardScutil => Self::WireGuardConf,
            Self::WireGuardConf => Self::Tailscale,
            Self::Tailscale => Self::MacOsVpn,
            Self::MacOsVpn => Self::Comando,
            Self::Comando => Self::OpenVpn,
        }
    }

    pub fn requiere_sudo(self) -> bool {
        matches!(self, Self::OpenVpn | Self::WireGuardConf)
    }

    pub fn color(self, p: &Paleta) -> Color {
        match self {
            Self::Tailscale => p.azul,
            Self::WireGuardScutil | Self::WireGuardConf => p.peligro,
            Self::OpenVpn => p.aviso,
            Self::MacOsVpn => p.morado,
            Self::Comando => p.acento,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerfilVpn {
    pub id: String,
    pub nombre: String,
    #[serde(default)]
    pub alias: String,
    pub tipo: TipoVpn,
    /// Servicio scutil, ruta .ovpn / .conf, exit-node de Tailscale, o comando `up`
    pub destino: String,
    /// Comando `down` opcional (solo para TipoVpn::Comando)
    #[serde(default)]
    pub cmd_down: String,
    /// Comando `status` opcional (solo para TipoVpn::Comando; exit 0 = activa)
    #[serde(default)]
    pub cmd_status: String,
    #[serde(default)]
    pub auto_detectado: bool,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoConexion {
    Desconectada,
    Conectando,
    Conectada,
    Error,
}

impl EstadoConexion {
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::Desconectada => "DESCONECTADA",
            Self::Conectando => "CONECTANDO...",
            Self::Conectada => "CONECTADA",
            Self::Error => "ERROR",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PeerTailscale {
    pub nombre: String,
    pub ip: String,
    pub online: bool,
    pub es_exit_node: bool,
    pub exit_activo: bool,
}

#[derive(Debug, Clone)]
pub struct EstadoRuntime {
    pub estado: EstadoConexion,
    pub ip: Option<String>,
    pub interfaz: Option<String>,
    pub servidor: Option<String>,
    pub detalle: String,
    pub peers: Vec<PeerTailscale>,
}

impl Default for EstadoRuntime {
    fn default() -> Self {
        Self {
            estado: EstadoConexion::Desconectada,
            ip: None,
            interfaz: None,
            servidor: None,
            detalle: String::new(),
            peers: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelFoco {
    Lista,
    Detalle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    Normal,
    ModalNueva,
    ModalExitNode,
    Ayuda,
}

pub fn config_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".config").join("termi-vpn")
}

pub fn run_dir() -> PathBuf {
    config_dir().join("run")
}

pub fn cmd(prog: &str) -> Command {
    let mut c = Command::new(prog);
    let path_actual = std::env::var("PATH").unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let extra = format!(
        "{home}/.local/bin:/opt/homebrew/sbin:/opt/homebrew/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
    );
    c.env("PATH", format!("{extra}:{path_actual}"));
    c.stdin(Stdio::null());
    c
}

pub fn buscar_binario(nombre: &str) -> Option<String> {
    for dir in [
        "/opt/homebrew/sbin",
        "/opt/homebrew/bin",
        "/usr/local/sbin",
        "/usr/local/bin",
        "/usr/sbin",
        "/usr/bin",
        "/sbin",
        "/bin",
    ] {
        let p = PathBuf::from(dir).join(nombre);
        if p.exists() {
            return Some(p.to_string_lossy().to_string());
        }
    }
    None
}

pub fn hora_actual() -> String {
    let out = Command::new("date").arg("+%H:%M:%S").output().ok();
    if let Some(o) = out {
        let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if !s.is_empty() {
            return s;
        }
    }
    "--:--:--".into()
}

pub fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in s.trim().chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}
