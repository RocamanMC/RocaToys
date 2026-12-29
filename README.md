<div align="center">
  <img src="assets/rocatoy-logo.png" alt="RocaToys" width="96" />
  <h1>RocaToys</h1>
  <p><strong>Suite modular ligera para Windows</strong> — alternativa rápida y sin bloatware a PowerToys, hecha en Rust.</p>
  <p>Todo se coordina desde un único <code>RocaToys.exe</code> en la bandeja del sistema (con módulos nativos integrados y binarios <em>on-demand</em> de 0 MB en reposo).</p>
</div>

---

## Descargas directas (Windows `.exe`)

| Icono | Aplicación | Qué hace | Atajo | Descarga |
| :---: | --- | --- | :---: | :---: |
| <img src="assets/rocatoy-logo.png" width="44" alt="RocaToys" /> | **RocaToys** *(Núcleo todo-en-uno)* | Ajustes GPUI, bandeja del sistema con instancia única, **RocaPin**, **RocaMonitor** (con icono en barra secundaria), **Color Picker**, **Desbloqueador**, **Renombrador en lote**, **Peek**, **VM Paste**, **Pegar sin formato** y canal IPC `\\.\pipe\rocatoy`. | Tray | [**RocaToys.exe**](https://github.com/RocamanMC/RocaToys/releases/latest/download/RocaToys.exe) *(8,1 MB)* |
| <img src="assets/ui/roca-converter-72.png" width="44" alt="RocaConverter" /> | **RocaConverter** *(on-demand)* | Conversor universal de archivos (imágenes, audio, vídeo, subtítulos, PDF, MD, Office) y redimensionador en lote. | Clic derecho / panel | [**RocaConverter.exe**](https://github.com/RocamanMC/RocaToys/releases/latest/download/RocaConverter.exe) *(7,5 MB)* |
| <img src="assets/ui/rocatraductor-72.png" width="44" alt="RocaTraductor" /> | **RocaTraductor** *(on-demand)* | Traducción de pantalla *in-situ* (`Ctrl+Alt+W`), recorte OCR (`Ctrl+Alt+T`), selección (`Ctrl+Alt+D`) y 6 proveedores con fallback. | `Ctrl+Alt+W` | [**RocaTraductor.exe**](https://github.com/RocamanMC/RocaToys/releases/latest/download/RocaTraductor.exe) *(4,6 MB)* |
| <img src="rocartes/assets/logo/enquadre-256.png" width="44" alt="Rocartes" /> | **Rocartes** *(on-demand)* | Capturas de pantalla rápidas con tiradores, anotaciones, OCR, lupa y selector de color. | `Impr Pant` / `Ctrl+Alt+S` | [**Rocartes.exe**](https://github.com/RocamanMC/RocaToys/releases/latest/download/Rocartes.exe) *(4,6 MB)* |

> **Ver todos los releases:** [github.com/RocamanMC/RocaToys/releases](https://github.com/RocamanMC/RocaToys/releases)

### Módulos nativos integrados dentro de `RocaToys.exe` (0 procesos extra)
- **RocaPin (`Ctrl + Win + T`):** *Always on Top* mejorado con auto-restauración, borde configurable en tiempo real y modo semitransparente.
- **RocaMonitor:** uso en vivo de CPU / RAM / GPU en la bandeja, alertas, panel rápido y **mini-icono transparente arrastrable en la barra de tareas secundaria** (`Solo principal` · `Solo secundaria` · `En todas`).
- **Color Picker (`Ctrl + Alt + C`):** lupa de píxeles e historial con copia directa en `HEX`, `RGB`, `HSL` y Tailwind.
- **Desbloqueador (`RocaLocksmith`):** detecta y cierra el proceso que retiene un archivo o carpeta.
- **Renombrador en lote (`RocaRename`):** reglas combinables con vista previa en vivo y **Deshacer**.
- **Peek (`Ctrl + Espacio`):** vista rápida del archivo seleccionado en el Explorador mediante COM nativo (sin PowerShell).
- **VM Paste (`Ctrl + Alt + V`):** escribe el portapapeles en máquinas virtuales usando scancodes físicos IBM Set-1 (ISO ES). Cancelable con `Esc`.
- **Pegar sin formato (`Ctrl + Shift + Alt + V`):** limpia HTML y estilos del portapapeles y pega solo texto plano.

---

## Canal IPC para RocaHub (`\\.\pipe\rocatoy`)

Mientras `RocaToys.exe` está ejecutándose, escucha comandos en texto plano (UTF-8) en el *Named Pipe* `\\.\pipe\rocatoy`:

- `ping` → `ok pong`
- `list` → JSON con los módulos registrados y su estado
- `run <id> [accion]` → ejecuta un módulo (ej. `run color-picker`, `run rocartes capture_quick`)
- `settings` / `reload` / `pin` / `monitor` / `peek [ruta]` / `quit`

---

## Estructura del repositorio

| Carpeta | Contenido | Estado |
| --- | --- | --- |
| [`crates/rocatoy-core/`](crates/rocatoy-core) | Núcleo, registro de módulos, configuración, atajos, **VM Paste** y **Pegar sin formato** | ✅ Listo |
| [`crates/rocatoy-app/`](crates/rocatoy-app) | Binario `RocaToys.exe` (System Tray, Ajustes GPUI, **Peek** COM nativo e IPC) | ✅ Listo |
| [`crates/rocapin/`](crates/rocapin) | **RocaPin** (librería nativa integrada + servicio) | ✅ Integrado |
| [`crates/roca-monitor/`](crates/roca-monitor) | **RocaMonitor** (librería nativa integrada + barra secundaria) | ✅ Integrado |
| [`crates/roca-color/`](crates/roca-color) | **RocaColor** (librería nativa integrada) | ✅ Integrado |
| [`crates/roca-locksmith/`](crates/roca-locksmith) | **RocaLocksmith** (librería nativa integrada) | ✅ Integrado |
| [`crates/roca-rename/`](crates/roca-rename) | **RocaRename** (librería nativa integrada) | ✅ Integrado |
| [`rocartes/`](rocartes) | **Rocartes** (`Rocartes.exe` + `vendor/gpui`) | ✅ On-demand |
| [`assets/`](assets) | Iconos `.svg`, `.png` y `.ico` de toda la suite | — |

## Compilar desde código fuente

```powershell
# Binario principal con todos los módulos integrados
cargo build --release -p rocatoy-app

# Tests del núcleo
cargo test -p rocatoy-core
```

Los ejecutables finales se colocan en `dist/` (excluido de Git).
