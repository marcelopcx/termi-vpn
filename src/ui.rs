use crate::app::App;
use crate::tipos::{EstadoConexion, Modo, Paleta, PanelFoco, TipoVpn};
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

pub fn dibujar(f: &mut Frame, app: &mut App) {
    let p = app.config.tema.paleta();
    let area = f.area();
    f.render_widget(Block::default().style(Style::default().bg(p.canvas).fg(p.texto)), area);

    let root = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(10),
            Constraint::Length(1),
        ])
        .split(area);

    dibujar_top_bar(f, app, root[0], &p);
    dibujar_cuerpo(f, app, root[1], &p);
    dibujar_barra_inferior(f, app, root[2], &p);

    match app.modo {
        Modo::ModalNueva => dibujar_modal_nueva(f, app, area, &p),
        Modo::ModalExitNode => dibujar_modal_exit_node(f, app, area, &p),
        Modo::Ayuda => dibujar_modal_ayuda(f, area, &p),
        Modo::Normal => {}
    }
}

fn dibujar_top_bar(f: &mut Frame, app: &App, area: Rect, p: &Paleta) {
    let st = Style::default().bg(p.panel).fg(p.texto);
    f.render_widget(Block::default().style(st), area);

    let activas = app.activas_count();
    let mut izq = vec![
        Span::styled(" ◈ ", Style::default().fg(p.acento).bg(p.panel)),
        Span::styled(
            "TERMI-VPN",
            Style::default()
                .fg(p.texto)
                .bg(p.panel)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ", st),
    ];
    if activas > 0 {
        izq.push(Span::styled(
            format!(" ● {activas} activa{} ", if activas == 1 { "" } else { "s" }),
            Style::default()
                .fg(p.acento_oscuro)
                .bg(p.exito)
                .add_modifier(Modifier::BOLD),
        ));
    } else {
        izq.push(Span::styled(
            " ○ Sin VPN ",
            Style::default().fg(p.tenue).bg(p.sidebar),
        ));
    }

    if let Some(ip) = &app.ip_publica {
        izq.push(Span::styled(
            format!("  IP: {ip}"),
            Style::default().fg(p.tenue).bg(p.panel),
        ));
    }

    let centro = if let Some((msg, _)) = &app.toast {
        vec![Span::styled(
            format!(" {msg} "),
            Style::default()
                .fg(p.acento)
                .bg(p.panel)
                .add_modifier(Modifier::BOLD),
        )]
    } else {
        Vec::new()
    };

    let mut der = vec![Span::styled(
        format!("{} ", app.config.tema.nombre()),
        Style::default().fg(p.tenue).bg(p.panel),
    )];
    if app.es_demo {
        der.push(Span::styled(
            " Demo ",
            Style::default()
                .fg(p.aviso)
                .bg(p.panel)
                .add_modifier(Modifier::BOLD),
        ));
    }

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(64),
            Constraint::Min(10),
            Constraint::Length(22),
        ])
        .split(area);

    f.render_widget(Paragraph::new(Line::from(izq)).style(st), cols[0]);
    f.render_widget(
        Paragraph::new(Line::from(centro))
            .alignment(Alignment::Center)
            .style(st),
        cols[1],
    );
    f.render_widget(
        Paragraph::new(Line::from(der))
            .alignment(Alignment::Right)
            .style(st),
        cols[2],
    );
}

fn dibujar_cuerpo(f: &mut Frame, app: &mut App, area: Rect, p: &Paleta) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(38), Constraint::Min(48)])
        .split(area);

    dibujar_lista(f, app, cols[0], p);
    dibujar_detalle(f, app, cols[1], p);
}

