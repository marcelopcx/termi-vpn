use crate::tipos::{
    buscar_binario, cmd, run_dir, slug, EstadoConexion, EstadoRuntime, PeerTailscale, PerfilVpn,
    TipoVpn,
};
use std::fs;
use std::path::{Path, PathBuf};

pub fn descubrir_perfiles() -> Vec<PerfilVpn> {
    let mut out = Vec::new();

    // 1. Tailscale
    if buscar_binario("tailscale").is_some() {
        out.push(PerfilVpn {
            id: "auto_tailscale".into(),
            nombre: "Tailscale".into(),
            alias: "ts".into(),
            tipo: TipoVpn::Tailscale,
            destino: String::new(),
            cmd_down: String::new(),
            cmd_status: String::new(),
            auto_detectado: true,
        });
    }

    // 2. macOS scutil --nc list (WireGuard NetworkExtension + VPNs nativas)
    if cfg!(target_os = "macos") {
        if let Ok(output) = cmd("scutil").args(["--nc", "list"]).output() {
            let txt = String::from_utf8_lossy(&output.stdout);
            let mut wg_usado = false;
            for linea in txt.lines() {
                if !linea.contains("VPN (") {
                    continue;
                }
                if linea.contains("io.tailscale.") {
                    continue; // Tailscale se controla mejor por CLI oficial
                }
                let Some(nombre_srv) = extraer_entre_comillas(linea) else {
                    continue;
                };
                let es_wg = linea.contains("com.wireguard.");
                let tipo = if es_wg {
                    TipoVpn::WireGuardScutil
                } else {
                    TipoVpn::MacOsVpn
                };
                let alias = if es_wg && !wg_usado {
                    wg_usado = true;
                    "wg".into()
                } else {
                    slug(&nombre_srv)
                };
                let nombre_vis = if es_wg {
                    format!("WireGuard · {nombre_srv}")
                } else {
                    nombre_srv.clone()
                };
                out.push(PerfilVpn {
                    id: format!("auto_scutil_{}", slug(&nombre_srv)),
                    nombre: nombre_vis,
                    alias,
                    tipo,
                    destino: nombre_srv,
                    cmd_down: String::new(),
                    cmd_status: String::new(),
                    auto_detectado: true,
                });
            }
        }
    }

    // 3. Perfiles de AWS VPN Client (~/.config/AWSVPNClient/ConnectionProfiles)
    let home = std::env::var("HOME").unwrap_or_default();
    let aws_profiles = PathBuf::from(&home).join(".config/AWSVPNClient/ConnectionProfiles");
    if let Ok(txt) = fs::read_to_string(&aws_profiles) {
        if let Ok(json) = serde_json::from_str::<serde_json::Value>(&txt) {
            if let Some(arr) = json.get("ConnectionProfiles").and_then(|v| v.as_array()) {
                for (i, item) in arr.iter().enumerate() {
                    let pname = item
                        .get("ProfileName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("AWS VPN");
                    let ovpn = item
                        .get("OvpnConfigFilePath")
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    if ovpn.is_empty() || !Path::new(ovpn).exists() {
                        continue;
                    }
                    let alias = if i == 0 {
                        "aws".into()
                    } else {
                        format!("aws-{}", slug(pname))
                    };
                    out.push(PerfilVpn {
                        id: format!("auto_aws_{}", slug(pname)),
                        nombre: format!("AWS VPN · {pname}"),
                        alias,
                        tipo: TipoVpn::OpenVpn,
                        destino: ovpn.to_string(),
                        cmd_down: String::new(),
                        cmd_status: String::new(),
                        auto_detectado: true,
                    });
                }
            }
        }
    }

    // 4. Archivos .conf en carpetas estándar de WireGuard
    for dir in [
        PathBuf::from("/opt/homebrew/etc/wireguard"),
        PathBuf::from("/etc/wireguard"),
        PathBuf::from(&home).join(".config/wireguard"),
    ] {
        if let Ok(entries) = fs::read_dir(&dir) {
            for e in entries.flatten() {
                let p = e.path();
                if p.extension().and_then(|s| s.to_str()) == Some("conf") {
                    let stem = p
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| "wg0".into());
                    out.push(PerfilVpn {
                        id: format!("auto_wgconf_{}", slug(&stem)),
                        nombre: format!("WireGuard · {stem}"),
                        alias: slug(&stem),
                        tipo: TipoVpn::WireGuardConf,
                        destino: p.to_string_lossy().to_string(),
                        cmd_down: String::new(),
                        cmd_status: String::new(),
                        auto_detectado: true,
                    });
                }
            }
        }
    }

    out
}

