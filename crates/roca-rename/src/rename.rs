use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseMode {
    Keep,
    Lower,
    Upper,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpaceMode {
    Keep,
    Underscore,
    Dash,
}

#[derive(Clone, Debug)]
pub struct RenameRule {
    pub search: String,
    pub replace: String,
    pub prefix: String,
    pub suffix: String,
    pub number_enabled: bool,
    pub number_base: String,
    pub number_start: u32,
    pub number_pad: usize,
    pub case_mode: CaseMode,
    pub space_mode: SpaceMode,
}

impl Default for RenameRule {
    fn default() -> Self {
        Self {
            search: String::new(),
            replace: String::new(),
            prefix: String::new(),
            suffix: String::new(),
            number_enabled: false,
            number_base: "Archivo_".to_owned(),
            number_start: 1,
            number_pad: 3,
            case_mode: CaseMode::Keep,
            space_mode: SpaceMode::Keep,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PreviewItem {
    pub old_path: PathBuf,
    pub old_name: String,
    pub new_name: String,
    pub new_path: PathBuf,
    pub changed: bool,
    pub conflict: Option<String>,
}

fn has_invalid_windows_chars(name: &str) -> bool {
    name.is_empty()
        || name
            .chars()
            .any(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
}

pub fn compute_preview(files: &[PathBuf], rule: &RenameRule) -> Vec<PreviewItem> {
    let source_set: HashSet<String> = files
        .iter()
        .map(|p| p.to_string_lossy().to_lowercase())
        .collect();

    let mut items: Vec<PreviewItem> = files
        .iter()
        .enumerate()
        .map(|(idx, path)| {
            let old_name = path
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            let stem = path
                .file_stem()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default();
            let ext = path
                .extension()
                .map(|f| format!(".{}", f.to_string_lossy()))
                .unwrap_or_default();

            let mut new_stem = if rule.number_enabled {
                let n = rule.number_start + idx as u32;
                let width = rule.number_pad.max(1);
                format!("{}{:0width$}", rule.number_base, n, width = width)
            } else if !rule.search.is_empty() {
                stem.replace(&rule.search, &rule.replace)
            } else {
                stem
            };

            if !rule.prefix.is_empty() {
                new_stem = format!("{}{new_stem}", rule.prefix);
            }
            if !rule.suffix.is_empty() {
                new_stem = format!("{new_stem}{}", rule.suffix);
            }

            new_stem = match rule.space_mode {
                SpaceMode::Keep => new_stem,
                SpaceMode::Underscore => new_stem.replace(' ', "_"),
                SpaceMode::Dash => new_stem.replace(' ', "-"),
            };

            new_stem = match rule.case_mode {
                CaseMode::Keep => new_stem,
                CaseMode::Lower => new_stem.to_lowercase(),
                CaseMode::Upper => new_stem.to_uppercase(),
            };

            let new_name = format!("{new_stem}{ext}");
            let new_path = path
                .parent()
                .map(|p| p.join(&new_name))
                .unwrap_or_else(|| PathBuf::from(&new_name));
            let changed = new_name != old_name;

            PreviewItem {
                old_path: path.clone(),
                old_name,
                new_name,
                new_path,
                changed,
                conflict: None,
            }
        })
        .collect();

    // Detectar duplicados dentro del lote (case-insensitive, como Windows)
    let mut counts: HashMap<String, usize> = HashMap::new();
    for item in &items {
        *counts
            .entry(item.new_path.to_string_lossy().to_lowercase())
            .or_insert(0) += 1;
    }

    for item in &mut items {
        let key = item.new_path.to_string_lossy().to_lowercase();
        if has_invalid_windows_chars(&item.new_name) {
            item.conflict = Some("Carácter inválido".to_owned());
        } else if counts.get(&key).copied().unwrap_or(0) > 1 {
            item.conflict = Some("Nombre duplicado".to_owned());
        } else if item.changed && item.new_path.exists() && !source_set.contains(&key) {
            item.conflict = Some("Ya existe en la carpeta".to_owned());
        }
    }

    items
}

/// Renombra en dos fases (primero a nombre temporal único, luego al final) para evitar colisiones.
/// Devuelve los pares `(antes, despues)` para poder deshacer exactamente.
pub fn apply_rename(items: &[PreviewItem]) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    if items.iter().any(|i| i.conflict.is_some()) {
        return Err("Hay conflictos en la vista previa. Corrígelos antes de renombrar.".to_owned());
    }
    let to_change: Vec<&PreviewItem> = items.iter().filter(|i| i.changed).collect();
    if to_change.is_empty() {
        return Err("No hay cambios que aplicar.".to_owned());
    }

    let pid = std::process::id();
    let mut staged: Vec<(PathBuf, PathBuf, PathBuf)> = Vec::with_capacity(to_change.len());
    for (idx, item) in to_change.iter().enumerate() {
        let parent = item.old_path.parent().unwrap_or_else(|| Path::new("."));
        let tmp = parent.join(format!(".roca_rename_tmp_{pid}_{idx}"));
        if let Err(e) = std::fs::rename(&item.old_path, &tmp) {
            // Rollback de los temporales ya creados
            for (orig, t, _) in staged {
                let _ = std::fs::rename(t, orig);
            }
            return Err(format!("No se pudo preparar {}: {e}", item.old_name));
        }
        staged.push((item.old_path.clone(), tmp, item.new_path.clone()));
    }

    let mut history = Vec::with_capacity(staged.len());
    for (orig, tmp, dest) in staged {
        if let Err(e) = std::fs::rename(&tmp, &dest) {
            let _ = std::fs::rename(&tmp, &orig);
            return Err(format!("Error al renombrar hacia {}: {e}", dest.display()));
        }
        history.push((orig, dest));
    }

    Ok(history)
}

pub fn undo_rename(last_batch: &[(PathBuf, PathBuf)]) -> Result<usize, String> {
    if last_batch.is_empty() {
        return Err("Nada que deshacer.".to_owned());
    }
    let items: Vec<PreviewItem> = last_batch
        .iter()
        .map(|(orig, dest)| PreviewItem {
            old_path: dest.clone(),
            old_name: dest
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default(),
            new_name: orig
                .file_name()
                .map(|f| f.to_string_lossy().into_owned())
                .unwrap_or_default(),
            new_path: orig.clone(),
            changed: orig != dest,
            conflict: None,
        })
        .collect();
    let undone = apply_rename(&items)?;
    Ok(undone.len())
}

fn to_wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

pub fn register_context_menu(embedded: bool) -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("No se pudo obtener la ruta del exe: {e}"))?;
    let exe_str = exe.to_string_lossy();
    let base = r"Software\Classes\*\shell\RocaRename";
    let cmd = if embedded {
        format!("\"{exe_str}\" --rename \"%1\"")
    } else {
        format!("\"{exe_str}\" \"%1\"")
    };
    set_reg_value(base, "", "Renombrar en lote")?;
    set_reg_value(base, "Icon", &format!("\"{exe_str}\",0"))?;
    set_reg_value(&format!(r"{base}\command"), "", &cmd)?;
    Ok(())
}

pub fn unregister_context_menu() -> Result<(), String> {
    unsafe {
        let wide = to_wide(OsStr::new(r"Software\Classes\*\shell\RocaRename"));
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, wide.as_ptr());
    }
    Ok(())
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
            0x00020006,
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        );
        if rc != ERROR_SUCCESS {
            return Err(format!("No se pudo crear clave {subkey}: {rc}"));
        }
        let wide_name = to_wide(OsStr::new(name));
        let name_ptr = if name.is_empty() {
            std::ptr::null()
        } else {
            wide_name.as_ptr()
        };
        let wide_val = to_wide(OsStr::new(value));
        let rc2 = RegSetValueExW(
            hkey,
            name_ptr,
            0,
            REG_SZ,
            wide_val.as_ptr() as *const u8,
            (wide_val.len() * 2) as u32,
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

    #[test]
    fn numbering_and_cleanup_preview() {
        let files = vec![
            PathBuf::from(r"C:\tmp\IMG 1.png"),
            PathBuf::from(r"C:\tmp\IMG 2.png"),
        ];
        let rule = RenameRule {
            number_enabled: true,
            number_base: "Foto ".to_owned(),
            number_start: 10,
            number_pad: 3,
            space_mode: SpaceMode::Underscore,
            case_mode: CaseMode::Lower,
            ..Default::default()
        };
        let prev = compute_preview(&files, &rule);
        assert_eq!(prev[0].new_name, "foto_010.png");
        assert_eq!(prev[1].new_name, "foto_011.png");
        assert!(prev.iter().all(|p| p.conflict.is_none()));
    }

    #[test]
    fn detects_duplicate_conflicts() {
        let files = vec![
            PathBuf::from(r"C:\tmp\a.txt"),
            PathBuf::from(r"C:\tmp\b.txt"),
        ];
        let rule = RenameRule {
            search: "a".to_owned(),
            replace: "b".to_owned(),
            ..Default::default()
        };
        let prev = compute_preview(&files, &rule);
        assert!(prev.iter().all(|p| p.conflict.as_deref() == Some("Nombre duplicado")));
    }

    #[test]
    fn apply_and_undo_roundtrip() {
        let dir = std::env::temp_dir().join(format!("roca_rename_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f1 = dir.join("uno.txt");
        let f2 = dir.join("dos.txt");
        std::fs::write(&f1, "1").unwrap();
        std::fs::write(&f2, "2").unwrap();

        let rule = RenameRule {
            number_enabled: true,
            number_base: "item_".to_owned(),
            number_start: 1,
            number_pad: 2,
            ..Default::default()
        };
        let prev = compute_preview(&[f1.clone(), f2.clone()], &rule);
        let hist = apply_rename(&prev).unwrap();
        assert!(dir.join("item_01.txt").exists());
        assert!(dir.join("item_02.txt").exists());

        let count = undo_rename(&hist).unwrap();
        assert_eq!(count, 2);
        assert!(f1.exists());
        assert!(f2.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
