# TODO — RocaToys

- [x] Núcleo en segundo plano (`RocaToys.exe`) con System Tray, instancia única, autoarranque con Windows y configuración central.
- [x] Panel de configuración GPUI (activar/desactivar módulos, grabar atajos con protección anti-tecla suelta, detección de atajos repetidos en rojo y modales `i` / `Configurar`).
- [x] Integrar **Rocartes** (`Rocartes.exe`, optimizado a `4,61 MB`).
- [x] Integrar **RocaPin** nativo dentro de `RocaToys.exe` (borde en tiempo real en `Configurar RocaPin`).
- [x] Integrar **RocaMonitor** nativo dentro de `RocaToys.exe` (panel en vivo + icono de barritas en barra de tareas secundaria arrastrable y selector `Solo principal` / `Solo secundaria` / `En todas`).
- [x] Integrar **RocaTraductor** (`RocaTraductor.exe`, modo *on-demand* con traducción *in-situ*).
- [x] Integrar **RocaConverter** (`RocaConverter.exe`, conversor universal y redimensionador de imágenes en lote).
- [x] Integrar **RocaColor** (`Color Picker`) dentro de `RocaToys.exe`.
- [x] Integrar **RocaLocksmith** (`Desbloqueador`) dentro de `RocaToys.exe`.
- [x] Integrar **RocaRename** (`Renombrador en lote`) dentro de `RocaToys.exe`.
- [x] Añadir **VM Paste** nativo en Rust (scancodes IBM Set-1 ISO ES).
- [x] Añadir **Pegar sin formato** nativo en Rust.
- [x] Añadir **Peek** (`Ctrl + Espacio`) con lectura COM nativa (sin PowerShell).
- [x] Canal IPC (`\\.\pipe\rocatoy`) para lanzar módulos desde **RocaHub** (`Alt + Espacio`).