pub fn consultar_estado(perfil: &PerfilVpn) -> EstadoRuntime {
    match perfil.tipo {
        TipoVpn::Tailscale => estado_tailscale(),
        TipoVpn::WireGuardScutil | TipoVpn::MacOsVpn => estado_scutil(&perfil.destino),
        TipoVpn::WireGuardConf => estado_wg_conf(&perfil.destino),
        TipoVpn::OpenVpn => estado_openvpn(perfil),
        TipoVpn::Comando => estado_comando(perfil),
    }
}

fn estado_tailscale() -> EstadoRuntime {
    let mut st = EstadoRuntime::default();
    let Ok(out) = cmd("tailscale").args(["status", "--json"]).output() else {
        st.detalle = "CLI tailscale no encontrada".into();
        return st;
    };
    let Ok(json) = serde_json::from_slice::<serde_json::Value>(&out.stdout) else {
        st.detalle = "No se pudo leer estado de Tailscale".into();
        return st;
    };

    let backend = json
        .get("BackendState")
        .and_then(|v| v.as_str())
        .unwrap_or("Stopped");

    st.estado = match backend {
        "Running" => EstadoConexion::Conectada,
        "Starting" => EstadoConexion::Conectando,
        _ => EstadoConexion::Desconectada,
    };

    if let Some(self_node) = json.get("Self") {
        st.ip = self_node
            .get("TailscaleIPs")
            .and_then(|a| a.as_array())
            .and_then(|a| a.first())
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        st.servidor = self_node
            .get("DNSName")
            .and_then(|v| v.as_str())
            .map(|s| s.trim_end_matches('.').to_string());
    }

    if let Some(peers_obj) = json.get("Peer").and_then(|v| v.as_object()) {
        let mut peers = Vec::new();
        for (_, p) in peers_obj {
            let nombre = p
                .get("HostName")
                .and_then(|v| v.as_str())
                .unwrap_or("peer")
                .to_string();
            let ip = p
                .get("TailscaleIPs")
                .and_then(|a| a.as_array())
                .and_then(|a| a.first())
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let online = p.get("Online").and_then(|v| v.as_bool()).unwrap_or(false);
            let es_exit_node = p
                .get("ExitNodeOption")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let exit_activo = p.get("ExitNode").and_then(|v| v.as_bool()).unwrap_or(false);
            peers.push(PeerTailscale {
                nombre,
                ip,
                online,
                es_exit_node,
                exit_activo,
            });
        }
        peers.sort_by(|a, b| b.online.cmp(&a.online).then_with(|| a.nombre.cmp(&b.nombre)));
        let activos = peers.iter().filter(|p| p.online).count();
        let exit_nom = peers
            .iter()
            .find(|p| p.exit_activo)
            .map(|p| format!(" · Exit node: {}", p.nombre))
            .unwrap_or_default();
        st.detalle = format!("Backend: {backend} · {activos}/{} peers en línea{exit_nom}", peers.len());
        st.peers = peers;
    } else {
        st.detalle = format!("Backend: {backend}");
    }
    st
}

fn estado_scutil(servicio: &str) -> EstadoRuntime {
    let mut st = EstadoRuntime::default();
    let Ok(out) = cmd("scutil").args(["--nc", "status", servicio]).output() else {
        st.detalle = "Error ejecutando scutil".into();
        return st;
    };
    let txt = String::from_utf8_lossy(&out.stdout);
    let primera = txt.lines().next().unwrap_or("Disconnected").trim();
    st.estado = match primera {
        "Connected" => EstadoConexion::Conectada,
        "Connecting" => EstadoConexion::Conectando,
        _ => EstadoConexion::Desconectada,
    };

    for l in txt.lines() {
        let lt = l.trim();
        if let Some(rest) = lt.strip_prefix("InterfaceName :") {
            st.interfaz = Some(rest.trim().to_string());
        } else if let Some(rest) = lt.strip_prefix("ServerAddress :") {
            st.servidor = Some(rest.trim().to_string());
        } else if let Some(rest) = lt.strip_prefix("ConnectTime :") {
            if let Ok(seg) = rest.trim().parse::<u64>() {
                st.detalle = format!("Activa hace {}", formato_uptime(seg));
            }
        }
    }
    if let Some(iface) = &st.interfaz {
        if let Ok(if_out) = cmd("ifconfig").arg(iface).output() {
            let if_txt = String::from_utf8_lossy(&if_out.stdout);
            for l in if_txt.lines() {
                let lt = l.trim();
                if let Some(rest) = lt.strip_prefix("inet ") {
                    if let Some(ip) = rest.split_whitespace().next() {
                        st.ip = Some(ip.to_string());
                        break;
                    }
                }
            }
        }
    }
    if st.detalle.is_empty() {
        st.detalle = format!("Servicio macOS: \"{servicio}\" ({primera})");
    }
    st
}

