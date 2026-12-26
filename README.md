# RocaToys

Suite modular ligera para Windows (alternativa propia a PowerToys) hecha en **Rust**, con cada utilidad en su propia carpeta independiente dentro de este repositorio privado.

## Estructura de carpetas

| Carpeta | Utilidad | Estado | Descripción |
| --- | --- | --- | --- |
| [`crates/rocatoy-core/`](crates/rocatoy-core) | **Núcleo RocaToys** | ✅ Listo | Registro de módulos, configuración, atajos globales, **VM Paste** (scancodes ISO ES) y **Pegar sin formato**. |
| [`crates/rocatoy-app/`](crates/rocatoy-app) | **RocaToys (Tray + Ajustes)** | ✅ Listo | Proceso ligero en segundo plano en la bandeja del sistema y ventana de Ajustes en GPUI. |
| [`crates/roca-color/`](crates/roca-color) | **RocaColor** | ✅ Listo | Lupa flotante 11×11 y cuentagotas directo (`HEX`, `RGB`, `HSL`, `Tailwind` + historial). |
| [`crates/roca-locksmith/`](crates/roca-locksmith) | **RocaLocksmith** (*Desbloqueador*) | ✅ Listo | *«¿Qué bloquea esto?»*: detecta procesos que retienen un archivo/carpeta (*Restart Manager*) y permite cerrarlos. |
| [`crates/roca-rename/`](crates/roca-rename) | **RocaRename** | ✅ Listo | Renombrador y numerador en lote con vista previa, detección de conflictos y botón **Deshacer**. |
| [`crates/rocapin/`](crates/rocapin) | **RocaPin** | 🟡 Independiente | *Always on Top* para ventanas (copiado desde `E:\anti\Utilidades\RocaPin`, pendiente de enlazar al panel). |
| [`enquadre/`](enquadre) | **Rocartes** | ✅ Listo | Capturas de pantalla con tiradores, OCR, lupa y selector de color (fork propio de `enquadre`). |
| [`crates/image-resizer/`](crates/image-resizer) | **Image Resizer** | ⏳ Pendiente | Redimensionado, compresión y conversión en lote (`PNG`, `JPG`, `WEBP`, `AVIF`). |
| [`assets/`](assets) | **Iconos y recursos** | — | Logos `.svg`, `.png` y `.ico` de RocaToys y sus utilidades. |

## Compilar todo (excepto `enquadre` y `rocapin`)

```powershell
cargo build --workspace --release
```

Los ejecutables finales se copian a `dist/` (excluido de Git).