fn dibujar_lista(f: &mut Frame, app: &mut App, area: Rect, p: &Paleta) {
    app.area_lista = area;
    app.hits_lista.clear();
    let enf = app.foco == PanelFoco::Lista;

    let bloque = Block::default()
        .title(format!(" Conexiones VPN ({}) ", app.perfiles.len()))
        .title_style(
            Style::default()
                .fg(if enf { p.acento } else { p.tenue })
                .add_modifier(Modifier::BOLD),
        )
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(if enf { p.borde_activo } else { p.borde }))
        .style(Style::default().bg(p.sidebar).fg(p.texto));
    let inner = bloque.inner(area);
    f.render_widget(bloque, area);

    let mut y = inner.y;
    let max_y = inner.y + inner.height;
    let w = inner.width as usize;

    if app.perfiles.is_empty() {
        f.render_widget(
            Paragraph::new(vec![
                Line::from(""),
                Line::from(Span::styled(
                    "  Sin conexiones configuradas.",
                    Style::default().fg(p.tenue),
                )),
                Line::from(Span::styled(
                    "  Pulsa [n] para añadir una VPN.",
                    Style::default().fg(p.acento),
                )),
            ]),
            inner,
        );
        return;
    }

    let frames = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

    for (idx, perfil) in app.perfiles.iter().enumerate() {
        if y + 2 > max_y {
            break;
        }
        let sel = idx == app.sel;
        let rt = app.estado_de(&perfil.id);
        let bg = if sel { p.sel } else { p.sidebar };
        let rect = Rect::new(inner.x, y, inner.width, 2);
        app.hits_lista.push((rect, idx));

        let (dot, dot_col) = match rt.estado {
            EstadoConexion::Conectada => ("●", p.exito),
            EstadoConexion::Conectando => (frames[(app.tick / 2) % frames.len()], p.aviso),
            EstadoConexion::Error => ("✖", p.peligro),
            EstadoConexion::Desconectada => ("○", p.tenue),
        };

        let badge = format!(" {:^4} ", perfil.tipo.insignia());
        let badge_col = perfil.tipo.color(p);
        let max_nom = w.saturating_sub(12);
        let nom = recortar(&perfil.nombre, max_nom);
        let pad1 = w.saturating_sub(4 + nom.width() + badge.width());

        let l1 = Line::from(vec![
            Span::styled(
                if sel { "▌" } else { " " },
                Style::default().fg(p.acento).bg(bg),
            ),
            Span::styled(format!(" {dot} "), Style::default().fg(dot_col).bg(bg)),
            Span::styled(
                nom,
                Style::default()
                    .fg(if sel || rt.estado == EstadoConexion::Conectada {
                        p.texto
                    } else {
                        p.tenue
                    })
                    .bg(bg)
                    .add_modifier(if sel { Modifier::BOLD } else { Modifier::empty() }),
            ),
            Span::styled(" ".repeat(pad1), Style::default().bg(bg)),
            Span::styled(
                badge,
                Style::default()
                    .fg(p.acento_oscuro)
                    .bg(badge_col)
                    .add_modifier(Modifier::BOLD),
            ),
        ]);

        let sub = if let Some(ip) = &rt.ip {
            format!("    {} · alias: {}", ip, perfil.alias)
        } else {
            format!("    {} · alias: {}", rt.estado.etiqueta().to_lowercase(), perfil.alias)
        };
        let sub_s = recortar(&sub, w);
        let pad2 = w.saturating_sub(sub_s.width());
        let l2 = Line::from(vec![
            Span::styled(sub_s, Style::default().fg(p.tenue).bg(bg)),
            Span::styled(" ".repeat(pad2), Style::default().bg(bg)),
        ]);

        f.render_widget(Paragraph::new(vec![l1, l2]), rect);
        y += 2;
        if y < max_y {
            f.render_widget(
                Paragraph::new(Span::styled(
                    "─".repeat(w),
                    Style::default().fg(p.borde).bg(p.sidebar),
                )),
                Rect::new(inner.x, y, inner.width, 1),
            );
            y += 1;
        }
    }
}