fn estado_wg_conf(ruta: &str) -> EstadoRuntime {
    let mut st = EstadoRuntime::default();
    let iface = Path::new(ruta)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("wg0");
    if let Ok(out) = cmd("wg").args(["show", iface]).output() {
        if out.status.success() && !out.stdout.is_empty() {
            st.estado = EstadoConexion::Conectada;
            st.interfaz = Some(iface.into());
            st.detalle = format!("Interfaz WireGuard {iface} activa");
            return st;
        }
    }
    st.detalle = format!("Archivo: {ruta}");
    st
}

fn estado_openvpn(perfil: &PerfilVpn) -> EstadoRuntime {
    let mut st = EstadoRuntime::default();
    st.servidor = extraer_remote_ovpn(&perfil.destino);

    let pid_file = pid_path_openvpn(perfil);
    let log_file = log_path_openvpn(perfil);

    let mut pid_vivo: Option<u32> = None;
    if let Ok(pid_txt) = fs::read_to_string(&pid_file) {
        if let Ok(pid) = pid_txt.trim().parse::<u32>() {
            if proceso_existe(pid) {
                pid_vivo = Some(pid);
            } else {
                let _ = fs::remove_file(&pid_file);
            }
        }
    }

    // También detectar si hay un openvpn corriendo externamente (ej. AWS VPN Client)
    let proceso_ext = if pid_vivo.is_none() {
        cmd("pgrep")
            .args(["-f", "openvpn"])
            .output()
            .map(|o| o.status.success() && !o.stdout.is_empty())
            .unwrap_or(false)
    } else {
        false
    };

    if pid_vivo.is_some() || proceso_ext {
        let log_txt = fs::read_to_string(&log_file).unwrap_or_default();
        if pid_vivo.is_some() && !log_txt.is_empty() && !log_txt.contains("Initialization Sequence Completed") {
            st.estado = EstadoConexion::Conectando;
            st.detalle = "Estableciendo túnel OpenVPN...".into();
        } else {
            st.estado = EstadoConexion::Conectada;
            if let Some(ip) = extraer_ip_log_openvpn(&log_txt) {
                st.ip = Some(ip);
            }
            if let Some(iface) = extraer_iface_log_openvpn(&log_txt) {
                st.interfaz = Some(iface);
            }
            st.detalle = if let Some(pid) = pid_vivo {
                format!("Túnel OpenVPN activo (PID {pid})")
            } else {
                "Túnel OpenVPN activo (proceso externo)".into()
            };
        }
    } else {
        let tiene_bin = buscar_binario("openvpn").is_some();
        st.detalle = if tiene_bin {
            format!("Perfil listo: {}", perfil.destino)
        } else {
            "Requiere `brew install openvpn` para conectar directo por terminal".into()
        };
    }
    st
}

fn estado_comando(perfil: &PerfilVpn) -> EstadoRuntime {
    let mut st = EstadoRuntime::default();
    if perfil.cmd_status.trim().is_empty() {
        st.detalle = "Sin comando de estado configurado".into();
        return st;
    }
    let ok = cmd("sh")
        .args(["-c", &perfil.cmd_status])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    st.estado = if ok {
        EstadoConexion::Conectada
    } else {
        EstadoConexion::Desconectada
    };
    st.detalle = format!("Comando: {}", perfil.destino);
    st
}

