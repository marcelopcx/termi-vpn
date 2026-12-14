# Termi-VPN

Gestor de conexiones VPN para la terminal que unifica Tailscale, WireGuard, OpenVPN / AWS Client VPN, túneles nativos de macOS y comandos personalizados sin abrir interfaces gráficas.

En lugar de saltar entre 3 o 4 apps en la barra de menú, Termi-VPN detecta automáticamente tus túneles instalados, muestra estado, IP del túnel, IP pública, peers de Tailscale y logs en vivo dentro de un binario de Rust (~0.9 MB) escrito con `ratatui`. También ofrece comandos rápidos de una línea (`termi-vpn status`, `termi-vpn ts`, `termi-vpn up aws`).

| Tailscale, peers y estado en vivo | AWS VPN / OpenVPN |
|---|---|
| ![Lista de conexiones VPN con Tailscale, peers y registro en vivo](docs/img/principal.png) | ![Perfil AWS VPN / OpenVPN conectado en tema Catppuccin](docs/img/aws.png) |
| **Añadir nuevas VPNs (`n`)** | **Atajos** |
| ![Modal para añadir OpenVPN, WireGuard, Tailscale o comandos propios](docs/img/nueva.png) | ![Hoja de atajos en tema Tokyo Night](docs/img/atajos.png) |

## Instalación

### 1. Requisitos

- **Obligatorio**: Rust (`cargo`).
- **Según las VPNs que uses**:
  - **Tailscale**: CLI `tailscale` (incluida al instalar Tailscale).
  - **WireGuard en macOS**: `scutil` nativo (sin dependencias extra) o `wireguard-tools` (`wg-quick`) para archivos `.conf`.
  - **OpenVPN / AWS Client VPN (`.ovpn`)**: `openvpn` (`brew install openvpn` en macOS / `sudo apt install openvpn` en Linux).

### 2. Compilar e instalar

```bash
git clone https://github.com/marcelopcx/termi-vpn.git
cd termi-vpn
sh install.sh
```

Esto instala el binario en `~/.local/bin/termi-vpn`.

### 3. Abrir y comandos rápidos

```bash
termi-vpn                  # Abre la interfaz interactiva
termi-vpn status           # Estado en terminal con colores e IPs
termi-vpn ts               # Alterna Tailscale (o wg / aws / cualquier alias)
termi-vpn up aws           # Conecta el perfil con alias `aws`
termi-vpn down wg          # Desconecta el perfil con alias `wg`
termi-vpn --demo           # Vista interactiva con datos de ejemplo
```

Alias recomendado en `~/.zshrc` o `~/.bashrc`:

```bash
alias vpn='termi-vpn'
```

## Qué incluye

- **Auto-detección inteligente**: detecta al instante **Tailscale** (`tailscale`), túneles **WireGuard** y VPNs nativas en macOS (`scutil --nc list`), perfiles de **AWS VPN Client** (`~/.config/AWSVPNClient/ConnectionProfiles`) y archivos `.conf` en `/etc/wireguard` o `/opt/homebrew/etc/wireguard`.
- **Control sin GUI**: conecta y desconecta Tailscale, WireGuard y perfiles `.ovpn` (como AWS Client VPN mTLS) directo desde la terminal. Si una conexión requiere `sudo`, pausa la interfaz limpiamente para pedir Touch ID o contraseña y vuelve automáticamente.
- **Extensible desde la interfaz (`n`)**: añade cualquier VPN adicional (`.ovpn`, WireGuard macOS/`.conf`, Tailscale con exit node, servicio `scutil` o **comando personalizado** con `up`/`down`/`status`) y asígnale su propio alias corto para CLI.
- **Diagnóstico en vivo**: IP del túnel, interfaz (`utun*`), servidor/endpoint, **IP pública + ubicación (`p`)**, lista de **peers y selector de Exit Node (`x`)** para Tailscale, y **registro de actividad + log en vivo de OpenVPN**.
- **Botón de apagado global (`D`)**: desconecta todas las VPNs activas con una sola tecla. Soporta ratón y 5 temas truecolor (`F2`).

## Atajos

Todo funciona también con el ratón (clic en una VPN para seleccionarla, doble clic o clic en el botón `Conectar`/`Desconectar` y scroll en los logs). Pulsa **`?`** dentro de la app para ver los atajos.

| Tecla | Acción |
|---|---|
| `Enter` / `Espacio` | Conectar o desconectar la VPN seleccionada |
| `↑` / `↓` o `j` / `k` | Navegar conexiones o hacer scroll en el registro |
| `n` | Añadir una nueva conexión VPN (`.ovpn`, WireGuard, Tailscale, macOS o CMD) |
| `d` | Eliminar una VPN personalizada u ocultar una auto-detectada |
| `D` | Desconectar **todas** las VPNs activas a la vez |
| `x` | Seleccionar o desactivar **Exit Node** de Tailscale |
| `p` / `y` | Consultar IP pública / Copiar IP al portapapeles |
| `r` / `Tab` | Refrescar estados en vivo / Alternar foco entre paneles |
| `F2` / `?` / `q` | Cambiar tema (5 temas) / Ayuda / Salir |

## Cómo funciona

![Arquitectura de Termi-VPN](docs/diagramas/arquitectura.svg)

`termi-vpn` no reemplaza tus demonios de red ni almacena claves privadas: delega cada túnel a su herramienta oficial (`tailscale`, `scutil --nc`, `wg-quick`, `openvpn` o tu comando propio) ejecutando el sondeo de estado y las acciones en hilos secundarios para mantener la interfaz fluida.

- **Perfiles añadidos y preferencias**: `~/.config/termi-vpn/config.json`
- **PIDs y logs de túneles OpenVPN**: `~/.config/termi-vpn/run/`

## Estructura del código

```text
src/
  main.rs    arranque, CLI (status, up, down, toggle, --demo) y pausa limpia para sudo
  app.rs     estado en vivo, workers en segundo plano, logs y modales
  ui.rs      lista de conexiones, panel de diagnóstico, peers Tailscale y 5 temas
  motor.rs   auto-detección y control de Tailscale, WireGuard, OpenVPN/AWS, scutil y CMD
  estado.rs  configuración persistente y portapapeles
  tipos.rs   modelos de VPN, paletas truecolor y utilidades
docs/        diagrama de arquitectura y capturas
install.sh   compila en release e instala en ~/.local/bin/termi-vpn
```

## Licencia

[GNU AGPL v3](LICENSE). Puedes usarlo, modificarlo y compartirlo libremente; si distribuyes una versión modificada o la ofreces como servicio en red, debes publicar también tus cambios bajo la misma licencia.
