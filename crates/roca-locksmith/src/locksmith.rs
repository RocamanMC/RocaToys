use std::collections::HashSet;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_MORE_DATA, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, REG_SZ,
};
use windows_sys::Win32::System::RestartManager::{
    CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmGetList, RmRegisterResources,
    RmStartSession,
};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess,
};

#[derive(Clone, Debug)]
pub struct LockingProcess {
    pub pid: u32,
    pub name: String,
    pub app_type: String,
    pub exe_path: Option<String>,
}

fn to_wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

fn from_wide_nul(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Recoge rutas a inspeccionar: si es archivo, solo ese; si es carpeta, hasta `max_files` archivos dentro.
fn collect_targets(path: &Path, max_files: usize) -> Vec<PathBuf> {
    if !path.exists() {
        return Vec::new();
    }
    if path.is_file() {
        return vec![path.to_path_buf()];
    }
    let mut out = Vec::new();
    let mut stack = vec![(path.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        if depth > 4 || out.len() >= max_files {
            break;
        }
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if out.len() >= max_files {
                break;
            }
            let p = entry.path();
            if p.is_file() {
                out.push(p);
            } else if p.is_dir() {
                stack.push((p, depth + 1));
            }
        }
    }
    out
}

fn app_type_label(t: i32) -> &'static str {
    match t {
        0 => "Desconocido",
        1 => "Ventana principal",
        2 => "Otra ventana",
        3 => "Servicio",
        4 => "Explorador",
        5 => "Consola",
        1000 => "Crítico",
        _ => "Aplicación",
    }
}

fn get_process_exe(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok != 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            None
        }
    }
}

/// Consulta Windows Restart Manager para encontrar qué procesos mantienen abierto un archivo o carpeta.
pub fn find_locking_processes(target: &Path) -> Result<Vec<LockingProcess>, String> {
    let targets = collect_targets(target, 250);
    if targets.is_empty() {
        return Err("La ruta no existe o está vacía.".to_owned());
    }

    let wide_paths: Vec<Vec<u16>> = targets.iter().map(|p| to_wide(p.as_os_str())).collect();
    let ptrs: Vec<*const u16> = wide_paths.iter().map(|w| w.as_ptr()).collect();

    unsafe {
        let mut session: u32 = 0;
        let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
        let rc = RmStartSession(&mut session, 0, key.as_mut_ptr());
        if rc != ERROR_SUCCESS {
            return Err(format!("RmStartSession falló (código {rc})"));
        }

        let reg_rc = RmRegisterResources(
            session,
            ptrs.len() as u32,
            ptrs.as_ptr(),
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
        );
        if reg_rc != ERROR_SUCCESS {
            RmEndSession(session);
            return Err(format!("RmRegisterResources falló (código {reg_rc})"));
        }

        let mut needed: u32 = 0;
        let mut count: u32 = 0;
        let mut reason: u32 = 0;
        let mut rc = RmGetList(
            session,
            &mut needed,
            &mut count,
            std::ptr::null_mut(),
            &mut reason,
        );

        let mut results = Vec::new();
        if rc == ERROR_MORE_DATA && needed > 0 {
            let mut infos: Vec<RM_PROCESS_INFO> = vec![std::mem::zeroed(); needed as usize];
            count = needed;
            rc = RmGetList(session, &mut needed, &mut count, infos.as_mut_ptr(), &mut reason);
            if rc == ERROR_SUCCESS {
                let mut seen = HashSet::new();
                for info in infos.into_iter().take(count as usize) {
                    let pid = info.Process.dwProcessId;
                    if !seen.insert(pid) {
                        continue;
                    }
                    let mut name = from_wide_nul(&info.strAppName);
                    let exe_path = get_process_exe(pid);
                    if name.trim().is_empty() {
                        name = exe_path
                            .as_deref()
                            .and_then(|p| Path::new(p).file_name())
                            .map(|f| f.to_string_lossy().into_owned())
                            .unwrap_or_else(|| format!("PID {pid}"));
                    }
                    results.push(LockingProcess {
                        pid,
                        name,
                        app_type: app_type_label(info.ApplicationType).to_owned(),
                        exe_path,
                    });
                }
            }
        }

        RmEndSession(session);

        if rc != ERROR_SUCCESS && rc != ERROR_MORE_DATA {
            return Err(format!("RmGetList falló (código {rc})"));
        }
        Ok(results)
    }
}