fn dibujar_detalle(f: &mut Frame, app: &mut App, area: Rect, p: &Paleta) {
    app.area_detalle = area;
    let enf = app.foco == PanelFoco::Detalle;

    let bloque = Block::default()
        .title(" Detalles y diagnóstico en vivo ")
        .title_style(
            Style::default()
                .fg(if enf { p.acento } else { p.tenue })
                .add_modifier(Modifier::BOLD),
        )
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(if enf { p.borde_activo } else { p.borde }))
        .style(Style::default().bg(p.canvas).fg(p.texto));
    let inner = bloque.inner(area);
    f.render_widget(bloque, area);

    let Some(perfil) = app.perfil_actual().cloned() else {
        return;
    };
    let rt = app.estado_de(&perfil.id);

    let zonas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),  // Cabecera + botón
            Constraint::Length(1),  // Separador
            Constraint::Length(7),  // Metadatos
            Constraint::Min(6),     // Peers / Logs
        ])
        .split(inner);

    // Cabecera
    let (st_lbl, st_bg) = match rt.estado {
        EstadoConexion::Conectada => (" ● CONECTADA ", p.exito),
        EstadoConexion::Conectando => (" ◐ CONECTANDO ", p.aviso),
        EstadoConexion::Error => (" ✖ ERROR ", p.peligro),
        EstadoConexion::Desconectada => (" ○ DESCONECTADA ", p.borde),
    };
    let btn_lbl = if rt.estado == EstadoConexion::Conectada {
        " ■ Desconectar [⏎] "
    } else {
        " ▶ Conectar [⏎] "
    };
    let btn_bg = if rt.estado == EstadoConexion::Conectada {
        p.peligro
    } else {
        p.exito
    };

    let cab_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(24), Constraint::Length(22)])
        .split(zonas[0]);

    f.render_widget(Block::default().style(Style::default().bg(p.panel)), zonas[0]);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled(" ", Style::default().bg(p.panel)),
                Span::styled(
                    format!(" {} ", perfil.tipo.nombre()),
                    Style::default()
                        .fg(p.acento_oscuro)
                        .bg(perfil.tipo.color(p))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled("  ", Style::default().bg(p.panel)),
                Span::styled(
                    perfil.nombre.clone(),
                    Style::default()
                        .fg(p.texto)
                        .bg(p.panel)
                        .add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(vec![
                Span::styled(" ", Style::default().bg(p.panel)),
                Span::styled(
                    st_lbl,
                    Style::default()
                        .fg(if rt.estado == EstadoConexion::Desconectada {
                            p.texto
                        } else {
                            p.acento_oscuro
                        })
                        .bg(st_bg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("   CLI: termi-vpn toggle {}", perfil.alias),
                    Style::default().fg(p.tenue).bg(p.panel),
                ),
            ]),
        ]),
        cab_cols[0],
    );

    app.hit_boton_toggle = Rect::new(cab_cols[1].x, cab_cols[1].y + 1, cab_cols[1].width, 1);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(""),
            Line::from(Span::styled(
                btn_lbl,
                Style::default()
                    .fg(p.acento_oscuro)
                    .bg(btn_bg)
                    .add_modifier(Modifier::BOLD),
            )),
        ])
        .alignment(Alignment::Right),
        cab_cols[1],
    );

    f.render_widget(
        Paragraph::new(Span::styled(
            "─".repeat(zonas[1].width as usize),
            Style::default().fg(p.borde),
        )),
        zonas[1],
    );

    // Metadatos
    let mut meta = vec![
        fila_meta(
            "IP del túnel",
            rt.ip.as_deref().unwrap_or("—"),
            if rt.ip.is_some() { p.exito } else { p.tenue },
            p,
        ),
        fila_meta(
            "Interfaz",
            rt.interfaz.as_deref().unwrap_or("—"),
            p.azul,
            p,
        ),
        fila_meta(
            "Servidor / DNS",
            rt.servidor.as_deref().unwrap_or("—"),
            p.texto,
            p,
        ),
        fila_meta(
            "Configuración",
            if perfil.destino.is_empty() {
                "CLI oficial"
            } else {
                &perfil.destino
            },
            p.tenue,
            p,
        ),
        fila_meta("Estado", &rt.detalle, p.texto, p),
    ];
    if perfil.tipo == TipoVpn::Tailscale {
        meta.push(Line::from(Span::styled(
            "  Pulsa [x] para elegir Exit Node de Tailscale",
            Style::default().fg(p.acento),
        )));
    }
    f.render_widget(Paragraph::new(meta), zonas[2]);

    // Zona inferior: Peers (si es Tailscale y tiene) + Logs
    if perfil.tipo == TipoVpn::Tailscale && !rt.peers.is_empty() {
        let sub = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
            .split(zonas[3]);

        let mut p_lines = vec![
            Line::from(Span::styled(
                "─".repeat(sub[0].width as usize),
                Style::default().fg(p.borde),
            )),
            Line::from(Span::styled(
                format!(" PEERS TAILNET ({})", rt.peers.len()),
                Style::default().fg(p.tenue).add_modifier(Modifier::BOLD),
            )),
        ];
        for peer in rt.peers.iter().take(sub[0].height.saturating_sub(2) as usize) {
            let dot = if peer.online { "●" } else { "○" };
            let col = if peer.online { p.exito } else { p.tenue };
            let mut sp = vec![
                Span::styled(format!("  {dot} "), Style::default().fg(col)),
                Span::styled(
                    format!("{:<22}", recortar(&peer.nombre, 21)),
                    Style::default().fg(if peer.online { p.texto } else { p.tenue }),
                ),
                Span::styled(format!("{:<17}", peer.ip), Style::default().fg(p.azul)),
            ];
            if peer.exit_activo {
                sp.push(Span::styled(
                    " EXIT ACTIVO ",
                    Style::default()
                        .fg(p.acento_oscuro)
                        .bg(p.exito)
                        .add_modifier(Modifier::BOLD),
                ));
            } else if peer.es_exit_node {
                sp.push(Span::styled(" exit-node ", Style::default().fg(p.aviso)));
            }
            p_lines.push(Line::from(sp));
        }
        f.render_widget(Paragraph::new(p_lines), sub[0]);
        dibujar_logs(f, app, sub[1], p);
    } else {
        dibujar_logs(f, app, zonas[3], p);
    }
}

