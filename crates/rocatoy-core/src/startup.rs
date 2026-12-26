use std::ptr::null_mut;
use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_SZ, RegCloseKey,
    RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP_NAME: &str = "RocaToys";

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn is_enabled() -> bool {
    let key_name = to_wide(RUN_KEY);
    let value_name = to_wide(APP_NAME);
    let mut hkey: HKEY = null_mut();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, key_name.as_ptr(), 0, KEY_QUERY_VALUE, &mut hkey) != 0 {
            return false;
        }
        let exists = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        ) == 0;
        RegCloseKey(hkey);
        exists
    }
}

pub fn set_enabled(enable: bool) -> Result<(), String> {
    let key_name = to_wide(RUN_KEY);
    let value_name = to_wide(APP_NAME);
    let mut hkey: HKEY = null_mut();
    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, key_name.as_ptr(), 0, KEY_SET_VALUE, &mut hkey) != 0 {
            return Err("No se pudo abrir la clave de inicio de Windows".to_owned());
        }
        let res = if enable {
            let exe = std::env::current_exe()
                .map_err(|e| format!("No se pudo obtener la ruta del exe: {e}"))?;
            let quoted = to_wide(&format!("\"{}\"", exe.display()));
            RegSetValueExW(
                hkey,
                value_name.as_ptr(),
                0,
                REG_SZ,
                quoted.as_ptr() as *const u8,
                (quoted.len() * 2) as u32,
            )
        } else {
            RegDeleteValueW(hkey, value_name.as_ptr())
        };
        RegCloseKey(hkey);
        if res == 0 || !enable {
            Ok(())
        } else {
            Err(format!("Error al actualizar inicio de Windows (código {res})"))
        }
    }
}
