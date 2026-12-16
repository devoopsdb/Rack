use crate::i18n::Lang;
use crate::models::{AppError, ErrorCode, SettingsSnapshot, SettingsState};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

#[derive(Debug, Serialize, Deserialize)]
struct SettingsFile {
    version: u32,
    language: String,
}

pub fn settings_path(config_dir: &Path) -> PathBuf {
    config_dir.join("settings.json")
}

pub fn read_snapshot(config_dir: &Path) -> SettingsSnapshot {
    let path = settings_path(config_dir);
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            return SettingsSnapshot {
                language: Lang::Az.code().to_string(),
                settings_state: SettingsState::Missing,
            };
        }
        Err(_) => {
            return SettingsSnapshot {
                language: Lang::Az.code().to_string(),
                settings_state: SettingsState::Invalid,
            };
        }
    };
    let parsed: Result<SettingsFile, _> = serde_json::from_str(&raw);
    match parsed {
        Ok(file) if file.version == 1 => match Lang::from_code(&file.language) {
            Some(lang) => SettingsSnapshot {
                language: lang.code().to_string(),
                settings_state: SettingsState::Ok,
            },
            None => SettingsSnapshot {
                language: Lang::Az.code().to_string(),
                settings_state: SettingsState::Invalid,
            },
        },
        _ => SettingsSnapshot {
            language: Lang::Az.code().to_string(),
            settings_state: SettingsState::Invalid,
        },
    }
}

pub fn read_lang(config_dir: &Path) -> Lang {
    Lang::from_code(&read_snapshot(config_dir).language).unwrap_or(Lang::Az)
}

pub fn write_language(config_dir: &Path, lang: Lang) -> Result<SettingsSnapshot, AppError> {
    write_language_localized(config_dir, lang, lang)
}

fn write_language_localized(
    config_dir: &Path,
    lang: Lang,
    error_lang: Lang,
) -> Result<SettingsSnapshot, AppError> {
    fs::create_dir_all(config_dir).map_err(|_| AppError::of(ErrorCode::IoError, error_lang))?;
    let payload = serde_json::to_string_pretty(&SettingsFile {
        version: 1,
        language: lang.code().to_string(),
    })
    .map_err(|_| AppError::of(ErrorCode::Internal, error_lang))?;
    let tmp = config_dir.join("settings.json.tmp");
    let final_path = settings_path(config_dir);
    fs::write(&tmp, format!("{payload}\n"))
        .map_err(|_| AppError::of(ErrorCode::IoError, error_lang))?;
    if fs::rename(&tmp, &final_path).is_err() {
        let _ = fs::remove_file(&tmp);
        return Err(AppError::of(ErrorCode::IoError, error_lang));
    }
    Ok(SettingsSnapshot {
        language: lang.code().to_string(),
        settings_state: SettingsState::Ok,
    })
}

pub fn current_lang(lang: &RwLock<Lang>) -> Lang {
    lang.read().map(|value| *value).unwrap_or(Lang::Az)
}

/// Persists the language after updating in-memory state, restoring the previous language on failure.
pub fn set_language_in_state(
    lang_lock: &RwLock<Lang>,
    config_dir: &Path,
    code: &str,
) -> Result<SettingsSnapshot, AppError> {
    let current = current_lang(lang_lock);
    let new_lang = match Lang::from_code(code) {
        Some(value) => value,
        None => {
            return Err(AppError::validation_key(
                current,
                crate::i18n::Key::InvalidLanguage,
            ))
        }
    };
    {
        let mut guard = lang_lock.write().map_err(|_| {
            AppError::with_key(ErrorCode::Internal, current, crate::i18n::Key::DatabaseLock)
        })?;
        *guard = new_lang;
    }
    match write_language_localized(config_dir, new_lang, current) {
        Ok(snapshot) => Ok(snapshot),
        Err(err) => {
            if let Ok(mut guard) = lang_lock.write() {
                *guard = current;
            }
            Err(err)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::temp_test_dir;

    #[test]
    fn settings_missing_returns_az_missing_without_writing() {
        let dir = temp_test_dir("settings-missing");
        let snapshot = read_snapshot(&dir);
        assert_eq!(snapshot.language, "az");
        assert_eq!(snapshot.settings_state, SettingsState::Missing);
        assert!(!settings_path(&dir).exists());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn settings_invalid_json_and_unknown_language_return_invalid() {
        let dir = temp_test_dir("settings-invalid");
        fs::create_dir_all(&dir).unwrap();
        fs::write(settings_path(&dir), "{broken").unwrap();
        let broken = read_snapshot(&dir);
        assert_eq!(broken.settings_state, SettingsState::Invalid);
        assert_eq!(broken.language, "az");

        fs::write(
            settings_path(&dir),
            serde_json::json!({"version": 1, "language": "de"}).to_string(),
        )
        .unwrap();
        let unknown = read_snapshot(&dir);
        assert_eq!(unknown.settings_state, SettingsState::Invalid);
        assert_eq!(unknown.language, "az");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn settings_valid_reads_back_without_modifying_file() {
        let dir = temp_test_dir("settings-read");
        fs::create_dir_all(&dir).unwrap();
        let raw = "{\n  \"version\": 1,\n  \"language\": \"ru\"\n}\n";
        fs::write(settings_path(&dir), raw).unwrap();
        let before = fs::read(settings_path(&dir)).unwrap();
        let snapshot = read_snapshot(&dir);
        assert_eq!(snapshot.language, "ru");
        assert_eq!(snapshot.settings_state, SettingsState::Ok);
        let after = fs::read(settings_path(&dir)).unwrap();
        assert_eq!(before, after);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn settings_atomic_write_creates_valid_json_and_no_temp_file() {
        let dir = temp_test_dir("settings-write");
        let snapshot = write_language(&dir, Lang::En).unwrap();
        assert_eq!(snapshot.settings_state, SettingsState::Ok);
        let raw = fs::read_to_string(settings_path(&dir)).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["version"], 1);
        assert_eq!(parsed["language"], "en");
        assert!(!dir.join("settings.json.tmp").exists());
        assert_eq!(read_snapshot(&dir).language, "en");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn set_language_rejects_unknown_code_and_restores_on_write_failure() {
        let dir = temp_test_dir("settings-state");
        let lock = RwLock::new(Lang::Az);
        let bad = set_language_in_state(&lock, &dir, "de").unwrap_err();
        assert_eq!(bad.code, "validation");
        assert_eq!(current_lang(&lock), Lang::Az);

        // Create the target settings path as a directory so rename fails after the in-memory update.
        fs::create_dir_all(settings_path(&dir)).unwrap();
        let failed = set_language_in_state(&lock, &dir, "en").unwrap_err();
        assert_eq!(failed.code, "io_error");
        assert_eq!(current_lang(&lock), Lang::Az);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn set_language_updates_memory_and_disk() {
        let dir = temp_test_dir("settings-set");
        let lock = RwLock::new(Lang::Az);
        let snapshot = set_language_in_state(&lock, &dir, "ru").unwrap();
        assert_eq!(snapshot.language, "ru");
        assert_eq!(current_lang(&lock), Lang::Ru);
        assert_eq!(read_snapshot(&dir).language, "ru");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn poisoned_language_lock_reads_default() {
        let lock = RwLock::new(Lang::En);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = lock.write().unwrap();
            panic!("poison");
        }));
        assert!(result.is_err());
        assert_eq!(current_lang(&lock), Lang::Az);
    }
}