fn dibujar_logs(f: &mut Frame, app: &App, area: Rect, p: &Paleta) {
    let logs = app.logs_combinados();
    let max_vis = area.height.saturating_sub(2) as usize;
    let total = logs.len();
    let skip = total.saturating_sub(max_vis).saturating_sub(app.scroll_logs);
    let mut lines = vec![
        Line::from(Span::styled(
            "─".repeat(area.width as usize),
            Style::default().fg(p.borde),
        )),
        Line::from(Span::styled(
            " REGISTRO DE ACTIVIDAD",
            Style::default().fg(p.tenue).add_modifier(Modifier::BOLD),
        )),
    ];
    for l in logs.into_iter().skip(skip).take(max_vis) {
        let col = if l.contains("✖") || l.contains("Error") || l.contains("Falta") {
            p.peligro
        } else if l.contains("✔") || l.contains("Completed") {
            p.exito
        } else {
            p.tenue
        };
        lines.push(Line::from(Span::styled(
            format!("  {}", recortar(&l, area.width.saturating_sub(3) as usize)),
            Style::default().fg(col),
        )));
    }
    f.render_widget(Paragraph::new(lines), area);
}

fn fila_meta(etiqueta: &str, valor: &str, col_val: ratatui::style::Color, p: &Paleta) -> Line<'static> {
    Line::from(vec![
        Span::styled(
            format!("  {etiqueta:<16}"),
            Style::default().fg(p.tenue).add_modifier(Modifier::BOLD),
        ),
        Span::styled(valor.to_string(), Style::default().fg(col_val)),
    ])
}

fn dibujar_barra_inferior(f: &mut Frame, app: &App, area: Rect, p: &Paleta) {
    let st = Style::default().bg(p.sidebar).fg(p.tenue);
    let items: &[(&str, &str)] = match app.modo {
        Modo::ModalNueva => &[("Tab", "Campo"), ("←/→", "Tipo VPN"), ("⏎", "Guardar"), ("Esc", "Cancelar")],
        Modo::ModalExitNode => &[("↑/↓", "Elegir"), ("⏎", "Aplicar"), ("Esc", "Cerrar")],
        _ => &[
            ("⏎/Esp.", "Alternar"),
            ("n", "Añadir"),
            ("d", "Quitar"),
            ("D", "Apagar todo"),
            ("x", "Exit node"),
            ("p/y", "IP/Copiar"),
            ("r", "Refrescar"),
            ("F2", "Tema"),
            ("?", "Ayuda"),
            ("q", "Salir"),
        ],
    };

    let mut spans = vec![Span::styled(" ", st)];
    for (i, (k, d)) in items.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled(" · ", Style::default().fg(p.borde).bg(p.sidebar)));
        }
        spans.push(Span::styled(
            *k,
            Style::default()
                .fg(p.acento)
                .bg(p.sidebar)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(format!(" {d}"), st));
    }
    f.render_widget(Paragraph::new(Line::from(spans)).style(st), area);
}

