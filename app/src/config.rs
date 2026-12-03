use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct AppConfig {
    /// Bật tiếng Việt khi khởi động.
    pub vietnamese: bool,
    /// Phím chuyển Anh/Việt, vd. "Alt+Z", "Ctrl+Shift", "Ctrl+Space", "F9", "Ctrl+`".
    pub toggle_key: String,
    /// Đặt dấu kiểu mới: hoà, thuỷ.
    pub new_tone_style: bool,
    /// `w` đứng một mình → `ư`.
    pub w_standalone: bool,
    /// Tự tắt khi có ứng dụng toàn màn hình (game D3D, chế độ "Busy").
    pub auto_off_fullscreen: bool,
    /// Giữ phím (auto-repeat) thì không xử lý dấu, coi như đang chơi game.
    pub pass_held_keys: bool,
    /// Tên file exe (không phân biệt hoa thường) luôn tắt tiếng Việt.
    pub games: Vec<String>,
    /// Gõ tắt: khoá (chữ cái) → nội dung, kích hoạt bằng dấu cách.
    pub macros: BTreeMap<String, String>,
    /// Đóng cửa sổ thì thu xuống khay hệ thống thay vì thoát.
    pub close_to_tray: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            vietnamese: true,
            toggle_key: "Alt+Z".into(),
            new_tone_style: true,
            w_standalone: true,
            auto_off_fullscreen: true,
            pass_held_keys: true,
            games: ["valorant.exe", "cs2.exe", "leagueoflegends.exe", "league of legends.exe", "minecraft.exe", "javaw.exe", "genshinimpact.exe", "dota2.exe"]
                .map(String::from)
                .to_vec(),
            macros: [("vn", "Việt Nam"), ("ko", "không"), ("dc", "được")]
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .into(),
            close_to_tray: true,
        }
    }
}

impl AppConfig {
    /// `%APPDATA%\mingkey\config.toml`.
    pub fn path() -> PathBuf {
        let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        base.join("mingkey").join("config.toml")
    }

    /// Đọc config; tạo file mặc định nếu chưa có.
    pub fn load() -> Self {
        let path = Self::path();
        match std::fs::read_to_string(&path) {
            Ok(s) => toml::from_str(&s).unwrap_or_else(|e| {
                eprintln!("Lỗi đọc {}: {e}. Dùng cấu hình mặc định.", path.display());
                Self::default()
            }),
            Err(_) => {
                let cfg = Self::default();
                let _ = cfg.save();
                cfg
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::path();
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let s = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&path, s).map_err(|e| e.to_string())
    }

    /// Kiểm tra trước khi lưu từ giao diện.
    pub fn validate(&self) -> Result<(), String> {
        self.toggle_key.parse::<crate::hotkey::Hotkey>().map_err(|e| e.to_string())?;
        for key in self.macros.keys() {
            if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphabetic()) {
                return Err(format!("Khoá gõ tắt \"{key}\" chỉ được chứa chữ cái a–z"));
            }
        }
        Ok(())
    }

    pub fn engine_config(&self) -> mingkey_engine::Config {
        mingkey_engine::Config {
            new_tone_style: self.new_tone_style,
            w_standalone: self.w_standalone,
            macros: self.macros.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        }
    }

    /// Phím chuyển đã đọc từ `toggle_key`; sai cú pháp thì báo và dùng Alt+Z.
    pub fn hotkey(&self) -> crate::hotkey::Hotkey {
        self.toggle_key.parse().unwrap_or_else(|e| {
            eprintln!("toggle_key không hợp lệ: {e}. Dùng Alt+Z.");
            "Alt+Z".parse().expect("phím mặc định hợp lệ")
        })
    }

    pub fn is_game(&self, exe: &str) -> bool {
        self.games.iter().any(|g| g.eq_ignore_ascii_case(exe))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_roundtrips_and_validates() {
        let cfg = AppConfig::default();
        cfg.validate().unwrap();
        let back: AppConfig = toml::from_str(&toml::to_string_pretty(&cfg).unwrap()).unwrap();
        assert_eq!(back, cfg);
    }

    #[test]
    fn old_config_without_new_fields_still_loads() {
        let cfg: AppConfig = toml::from_str("vietnamese = false\ngames = [\"a.exe\"]").unwrap();
        assert!(!cfg.vietnamese);
        assert_eq!(cfg.toggle_key, "Alt+Z");
    }

    #[test]
    fn rejects_bad_macro_key() {
        let mut cfg = AppConfig::default();
        cfg.macros.insert("v n".into(), "x".into());
        assert!(cfg.validate().is_err());
    }
}