pub fn necesita_sudo_interactivo(perfil: &PerfilVpn) -> bool {
    if !perfil.tipo.requiere_sudo() {
        return false;
    }
    !cmd("sudo")
        .args(["-n", "true"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

pub fn conectar(perfil: &PerfilVpn) -> Result<String, String> {
    match perfil.tipo {
        TipoVpn::Tailscale => {
            let mut c = cmd("tailscale");
            c.arg("up");
            if !perfil.destino.trim().is_empty() {
                c.arg(format!("--exit-node={}", perfil.destino.trim()));
            }
            ejecutar_y_capturar(c, "Tailscale conectado ✔")
        }
        TipoVpn::WireGuardScutil | TipoVpn::MacOsVpn => {
            let mut c = cmd("scutil");
            c.args(["--nc", "start", &perfil.destino]);
            ejecutar_y_capturar(c, &format!("{} iniciado ✔", perfil.nombre))
        }
        TipoVpn::WireGuardConf => {
            let wgq = buscar_binario("wg-quick")
                .ok_or_else(|| "Falta `wg-quick` (instala con `brew install wireguard-tools`)".to_string())?;
            let mut c = cmd("sudo");
            c.args(["-n", &wgq, "up", &perfil.destino]);
            ejecutar_y_capturar(c, &format!("{} conectado ✔", perfil.nombre))
        }
        TipoVpn::OpenVpn => {
            let ovpn_bin = buscar_binario("openvpn")
                .ok_or_else(|| "Falta `openvpn` · ejecuta `brew install openvpn` para lanzar AWS/OpenVPN sin GUI".to_string())?;
            let rdir = run_dir();
            let _ = fs::create_dir_all(&rdir);
            let pid_f = pid_path_openvpn(perfil);
            let log_f = log_path_openvpn(perfil);
            let _ = fs::remove_file(&log_f);

            let mut c = cmd("sudo");
            c.args([
                "-n",
                &ovpn_bin,
                "--config",
                &perfil.destino,
                "--daemon",
                "--writepid",
                &pid_f.to_string_lossy(),
                "--log",
                &log_f.to_string_lossy(),
            ]);
            ejecutar_y_capturar(c, &format!("{} conectando (OpenVPN)...", perfil.nombre))
        }
        TipoVpn::Comando => {
            if perfil.destino.trim().is_empty() {
                return Err("Comando de conexión vacío".into());
            }
            let mut c = cmd("sh");
            c.args(["-c", &perfil.destino]);
            ejecutar_y_capturar(c, &format!("{} conectado ✔", perfil.nombre))
        }
    }
}

pub fn desconectar(perfil: &PerfilVpn) -> Result<String, String> {
    match perfil.tipo {
        TipoVpn::Tailscale => {
            let mut c = cmd("tailscale");
            c.arg("down");
            ejecutar_y_capturar(c, "Tailscale desconectado")
        }
        TipoVpn::WireGuardScutil | TipoVpn::MacOsVpn => {
            let mut c = cmd("scutil");
            c.args(["--nc", "stop", &perfil.destino]);
            ejecutar_y_capturar(c, &format!("{} desconectado", perfil.nombre))
        }
        TipoVpn::WireGuardConf => {
            let wgq = buscar_binario("wg-quick")
                .ok_or_else(|| "Falta `wg-quick`".to_string())?;
            let mut c = cmd("sudo");
            c.args(["-n", &wgq, "down", &perfil.destino]);
            ejecutar_y_capturar(c, &format!("{} desconectado", perfil.nombre))
        }
        TipoVpn::OpenVpn => {
            let pid_f = pid_path_openvpn(perfil);
            if let Ok(pid_txt) = fs::read_to_string(&pid_f) {
                let pid = pid_txt.trim().to_string();
                if !pid.is_empty() {
                    let _ = cmd("sudo").args(["-n", "kill", "-TERM", &pid]).status();
                    let _ = fs::remove_file(&pid_f);
                    return Ok(format!("{} desconectado", perfil.nombre));
                }
            }
            let _ = cmd("sudo").args(["-n", "pkill", "-TERM", "-f", "openvpn"]).status();
            Ok(format!("{} desconectado", perfil.nombre))
        }
        TipoVpn::Comando => {
            if perfil.cmd_down.trim().is_empty() {
                return Err("No hay comando de desconexión configurado".into());
            }
            let mut c = cmd("sh");
            c.args(["-c", &perfil.cmd_down]);
            ejecutar_y_capturar(c, &format!("{} desconectado", perfil.nombre))
        }
    }
}

pub fn cambiar_exit_node_tailscale(ip_o_vacio: &str) -> Result<String, String> {
    let mut c = cmd("tailscale");
    c.args(["set", &format!("--exit-node={ip_o_vacio}")]);
    let msg = if ip_o_vacio.is_empty() {
        "Exit node desactivado".into()
    } else {
        format!("Exit node activo: {ip_o_vacio}")
    };
    ejecutar_y_capturar(c, &msg)
}

pub fn leer_ultimos_logs_openvpn(perfil: &PerfilVpn) -> Vec<String> {
    if perfil.tipo != TipoVpn::OpenVpn {
        return Vec::new();
    }
    let log_f = log_path_openvpn(perfil);
    let Ok(txt) = fs::read_to_string(&log_f) else {
        return Vec::new();
    };
    let todas: Vec<String> = txt.lines().map(|l| l.to_string()).collect();
    let ini = todas.len().saturating_sub(14);
    todas[ini..].to_vec()
}

pub fn consultar_ip_publica() -> Option<String> {
    let out = cmd("curl")
        .args(["-4", "-sS", "--max-time", "4", "https://ipinfo.io/json"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let j: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let ip = j.get("ip").and_then(|v| v.as_str())?;
    let country = j.get("country").and_then(|v| v.as_str()).unwrap_or("");
    let city = j.get("city").and_then(|v| v.as_str()).unwrap_or("");
    if !country.is_empty() && !city.is_empty() {
        Some(format!("{ip} ({city}, {country})"))
    } else if !country.is_empty() {
        Some(format!("{ip} ({country})"))
    } else {
        Some(ip.to_string())
    }
}

fn ejecutar_y_capturar(mut c: std::process::Command, ok_msg: &str) -> Result<String, String> {
    let out = c.output().map_err(|e| format!("Error ejecutando comando: {e}"))?;
    if out.status.success() {
        Ok(ok_msg.to_string())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let std = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let detalle = if !err.is_empty() { err } else { std };
        Err(if detalle.is_empty() {
            format!("El comando salió con código {:?}", out.status.code())
        } else {
            detalle.lines().next().unwrap_or(&detalle).to_string()
        })
    }
}

fn pid_path_openvpn(perfil: &PerfilVpn) -> PathBuf {
    run_dir().join(format!("{}.pid", slug(&perfil.id)))
}

fn log_path_openvpn(perfil: &PerfilVpn) -> PathBuf {
    run_dir().join(format!("{}.log", slug(&perfil.id)))
}

fn proceso_existe(pid: u32) -> bool {
    cmd("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn extraer_entre_comillas(s: &str) -> Option<String> {
    let a = s.find('"')?;
    let b = s[a + 1..].find('"')?;
    Some(s[a + 1..a + 1 + b].to_string())
}

fn extraer_remote_ovpn(ruta: &str) -> Option<String> {
    let txt = fs::read_to_string(ruta).ok()?;
    for l in txt.lines() {
        let lt = l.trim();
        if let Some(rest) = lt.strip_prefix("remote ") {
            let mut parts = rest.split_whitespace();
            let host = parts.next()?;
            let port = parts.next().unwrap_or("443");
            return Some(format!("{host}:{port}"));
        }
    }
    None
}

fn extraer_ip_log_openvpn(log: &str) -> Option<String> {
    for l in log.lines().rev() {
        if let Some(pos) = l.find("ifconfig ") {
            let rest = &l[pos + 9..];
            let mut parts = rest.split_whitespace();
            let _iface = parts.next();
            if let Some(ip) = parts.next() {
                if ip.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false) {
                    return Some(ip.to_string());
                }
            }
        }
    }
    None
}

fn extraer_iface_log_openvpn(log: &str) -> Option<String> {
    for l in log.lines().rev() {
        if let Some(pos) = l.find("Opened utun device ") {
            return Some(l[pos + 19..].trim().to_string());
        }
    }
    None
}

fn formato_uptime(seg: u64) -> String {
    let h = seg / 3600;
    let m = (seg % 3600) / 60;
    let s = seg % 60;
    if h > 0 {
        format!("{h}h {m:02}m")
    } else if m > 0 {
        format!("{m}m {s:02}s")
    } else {
        format!("{s}s")
    }
}