fn dibujar_modal_nueva(f: &mut Frame, app: &App, area: Rect, p: &Paleta) {
    let es_cmd = app.form_tipo == TipoVpn::Comando;
    let h = if es_cmd { 18 } else { 13 };
    let r = centrar_rect(area, 78.min(area.width.saturating_sub(4)), h);
    f.render_widget(Clear, r);
    let bloque = Block::default()
        .title(" Añadir nueva conexión VPN ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(p.acento))
        .style(Style::default().bg(p.panel).fg(p.texto));
    let inner = bloque.inner(r);
    f.render_widget(bloque, r);

    let zonas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(6), Constraint::Length(1), Constraint::Length(1)])
        .split(inner);

    let dest_lbl = match app.form_tipo {
        TipoVpn::OpenVpn => "Ruta al archivo .ovpn (AWS VPN / OpenVPN):",
        TipoVpn::WireGuardScutil | TipoVpn::MacOsVpn => "Nombre exacto del servicio en macOS (scutil --nc list):",
        TipoVpn::WireGuardConf => "Ruta al archivo .conf de WireGuard:",
        TipoVpn::Tailscale => "Exit node opcional (dejar vacío para defecto):",
        TipoVpn::Comando => "Comando para CONECTAR:",
    };

    let cur = |i: usize| if app.form_campo == i { "▍" } else { "" };
    let col = |i: usize| if app.form_campo == i { p.acento } else { p.texto };

    let mut lineas = vec![
        Line::from(Span::styled("  Nombre visible (ej. AWS Staging):", Style::default().fg(p.tenue))),
        Line::from(Span::styled(
            format!("  {}{}", app.form_nombre, cur(0)),
            Style::default().fg(col(0)).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled("  Alias corto para CLI (ej. staging):", Style::default().fg(p.tenue))),
        Line::from(Span::styled(
            format!("  {}{}", app.form_alias, cur(1)),
            Style::default().fg(col(1)).add_modifier(Modifier::BOLD),
        )),
        Line::from(vec![
            Span::styled("  Tipo (←/→): ", Style::default().fg(p.tenue)),
            Span::styled(
                format!(" {} ", app.form_tipo.nombre()),
                Style::default()
                    .fg(p.acento_oscuro)
                    .bg(if app.form_campo == 2 { p.acento } else { p.azul })
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(format!("  {dest_lbl}"), Style::default().fg(p.tenue))),
        Line::from(Span::styled(
            format!("  {}{}", app.form_destino, cur(3)),
            Style::default().fg(col(3)).add_modifier(Modifier::BOLD),
        )),
    ];

    if es_cmd {
        lineas.push(Line::from(Span::styled(
            "  Comando para DESCONECTAR:",
            Style::default().fg(p.tenue),
        )));
        lineas.push(Line::from(Span::styled(
            format!("  {}{}", app.form_down, cur(4)),
            Style::default().fg(col(4)).add_modifier(Modifier::BOLD),
        )));
        lineas.push(Line::from(Span::styled(
            "  Comando de ESTADO (exit 0 = activa):",
            Style::default().fg(p.tenue),
        )));
        lineas.push(Line::from(Span::styled(
            format!("  {}{}", app.form_status, cur(5)),
            Style::default().fg(col(5)).add_modifier(Modifier::BOLD),
        )));
    }

    f.render_widget(Paragraph::new(lineas), zonas[0]);
    f.render_widget(
        Paragraph::new(Span::styled(
            "─".repeat(zonas[1].width as usize),
            Style::default().fg(p.borde),
        )),
        zonas[1],
    );
    f.render_widget(
        Paragraph::new(Span::styled(
            "  [Tab] Campo · [←/→] Tipo · [^U] Limpiar · [⏎] Guardar · [Esc] Salir",
            Style::default().fg(p.tenue),
        )),
        zonas[2],
    );
}

fn dibujar_modal_exit_node(f: &mut Frame, app: &App, area: Rect, p: &Paleta) {
    let ops = app.opciones_exit_node();
    let h = (ops.len() as u16 + 6).clamp(8, 16);
    let r = centrar_rect(area, 64.min(area.width.saturating_sub(4)), h);
    f.render_widget(Clear, r);
    let bloque = Block::default()
        .title(" Exit Node de Tailscale ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(p.azul))
        .style(Style::default().bg(p.panel).fg(p.texto));
    let inner = bloque.inner(r);
    f.render_widget(bloque, r);

    let zonas = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(2), Constraint::Length(1), Constraint::Length(1)])
        .split(inner);

    let mut lineas = vec![Line::from("")];
    for (i, (lbl, _)) in ops.iter().enumerate() {
        let sel = i == app.sel_exit_node;
        let bg = if sel { p.sel } else { p.panel };
        lineas.push(Line::from(vec![
            Span::styled(if sel { " ▸ " } else { "   " }, Style::default().fg(p.acento).bg(bg)),
            Span::styled(lbl.clone(), Style::default().fg(p.texto).bg(bg)),
        ]));
    }
    f.render_widget(Paragraph::new(lineas), zonas[0]);
    f.render_widget(
        Paragraph::new(Span::styled(
            "─".repeat(zonas[1].width as usize),
            Style::default().fg(p.borde),
        )),
        zonas[1],
    );
    f.render_widget(
        Paragraph::new(Span::styled(
            "  [⏎] Aplicar exit node   ·   [Esc] Cancelar",
            Style::default().fg(p.tenue),
        )),
        zonas[2],
    );
}

fn dibujar_modal_ayuda(f: &mut Frame, area: Rect, p: &Paleta) {
    let r = centrar_rect(area, 80.min(area.width.saturating_sub(4)), 14);
    f.render_widget(Clear, r);
    let bloque = Block::default()
        .title(" Atajos de termi-vpn ")
        .title_alignment(Alignment::Center)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(p.acento))
        .style(Style::default().bg(p.panel).fg(p.texto));
    let inner = bloque.inner(r);
    f.render_widget(bloque, r);

    let atajos = [
        ("Enter / Espacio", "Conectar o desconectar la VPN seleccionada"),
        ("↑ / ↓  (o j / k)", "Navegar conexiones o hacer scroll en logs"),
        ("n", "Añadir VPN (.ovpn, WireGuard, Tailscale, macOS, CMD)"),
        ("d", "Eliminar u ocultar la VPN seleccionada"),
        ("D", "Desconectar TODAS las VPNs activas a la vez"),
        ("x", "Elegir Exit Node de Tailscale"),
        ("p / y", "Refrescar IP pública / Copiar IP al portapapeles"),
        ("r / Tab", "Refrescar estados en vivo / Alternar panel"),
        ("F2 / ? / q", "Cambiar tema (5 temas) / Ayuda / Salir"),
    ];
    let mut lineas = Vec::new();
    for (k, d) in atajos {
        lineas.push(Line::from(vec![
            Span::styled(
                format!("  {k:<20}"),
                Style::default().fg(p.acento).add_modifier(Modifier::BOLD),
            ),
            Span::styled(d, Style::default().fg(p.texto)),
        ]));
    }
    lineas.push(Line::from(""));
    lineas.push(Line::from(Span::styled(
        "  Pulsa Esc o Enter para cerrar",
        Style::default().fg(p.tenue),
    )));
    f.render_widget(Paragraph::new(lineas), inner);
}

fn centrar_rect(area: Rect, w: u16, h: u16) -> Rect {
    let x = area.x + area.width.saturating_sub(w) / 2;
    let y = area.y + area.height.saturating_sub(h) / 2;
    Rect::new(x, y, w.min(area.width), h.min(area.height))
}

fn recortar(s: &str, max_w: usize) -> String {
    if max_w == 0 {
        return String::new();
    }
    if s.width() <= max_w {
        return s.to_string();
    }
    let mut out = String::new();
    let mut w = 0;
    let lim = max_w.saturating_sub(1);
    for ch in s.chars() {
        let cw = unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0);
        if w + cw > lim {
            break;
        }
        out.push(ch);
        w += cw;
    }
    out.push('…');
    out
}
