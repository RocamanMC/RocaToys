<div align="center">
  <img src="assets/rocatoy-logo.png" alt="RocaToys" width="96" />
  <h1>RocaToys</h1>
  <p><strong>Suite modular ligera para Windows</strong> — alternativa rápida y sin bloatware a PowerToys, hecha en Rust.</p>
  <p>Descarga cada ejecutable por separado directamente desde aquí o gestiona todo desde <code>RocaToys.exe</code>.</p>
</div>

---

## Descargas directas (Windows `.exe`)

| Icono | Aplicación | Qué hace | Atajo | Descarga |
| :---: | --- | --- | :---: | :---: |
| <img src="assets/rocatoy-logo.png" width="44" alt="RocaToys" /> | **RocaToys** *(Núcleo)* | Panel de **Ajustes GPUI**, icono en la bandeja del sistema, atajos globales, **VM Paste** (`Ctrl+Alt+V`) y **Pegar sin formato** (`Ctrl+Shift+Alt+V`). | Tray | [**RocaToys.exe**](https://github.com/RocamanMC/RocaToys/releases/latest/download/RocaToys.exe) *(10,4 MB)* |
| <img src="rocartes/assets/logo/enquadre-256.png" width="44" alt="Rocartes" /> | **Rocartes** | Capturas de pantalla rápidas con tiradores, anotaciones, OCR, lupa y selector de color. | `Impr Pant` / `Ctrl+Alt+S` | [**Rocartes.exe**](https://github.com/RocamanMC/RocaToys/releases/latest/download/Rocartes.exe) *(12,3 MB)* |
| <img src="assets/icon-color.png" width="44" alt="RocaColor" /> | **RocaColor** | Lupa flotante 11×11 y cuentagotas directo. Copia `HEX`, `RGB`, `HSL` y clase `Tailwind` con historial. | `Ctrl+Alt+C` | [**RocaColor.exe**](https://github.com/RocamanMC/RocaToys/releases/latest/download/RocaColor.exe) *(9,6 MB)* |
| <img src="assets/icon-locksmith.png" width="44" alt="RocaLocksmith" /> | **RocaLocksmith** *(Desbloqueador)* | *«¿Qué bloquea esto?»*: detecta qué proceso retiene un archivo o carpeta y permite cerrarlo. | Desde panel / clic der. | [**RocaLocksmith.exe**](https://github.com/RocamanMC/RocaToys/releases/latest/download/RocaLocksmith.exe) *(9,6 MB)* |
| <img src="crates/rocapin/assets/rocapin.png" width="44" alt="RocaPin" /> | **RocaPin** | *Always on Top* mejorado para ventanas con auto-restauración y modo semitransparente. | `Ctrl+Win+T` | [**RocaPin.exe**](https://github.com/RocamanMC/RocaToys/releases/latest/download/RocaPin.exe) *(0,5 MB)* |
| <img src="assets/icon-rename.png" width="44" alt="RocaRename" /> | **RocaRename** | Renombrador y numerador en lote (buscar/reemplazar, prefijo, sufijo, limpieza) con vista previa y **Deshacer**. | Desde panel / clic der. | [**RocaRename.exe**](https://github.com/RocamanMC/RocaToys/releases/latest/download/RocaRename.exe) *(9,6 MB)* |

> **Ver todos los releases:** [github.com/RocamanMC/RocaToys/releases](https://github.com/RocamanMC/RocaToys/releases)

### Incluidos dentro de `RocaToys.exe` (nativos, 0 procesos extra)
- **VM Paste (`Ctrl + Alt + V`):** pega el texto del portapapeles en máquinas virtuales usando scancodes físicos IBM Set-1 para teclado español (ISO ES). Cancelable con `Esc`.
- **Pegar sin formato (`Ctrl + Shift + Alt + V`):** limpia HTML y estilos del portapapeles y pega solo texto plano.

---

## Estructura del repositorio

Cada utilidad vive en su propia carpeta independiente dentro de este monorepo:

| Carpeta | Contenido | Estado |
| --- | --- | --- |
| [`crates/rocatoy-core/`](crates/rocatoy-core) | Núcleo, registro de módulos, configuración, atajos, **VM Paste** y **Pegar sin formato** | ✅ Listo |
| [`crates/rocatoy-app/`](crates/rocatoy-app) | Binario `RocaToys.exe` (bandeja del sistema + Ajustes GPUI) | ✅ Listo |
| [`rocartes/`](rocartes) | **Rocartes** (`Rocartes.exe` + `vendor/gpui`) | ✅ Listo |
| [`crates/roca-color/`](crates/roca-color) | **RocaColor** (`RocaColor.exe`) | ✅ Listo |
| [`crates/roca-locksmith/`](crates/roca-locksmith) | **RocaLocksmith** (`RocaLocksmith.exe`) | ✅ Listo |
| [`crates/rocapin/`](crates/rocapin) | **RocaPin** (`RocaPin.exe`) | ✅ Listo |
| [`crates/roca-rename/`](crates/roca-rename) | **RocaRename** (`RocaRename.exe`) | ✅ Listo |
| [`crates/image-resizer/`](crates/image-resizer) | **Image Resizer** (`PNG`, `JPG`, `WEBP`, `AVIF` en lote) | ⏳ Pendiente |
| [`assets/`](assets) | Iconos `.svg`, `.png` y `.ico` de toda la suite | — |

## Compilar desde código fuente

```powershell
# Workspace principal (RocaToys, RocaColor, RocaLocksmith, RocaRename)
cargo build --workspace --release

# RocaPin (perfil ultraligero independiente)
cargo build --release --manifest-path crates/rocapin/Cargo.toml
```

Los ejecutables finales se colocan en `dist/` (excluido de Git).
