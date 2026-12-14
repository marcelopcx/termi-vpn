use crate::estado::{copiar_al_portapapeles, ConfigApp};
use crate::motor::{
    cambiar_exit_node_tailscale, conectar, consultar_estado, consultar_ip_publica, desconectar,
    descubrir_perfiles, leer_ultimos_logs_openvpn, necesita_sudo_interactivo,
};
use crate::tipos::{
    hora_actual, slug, EstadoConexion, EstadoRuntime, Modo, PanelFoco, PeerTailscale, PerfilVpn,
    TipoVpn,
};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;
use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

pub enum EventoBg {
    EstadosActualizados(HashMap<String, EstadoRuntime>),
    AccionCompletada {
        id: String,
        ok: bool,
        msg: String,
    },
    IpPublica(Option<String>),
}

#[derive(Debug, Clone)]
pub struct AccionSudoPendiente {
    pub perfil: PerfilVpn,
    pub conectar: bool,
}

pub struct App {
    pub config: ConfigApp,
    pub es_demo: bool,
    pub salir: bool,

    pub perfiles: Vec<PerfilVpn>,
    pub estados: HashMap<String, EstadoRuntime>,
    pub sel: usize,
    pub foco: PanelFoco,
    pub modo: Modo,

    pub ip_publica: Option<String>,
    pub consultando_ip: bool,
    pub logs: Vec<String>,
    pub scroll_logs: usize,

    pub tick: usize,
    pub ultimo_poll: Instant,
    pub poll_en_curso: bool,
    pub accion_en_curso: Option<String>,
    pub sudo_pendiente: Option<AccionSudoPendiente>,

    // Modal nueva VPN
    pub form_nombre: String,
    pub form_alias: String,
    pub form_tipo: TipoVpn,
    pub form_destino: String,
    pub form_down: String,
    pub form_status: String,
    pub form_campo: usize,

    // Modal Exit Node (Tailscale)
    pub sel_exit_node: usize,

    // Hitboxes ratón
    pub area_lista: Rect,
    pub area_detalle: Rect,
    pub hits_lista: Vec<(Rect, usize)>,
    pub hit_boton_toggle: Rect,

    pub toast: Option<(String, Instant)>,

    tx: Sender<EventoBg>,
    rx: Receiver<EventoBg>,
}

impl App {
    pub fn nuevo(es_demo: bool) -> Self {
        let config = ConfigApp::cargar();
        let (tx, rx) = mpsc::channel();

        let (perfiles, estados, logs, ip_pub) = if es_demo {
            datos_demo()
        } else {
            let p = construir_lista_perfiles(&config);
            let logs = vec![format!(
                "[{}] termi-vpn listo · {} conexión(es) detectada(s)",
                hora_actual(),
                p.len()
            )];
            (p, HashMap::new(), logs, None)
        };

        let mut app = Self {
            config,
            es_demo,
            salir: false,
            perfiles,
            estados,
            sel: 0,
            foco: PanelFoco::Lista,
            modo: Modo::Normal,
            ip_publica: ip_pub,
            consultando_ip: false,
            logs,
            scroll_logs: 0,
            tick: 0,
            ultimo_poll: Instant::now() - Duration::from_secs(10),
            poll_en_curso: false,
            accion_en_curso: None,
            sudo_pendiente: None,
            form_nombre: String::new(),
            form_alias: String::new(),
            form_tipo: TipoVpn::OpenVpn,
            form_destino: String::new(),
            form_down: String::new(),
            form_status: String::new(),
            form_campo: 0,
            sel_exit_node: 0,
            area_lista: Rect::default(),
            area_detalle: Rect::default(),
            hits_lista: Vec::new(),
            hit_boton_toggle: Rect::default(),
            toast: None,
            tx,
            rx,
        };

        if !es_demo {
            app.disparar_poll();
            app.disparar_consulta_ip();
        }
        app
    }

    pub fn perfil_actual(&self) -> Option<&PerfilVpn> {
        self.perfiles.get(self.sel)
    }

    pub fn estado_de(&self, id: &str) -> EstadoRuntime {
        self.estados.get(id).cloned().unwrap_or_default()
    }