/// Termina un proceso por PID.
pub fn kill_process(pid: u32) -> Result<(), String> {
    if pid == 0 || pid == 4 {
        return Err("No se puede cerrar un proceso del sistema.".to_owned());
    }
    if pid == std::process::id() {
        return Err("No puedes cerrar el propio Desbloqueador.".to_owned());
    }
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
        if handle.is_null() {
            return Err(format!(
                "Sin permisos para cerrar PID {pid}. Prueba como administrador."
            ));
        }
        let ok = TerminateProcess(handle, 1);
        CloseHandle(handle);
        if ok == 0 {
            return Err(format!("Windows no permitió cerrar PID {pid}."));
        }
    }
    Ok(())
}

/// Registra "¿Qué bloquea esto?" en el menú contextual de HKCU (sin admin).
pub fn register_context_menu(embedded: bool) -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("No se pudo obtener la ruta del exe: {e}"))?;
    let exe_str = exe.to_string_lossy();
    let cmd = if embedded {
        format!("\"{exe_str}\" --locksmith \"%1\"")
    } else {
        format!("\"{exe_str}\" \"%1\"")
    };

    for base in [
        r"Software\Classes\*\shell\RocaLocksmith",
        r"Software\Classes\Directory\shell\RocaLocksmith",
    ] {
        set_reg_default(base, "¿Qué bloquea esto?")?;
        set_reg_value(base, "Icon", &format!("\"{exe_str}\",0"))?;
        set_reg_default(&format!(r"{base}\command"), &cmd)?;
    }
    Ok(())
}

pub fn unregister_context_menu() -> Result<(), String> {
    for base in [
        r"Software\Classes\*\shell\RocaLocksmith",
        r"Software\Classes\Directory\shell\RocaLocksmith",
    ] {
        unsafe {
            let wide = to_wide(OsStr::new(base));
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, wide.as_ptr());
        }
    }
    Ok(())
}

fn set_reg_default(subkey: &str, value: &str) -> Result<(), String> {
    set_reg_value(subkey, "", value)
}

fn set_reg_value(subkey: &str, name: &str, value: &str) -> Result<(), String> {
    unsafe {
        let mut hkey = std::ptr::null_mut();
        let wide_key = to_wide(OsStr::new(subkey));
        let rc = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            wide_key.as_ptr(),
            0,
            std::ptr::null_mut(),
            0,
            0x00020006, // KEY_WRITE
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        );
        if rc != ERROR_SUCCESS {
            return Err(format!("No se pudo crear clave de registro {subkey}: {rc}"));
        }
        let wide_name = to_wide(OsStr::new(name));
        let name_ptr = if name.is_empty() {
            std::ptr::null()
        } else {
            wide_name.as_ptr()
        };
        let wide_val = to_wide(OsStr::new(value));
        let byte_len = (wide_val.len() * 2) as u32;
        let rc2 = RegSetValueExW(
            hkey,
            name_ptr,
            0,
            REG_SZ,
            wide_val.as_ptr() as *const u8,
            byte_len,
        );
        RegCloseKey(hkey);
        if rc2 != ERROR_SUCCESS {
            return Err(format!("No se pudo escribir valor de registro: {rc2}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::OpenOptions;

    #[test]
    fn detects_open_file_in_current_process() {
        let tmp = std::env::temp_dir().join(format!("roca_lock_test_{}.tmp", std::process::id()));
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(true)
            .open(&tmp)
            .expect("open temp file");

        let list = find_locking_processes(&tmp).expect("query restart manager");
        drop(file);
        let _ = std::fs::remove_file(&tmp);

        // Restart Manager debe detectar al propio proceso si mantiene el archivo abierto
        assert!(
            list.iter().any(|p| p.pid == std::process::id()),
            "esperaba detectar PID {} en {:?}",
            std::process::id(),
            list
        );
    }
}
