use crate::tipos::{config_dir, PerfilVpn, Tema};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigApp {
    pub tema: Tema,
    #[serde(default)]
    pub perfiles: Vec<PerfilVpn>,
    #[serde(default)]
    pub ocultos: Vec<String>,
}

impl Default for ConfigApp {
    fn default() -> Self {
        Self {
            tema: Tema::VpnDark,
            perfiles: Vec::new(),
            ocultos: Vec::new(),
        }
    }
}

impl ConfigApp {
    pub fn cargar() -> Self {
        let ruta = config_dir().join("config.json");
        if let Ok(txt) = fs::read_to_string(&ruta) {
            if let Ok(cfg) = serde_json::from_str::<ConfigApp>(&txt) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn guardar(&self) {
        let dir = config_dir();
        let _ = fs::create_dir_all(&dir);
        let ruta = dir.join("config.json");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(ruta, json);
        }
    }
}

pub fn copiar_al_portapapeles(texto: &str) -> Result<(), String> {
    let programas: &[(&str, &[&str])] = if cfg!(target_os = "macos") {
        &[("pbcopy", &[])]
    } else {
        &[
            ("wl-copy", &[]),
            ("xclip", &["-selection", "clipboard"]),
            ("xsel", &["--clipboard", "--input"]),
        ]
    };
    for (prog, args) in programas {
        if let Ok(mut child) = Command::new(prog)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(texto.as_bytes());
            }
            if child.wait().map(|s| s.success()).unwrap_or(false) {
                return Ok(());
            }
        }
    }
    Err("No se encontró utilidad de portapapeles".into())
}