    pub fn activas_count(&self) -> usize {
        self.perfiles
            .iter()
            .filter(|p| self.estado_de(&p.id).estado == EstadoConexion::Conectada)
            .count()
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("[{}] {}", hora_actual(), msg.into()));
        if self.logs.len() > 200 {
            let exceso = self.logs.len() - 200;
            self.logs.drain(..exceso);
        }
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    pub fn disparar_poll(&mut self) {
        if self.es_demo || self.poll_en_curso {
            return;
        }
        self.poll_en_curso = true;
        self.ultimo_poll = Instant::now();
        let lista = self.perfiles.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut map = HashMap::new();
            for p in &lista {
                map.insert(p.id.clone(), consultar_estado(p));
            }
            let _ = tx.send(EventoBg::EstadosActualizados(map));
        });
    }

    pub fn disparar_consulta_ip(&mut self) {
        if self.es_demo || self.consultando_ip {
            return;
        }
        self.consultando_ip = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let ip = consultar_ip_publica();
            let _ = tx.send(EventoBg::IpPublica(ip));
        });
    }

    pub fn tick_update(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        if let Some((_, t)) = &self.toast {
            if t.elapsed() > Duration::from_secs(4) {
                self.toast = None;
            }
        }
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                EventoBg::EstadosActualizados(map) => {
                    self.poll_en_curso = false;
                    self.estados = map;
                }
                EventoBg::AccionCompletada { id, ok, msg } => {
                    if self.accion_en_curso.as_deref() == Some(&id) {
                        self.accion_en_curso = None;
                    }
                    self.log(msg.clone());
                    self.toast(if ok { msg } else { format!("✖ {msg}") });
                    self.disparar_poll();
                    self.disparar_consulta_ip();
                }
                EventoBg::IpPublica(ip) => {
                    self.consultando_ip = false;
                    self.ip_publica = ip;
                }
            }
        }
        if !self.es_demo && self.ultimo_poll.elapsed() > Duration::from_secs(3) {
            self.disparar_poll();
        }
    }

    pub fn alternar_actual(&mut self) {
        let Some(perfil) = self.perfil_actual().cloned() else {
            return;
        };
        let st = self.estado_de(&perfil.id).estado;
        let quiere_conectar = !matches!(st, EstadoConexion::Conectada | EstadoConexion::Conectando);

        if self.es_demo {
            let nuevo = if quiere_conectar {
                EstadoConexion::Conectada
            } else {
                EstadoConexion::Desconectada
            };
            if let Some(r) = self.estados.get_mut(&perfil.id) {
                r.estado = nuevo;
            }
            let msg = format!(
                "{}: {}",
                perfil.nombre,
                if quiere_conectar { "conectada ✔" } else { "desconectada" }
            );
            self.log(msg.clone());
            self.toast(msg);
            return;
        }

        if necesita_sudo_interactivo(&perfil) {
            self.sudo_pendiente = Some(AccionSudoPendiente {
                perfil,
                conectar: quiere_conectar,
            });
            return;
        }

        self.ejecutar_accion_bg(perfil, quiere_conectar);
    }

    pub fn ejecutar_accion_bg(&mut self, perfil: PerfilVpn, quiere_conectar: bool) {
        let id = perfil.id.clone();
        self.accion_en_curso = Some(id.clone());
        if let Some(r) = self.estados.get_mut(&id) {
            if quiere_conectar {
                r.estado = EstadoConexion::Conectando;
            }
        }
        let accion_txt = if quiere_conectar {
            format!("Conectando {}...", perfil.nombre)
        } else {
            format!("Desconectando {}...", perfil.nombre)
        };
        self.log(accion_txt.clone());
        self.toast(accion_txt);

        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let res = if quiere_conectar {
                conectar(&perfil)
            } else {
                desconectar(&perfil)
            };
            std::thread::sleep(Duration::from_millis(800));
            match res {
                Ok(msg) => {
                    let _ = tx.send(EventoBg::AccionCompletada { id, ok: true, msg });
                }
                Err(msg) => {
                    let _ = tx.send(EventoBg::AccionCompletada { id, ok: false, msg });
                }
            }
        });
    }

    pub fn desconectar_todas(&mut self) {
        let activas: Vec<PerfilVpn> = self
            .perfiles
            .iter()
            .filter(|p| self.estado_de(&p.id).estado == EstadoConexion::Conectada)
            .cloned()
            .collect();
        if activas.is_empty() {
            self.toast("No hay ninguna VPN activa");
            return;
        }
        if self.es_demo {
            for p in &activas {
                if let Some(r) = self.estados.get_mut(&p.id) {
                    r.estado = EstadoConexion::Desconectada;
                }
            }
            self.log(format!("Desconectadas {} VPN(s)", activas.len()));
            self.toast("Todas las VPNs desconectadas");
            return;
        }
        let tx = self.tx.clone();
        let n = activas.len();
        self.toast(format!("Desconectando {n} VPN(s)..."));
        std::thread::spawn(move || {
            for p in &activas {
                let _ = desconectar(p);
            }
            let _ = tx.send(EventoBg::AccionCompletada {
                id: String::new(),
                ok: true,
                msg: format!("Desconectadas {n} VPN(s)"),
            });
        });
    }

    pub fn logs_combinados(&self) -> Vec<String> {
        let mut out = self.logs.clone();
        if let Some(p) = self.perfil_actual() {
            let ovpn_logs = leer_ultimos_logs_openvpn(p);
            if !ovpn_logs.is_empty() {
                out.push("── OpenVPN log ──".into());
                out.extend(ovpn_logs);
            }
        }
        out
    }

    pub fn manejar_tecla(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.salir = true;
            return;
        }
        match self.modo {
            Modo::Normal => self.tecla_normal(key),
            Modo::ModalNueva => self.tecla_modal_nueva(key),
            Modo::ModalExitNode => self.tecla_modal_exit_node(key),
            Modo::Ayuda => {
                if matches!(key.code, KeyCode::Esc | KeyCode::Enter | KeyCode::Char('?') | KeyCode::Char('q')) {
                    self.modo = Modo::Normal;
                }
            }
        }
    }

    fn tecla_normal(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('q') => self.salir = true,
            KeyCode::Char('?') => self.modo = Modo::Ayuda,
            KeyCode::F(2) => {
                self.config.tema = self.config.tema.siguiente();
                self.config.guardar();
                self.toast(format!("Tema: {}", self.config.tema.nombre()));
            }
            KeyCode::Tab | KeyCode::BackTab => {
                self.foco = match self.foco {
                    PanelFoco::Lista => PanelFoco::Detalle,
                    PanelFoco::Detalle => PanelFoco::Lista,
                };
            }
            KeyCode::Down | KeyCode::Char('j') => match self.foco {
                PanelFoco::Lista => {
                    if !self.perfiles.is_empty() {
                        self.sel = (self.sel + 1).min(self.perfiles.len() - 1);
                    }
                }
                PanelFoco::Detalle => self.scroll_logs = self.scroll_logs.saturating_add(1),
            },
            KeyCode::Up | KeyCode::Char('k') => match self.foco {
                PanelFoco::Lista => self.sel = self.sel.saturating_sub(1),
                PanelFoco::Detalle => self.scroll_logs = self.scroll_logs.saturating_sub(1),
            },
            KeyCode::Enter | KeyCode::Char(' ') => self.alternar_actual(),
            KeyCode::Char('r') => {
                self.disparar_poll();
                self.disparar_consulta_ip();
                self.toast("Actualizando estados e IP...");
            }
            KeyCode::Char('p') => {
                self.disparar_consulta_ip();
                self.toast("Consultando IP pública...");
            }
            KeyCode::Char('D') => self.desconectar_todas(),
            KeyCode::Char('n') => {
                self.form_nombre.clear();
                self.form_alias.clear();
                self.form_tipo = TipoVpn::OpenVpn;
                self.form_destino.clear();
                self.form_down.clear();
                self.form_status.clear();
                self.form_campo = 0;
                self.modo = Modo::ModalNueva;
            }
            KeyCode::Char('d') => self.eliminar_o_ocultar_actual(),
            KeyCode::Char('x') => {
                if let Some(p) = self.perfil_actual() {
                    if p.tipo == TipoVpn::Tailscale {
                        self.sel_exit_node = 0;
                        self.modo = Modo::ModalExitNode;
                    } else {
                        self.toast("Exit nodes solo aplica a Tailscale");
                    }
                }
            }
            KeyCode::Char('y') => {
                let ip = self
                    .perfil_actual()
                    .and_then(|p| self.estado_de(&p.id).ip)
                    .or_else(|| self.ip_publica.clone());
                if let Some(txt) = ip {
                    match copiar_al_portapapeles(&txt) {
                        Ok(_) => self.toast(format!("IP copiada: {txt}")),
                        Err(e) => self.toast(e),
                    }
                }
            }
            _ => {}
        }
    }

    fn eliminar_o_ocultar_actual(&mut self) {
        let Some(p) = self.perfil_actual().cloned() else {
            return;
        };
        if p.auto_detectado {
            if !self.config.ocultos.contains(&p.id) {
                self.config.ocultos.push(p.id.clone());
            }
        } else {
            self.config.perfiles.retain(|x| x.id != p.id);
        }
        if !self.es_demo {
            self.config.guardar();
        }
        self.perfiles.remove(self.sel);
        if self.sel >= self.perfiles.len() && !self.perfiles.is_empty() {
            self.sel = self.perfiles.len() - 1;
        }
        self.toast(format!("Quitada: {}", p.nombre));
    }

    fn tecla_modal_nueva(&mut self, key: KeyEvent) {
        let max_campos = if self.form_tipo == TipoVpn::Comando { 6 } else { 4 };
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('u') {
            match self.form_campo {
                0 => self.form_nombre.clear(),
                1 => self.form_alias.clear(),
                3 => self.form_destino.clear(),
                4 => self.form_down.clear(),
                5 => self.form_status.clear(),
                _ => {}
            }
            return;
        }
        match key.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Tab | KeyCode::Down => {
                self.form_campo = (self.form_campo + 1) % max_campos;
            }
            KeyCode::Up => {
                self.form_campo = if self.form_campo == 0 {
                    max_campos - 1
                } else {
                    self.form_campo - 1
                };
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Char(' ') if self.form_campo == 2 => {
                self.form_tipo = self.form_tipo.siguiente();
            }
            KeyCode::Enter => {
                let nom = self.form_nombre.trim().to_string();
                let dest = self.form_destino.trim().to_string();
                if !nom.is_empty() {
                    let alias = if self.form_alias.trim().is_empty() {
                        slug(&nom)
                    } else {
                        slug(&self.form_alias)
                    };
                    let perfil = PerfilVpn {
                        id: format!("custom_{}", slug(&nom)),
                        nombre: nom.clone(),
                        alias,
                        tipo: self.form_tipo,
                        destino: dest,
                        cmd_down: self.form_down.trim().to_string(),
                        cmd_status: self.form_status.trim().to_string(),
                        auto_detectado: false,
                    };
                    self.config.perfiles.push(perfil.clone());
                    if !self.es_demo {
                        self.config.guardar();
                    }
                    self.perfiles.push(perfil);
                    self.sel = self.perfiles.len() - 1;
                    self.toast(format!("VPN '{nom}' añadida ✔"));
                    self.disparar_poll();
                }
                self.modo = Modo::Normal;
            }
            KeyCode::Backspace => match self.form_campo {
                0 => { self.form_nombre.pop(); }
                1 => { self.form_alias.pop(); }
                3 => { self.form_destino.pop(); }
                4 => { self.form_down.pop(); }
                5 => { self.form_status.pop(); }
                _ => {}
            },
            KeyCode::Char(c) => match self.form_campo {
                0 => self.form_nombre.push(c),
                1 => self.form_alias.push(c),
                3 => self.form_destino.push(c),
                4 => self.form_down.push(c),
                5 => self.form_status.push(c),
                _ => {}
            },
            _ => {}
        }
    }

    fn tecla_modal_exit_node(&mut self, key: KeyEvent) {
        let opciones = self.opciones_exit_node();
        match key.code {
            KeyCode::Esc => self.modo = Modo::Normal,
            KeyCode::Down | KeyCode::Char('j') => {
                if !opciones.is_empty() {
                    self.sel_exit_node = (self.sel_exit_node + 1).min(opciones.len() - 1);
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.sel_exit_node = self.sel_exit_node.saturating_sub(1);
            }
            KeyCode::Enter => {
                if let Some((lbl, ip)) = opciones.get(self.sel_exit_node).cloned() {
                    self.modo = Modo::Normal;
                    if self.es_demo {
                        self.toast(format!("Exit node: {lbl}"));
                        return;
                    }
                    let tx = self.tx.clone();
                    self.toast(format!("Aplicando exit node: {lbl}..."));
                    std::thread::spawn(move || {
                        let res = cambiar_exit_node_tailscale(&ip);
                        match res {
                            Ok(msg) => { let _ = tx.send(EventoBg::AccionCompletada { id: String::new(), ok: true, msg }); }
                            Err(msg) => { let _ = tx.send(EventoBg::AccionCompletada { id: String::new(), ok: false, msg }); }
                        }
                    });
                }
            }
            _ => {}
        }
    }

    pub fn opciones_exit_node(&self) -> Vec<(String, String)> {
        let mut out = vec![("Ninguno (tráfico directo)".into(), String::new())];
        if let Some(p) = self.perfil_actual() {
            let st = self.estado_de(&p.id);
            for peer in st.peers {
                if peer.es_exit_node {
                    out.push((format!("{} ({})", peer.nombre, peer.ip), peer.ip));
                }
            }
        }
        out
    }

    pub fn manejar_raton(&mut self, ev: MouseEvent) {
        if self.modo != Modo::Normal {
            return;
        }
        let (x, y) = (ev.column, ev.row);
        match ev.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if contiene(self.hit_boton_toggle, x, y) {
                    self.alternar_actual();
                    return;
                }
                for (r, idx) in &self.hits_lista {
                    if contiene(*r, x, y) {
                        self.foco = PanelFoco::Lista;
                        if self.sel == *idx {
                            self.alternar_actual();
                        } else {
                            self.sel = *idx;
                        }
                        return;
                    }
                }
                if contiene(self.area_lista, x, y) {
                    self.foco = PanelFoco::Lista;
                } else if contiene(self.area_detalle, x, y) {
                    self.foco = PanelFoco::Detalle;
                }
            }
            MouseEventKind::ScrollDown => {
                if contiene(self.area_detalle, x, y) {
                    self.scroll_logs = self.scroll_logs.saturating_add(2);
                } else if !self.perfiles.is_empty() {
                    self.sel = (self.sel + 1).min(self.perfiles.len() - 1);
                }
            }
            MouseEventKind::ScrollUp => {
                if contiene(self.area_detalle, x, y) {
                    self.scroll_logs = self.scroll_logs.saturating_sub(2);
                } else {
                    self.sel = self.sel.saturating_sub(1);
                }
            }
            _ => {}
        }
    }
}

