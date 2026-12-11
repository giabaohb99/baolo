//! Khoá API của trợ lý AI do người dùng tự nhập.
//!
//! Chỉ lưu trong OS Keyring (Windows Credential Manager / Apple Keychain / Secret Service),
//! tách theo hồ sơ như phiên đăng nhập — không bao giờ ghi ra tệp cấu hình hay log.

/// Tên mục trong keyring cho từng nhà cung cấp. Chỉ nhận chữ thường ASCII để không ghép ra tên lạ.
fn entry_user(provider: &str) -> Option<String> {
    let p = provider.trim();
    (!p.is_empty() && p.len() <= 24 && p.bytes().all(|b| b.is_ascii_lowercase()))
        .then(|| format!("ai_key_{p}"))
}

#[cfg(not(test))]
mod store {
    pub fn get(user: &str) -> Option<String> {
        let entry = keyring::Entry::new(&crate::core::keyring_service(), user).ok()?;
        match entry.get_password() {
            Ok(s) if !s.trim().is_empty() => Some(s),
            _ => None,
        }
    }

    pub fn set(user: &str, key: &str) -> Result<(), String> {
        let entry = keyring::Entry::new(&crate::core::keyring_service(), user)
            .map_err(|e| e.to_string())?;
        if key.is_empty() {
            return match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(e) => Err(e.to_string()),
            };
        }
        entry.set_password(key).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod store {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    fn mem() -> &'static Mutex<HashMap<String, String>> {
        static M: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
        M.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub fn get(user: &str) -> Option<String> {
        mem().lock().ok()?.get(user).cloned()
    }

    pub fn set(user: &str, key: &str) -> Result<(), String> {
        let mut g = mem().lock().map_err(|e| e.to_string())?;
        if key.is_empty() {
            g.remove(user);
        } else {
            g.insert(user.to_string(), key.to_string());
        }
        Ok(())
    }
}

/// Khoá API đã lưu cho nhà cung cấp (`"claude"`, `"openai"`, `"gemini"`), nếu có.
pub fn get(provider: &str) -> Option<String> {
    store::get(&entry_user(provider)?)
}

/// Lưu khoá API; chuỗi rỗng = xoá khoá.
pub fn set(provider: &str, key: &str) -> Result<(), String> {
    let user = entry_user(provider).ok_or_else(|| "nhà cung cấp không hợp lệ".to_string())?;
    store::set(&user, key.trim())
}

#[cfg(test)]
mod tests {
    #[test]
    fn set_get_delete_roundtrip_and_rejects_odd_provider_names() {
        assert!(super::get("claude").is_none());
        super::set("claude", "  sk-test  ").unwrap();
        assert_eq!(super::get("claude").as_deref(), Some("sk-test"));
        assert!(super::get("openai").is_none());
        super::set("claude", "").unwrap();
        assert!(super::get("claude").is_none());
        assert!(super::set("../x", "k").is_err());
        assert!(super::set("Claude", "k").is_err());
        assert!(super::get("").is_none());
    }
}