pub fn construir_lista_perfiles(config: &ConfigApp) -> Vec<PerfilVpn> {
    let mut out = Vec::new();
    for p in descubrir_perfiles() {
        if !config.ocultos.contains(&p.id) {
            out.push(p);
        }
    }
    for p in &config.perfiles {
        if !out.iter().any(|x| x.id == p.id) {
            out.push(p.clone());
        }
    }
    out
}

fn contiene(r: Rect, x: u16, y: u16) -> bool {
    r.width > 0 && r.height > 0 && x >= r.x && x < r.x + r.width && y >= r.y && y < r.y + r.height
}

fn datos_demo() -> (
    Vec<PerfilVpn>,
    HashMap<String, EstadoRuntime>,
    Vec<String>,
    Option<String>,
) {
    let perfiles = vec![
        PerfilVpn {
            id: "demo_ts".into(),
            nombre: "Tailscale".into(),
            alias: "ts".into(),
            tipo: TipoVpn::Tailscale,
            destino: String::new(),
            cmd_down: String::new(),
            cmd_status: String::new(),
            auto_detectado: true,
        },
        PerfilVpn {
            id: "demo_wg".into(),
            nombre: "WireGuard · Proton".into(),
            alias: "wg".into(),
            tipo: TipoVpn::WireGuardScutil,
            destino: "Proton".into(),
            cmd_down: String::new(),
            cmd_status: String::new(),
            auto_detectado: true,
        },
        PerfilVpn {
            id: "demo_aws".into(),
            nombre: "AWS VPN · Producción".into(),
            alias: "aws".into(),
            tipo: TipoVpn::OpenVpn,
            destino: "~/.config/AWSVPNClient/OpenVpnConfigs/Produccion".into(),
            cmd_down: String::new(),
            cmd_status: String::new(),
            auto_detectado: true,
        },
        PerfilVpn {
            id: "demo_custom".into(),
            nombre: "Oficina Europa (.ovpn)".into(),
            alias: "eu".into(),
            tipo: TipoVpn::OpenVpn,
            destino: "~/vpn/oficina-eu.ovpn".into(),
            cmd_down: String::new(),
            cmd_status: String::new(),
            auto_detectado: false,
        },
    ];

    let mut estados = HashMap::new();
    estados.insert(
        "demo_ts".into(),
        EstadoRuntime {
            estado: EstadoConexion::Conectada,
            ip: Some("100.84.12.5".into()),
            interfaz: Some("utun4".into()),
            servidor: Some("macbook-pro.tail9a2f.ts.net".into()),
            detalle: "Backend: Running · 3/4 peers en línea".into(),
            peers: vec![
                PeerTailscale {
                    nombre: "mpc-server".into(),
                    ip: "100.84.12.10".into(),
                    online: true,
                    es_exit_node: true,
                    exit_activo: false,
                },
                PeerTailscale {
                    nombre: "vps-frankfurt".into(),
                    ip: "100.84.12.22".into(),
                    online: true,
                    es_exit_node: true,
                    exit_activo: false,
                },
                PeerTailscale {
                    nombre: "iphone-16".into(),
                    ip: "100.84.12.31".into(),
                    online: true,
                    es_exit_node: false,
                    exit_activo: false,
                },
                PeerTailscale {
                    nombre: "nas-backup".into(),
                    ip: "100.84.12.40".into(),
                    online: false,
                    es_exit_node: false,
                    exit_activo: false,
                },
            ],
        },
    );
    estados.insert(
        "demo_wg".into(),
        EstadoRuntime {
            estado: EstadoConexion::Desconectada,
            ip: None,
            interfaz: None,
            servidor: Some("nl-free-42.protonvpn.net:51820".into()),
            detalle: "Servicio macOS: \"Proton\" (Disconnected)".into(),
            peers: Vec::new(),
        },
    );
    estados.insert(
        "demo_aws".into(),
        EstadoRuntime {
            estado: EstadoConexion::Conectada,
            ip: Some("172.27.4.18".into()),
            interfaz: Some("utun6".into()),
            servidor: Some("cvpn-endpoint-demo.prod.clientvpn.us-east-1.amazonaws.com:443".into()),
            detalle: "Túnel OpenVPN activo (PID 41820)".into(),
            peers: Vec::new(),
        },
    );
    estados.insert(
        "demo_custom".into(),
        EstadoRuntime {
            estado: EstadoConexion::Desconectada,
            ip: None,
            interfaz: None,
            servidor: Some("vpn.oficina.eu:1194".into()),
            detalle: "Perfil listo: ~/vpn/oficina-eu.ovpn".into(),
            peers: Vec::new(),
        },
    );

    let logs = vec![
        "[21:34:10] termi-vpn listo · 4 conexiones detectadas".into(),
        "[21:34:11] Tailscale conectado (100.84.12.5 · utun4)".into(),
        "[21:35:02] AWS VPN · Producción conectada (172.27.4.18 · utun6)".into(),
    ];

    (perfiles, estados, logs, Some("185.199.108.153 (Madrid, ES)".into()))
}
