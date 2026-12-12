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
    /// Kiểm tra chính tả: từ không phải tiếng Việt thì thôi bỏ dấu.
    pub spell_check: bool,
    /// Gõ xong một từ sai chính tả thì trả lại đúng phím đã gõ ("windows" không thành "ưindows").
    pub auto_restore: bool,
    /// Tự viết hoa chữ đầu câu (sau . ! ? và dấu cách).
    pub cap_sentence: bool,
    /// Tự viết hoa chữ đầu dòng (sau Enter).
    pub cap_newline: bool,
    /// Sửa lỗi gõ sai chữ ở ô có gợi ý tự động (Excel, trình duyệt, Outlook, LibreOffice, WPS).
    pub fix_autocomplete: bool,
    /// Tự tắt khi có ứng dụng toàn màn hình (game D3D, chế độ "Busy").
    pub auto_off_fullscreen: bool,
    /// Giữ phím (auto-repeat) thì không xử lý dấu, coi như đang chơi game.
    pub pass_held_keys: bool,
    /// Trong game: Enter mở chat thì bật tiếng Việt, Enter gửi / Esc thì tắt.
    pub game_chat_enter: bool,
    /// Trong game: gỡ hẳn hook bàn phím (an toàn tuyệt đối với anti-cheat, nhưng không chat có dấu được).
    pub unhook_in_game: bool,
    /// Nhớ Anh/Việt riêng cho từng ứng dụng, chuyển sang ứng dụng nào thì tự về chế độ đã dùng ở đó.
    pub remember_per_app: bool,
    /// Phím phục hồi từ đang gõ về đúng các phím đã bấm ("" = tắt), vd. "Ctrl+Space".
    pub restore_key: String,
    /// Tự tắt tiếng Việt khi bàn phím của cửa sổ không phải tiếng Anh (vd. đang dùng bộ gõ Nhật, Trung).
    pub off_non_us_layout: bool,
    /// Gõ tắt cả khi đang tắt tiếng Việt.
    pub macro_when_off: bool,
    /// Phát tiếng khi chuyển Anh/Việt.
    pub sound: bool,
    /// Bấm phím chuyển thì hiện V / E cạnh chỗ đang gõ trong giây lát.
    pub mode_hint: bool,
    /// Mở cửa sổ cài đặt cả khi khởi động cùng Windows.
    pub show_on_start: bool,
    /// Giao diện: "system", "light" hoặc "dark".
    pub theme: String,
    /// Gõ xong một từ sai thì tự sửa thành từ đúng ("nhacjccc" → "nhạc", "biern" → "biển").
    pub auto_correct: bool,
    /// Hiện hộp gợi ý từ phía trên chỗ đang gõ.
    pub suggest: bool,
    /// Tab chọn gợi ý đầu tiên. Tắt sẵn: "com" + Tab không bao giờ thành "cơm".
    pub suggest_tab: bool,
    /// Chọn gợi ý bằng phím số 1–5 khi đang gõ dở một từ.
    pub suggest_digits: bool,
    /// Gợi ý từ tiếng Anh, cả từ gõ sai (enviroment → environment): khi gõ tiếng Anh,
    /// hoặc khi đang bật tiếng Việt mà gõ từ không phải tiếng Việt.
    pub suggest_en: bool,
    /// Phím bật/tắt hộp gợi ý ("" = không dùng), vd. "Ctrl+Alt+S".
    pub suggest_key: String,
    /// Học từ hay gõ để xếp gợi ý (chỉ lưu từ tiếng Việt có trong từ điển, trên máy này).
    pub suggest_learn: bool,
    /// Từ gõ xong thì luôn giữ nguyên phím đã gõ (từ tiếng Anh trùng âm tiết tiếng Việt), vd. "rust".
    pub keep_words: Vec<String>,
    /// Tên file exe (không phân biệt hoa thường) luôn tắt tiếng Việt.
    pub games: Vec<String>,
    /// Gõ tắt: khoá (chữ cái) → nội dung, kích hoạt bằng dấu cách.
    pub macros: BTreeMap<String, String>,
    /// Đóng cửa sổ thì thu xuống khay hệ thống thay vì thoát.
    pub close_to_tray: bool,
    /// Luôn chạy bằng quyền admin (để gõ được trong game / ứng dụng chạy bằng quyền admin).
    pub run_as_admin: bool,
    /// Có bản mới thì tự tải và cài (luôn kiểm tra, tắt cái này thì chỉ báo).
    pub auto_update: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            vietnamese: true,
            toggle_key: "Alt+Z".into(),
            new_tone_style: true,
            w_standalone: true,
            spell_check: true,
            auto_restore: true,
            cap_sentence: true,
            cap_newline: true,
            fix_autocomplete: true,
            auto_off_fullscreen: true,
            pass_held_keys: true,
            game_chat_enter: true,
            unhook_in_game: false,
            remember_per_app: false,
            restore_key: String::new(),
            off_non_us_layout: true,
            macro_when_off: false,
            sound: false,
            mode_hint: true,
            show_on_start: false,
            theme: "system".into(),
            auto_correct: true,
            suggest: true,
            suggest_tab: false,
            suggest_digits: true,
            suggest_key: String::new(),
            suggest_en: true,
            suggest_learn: true,
            // Để trống: "rust" / "test" cũng có thể là cách gõ "rút" / "tét" của người khác.
            keep_words: Vec::new(),
            // Game phổ biến đã có sẵn trong BUILTIN_GAMES; đây là danh sách người dùng tự thêm.
            games: vec!["javaw.exe".into()],
            macros: [("vn", "Việt Nam"), ("ko", "không"), ("dc", "được")]
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .into(),
            close_to_tray: true,
            run_as_admin: false,
            auto_update: true,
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
        let toggle = self.toggle_key.parse::<crate::hotkey::Hotkey>().map_err(|e| e.to_string())?;
        if let Some(restore) = self.restore_hotkey() {
            let restore = restore.map_err(|e| format!("Phím phục hồi từ: {e}"))?;
            if restore == toggle {
                return Err("Phím phục hồi từ trùng với phím chuyển Anh/Việt".into());
            }
        }
        if let Some(sk) = self.suggest_hotkey() {
            let sk = sk.map_err(|e| format!("Phím bật/tắt gợi ý: {e}"))?;
            if sk == toggle {
                return Err("Phím bật/tắt gợi ý trùng với phím chuyển Anh/Việt".into());
            }
            if self.restore_hotkey().and_then(Result::ok) == Some(sk) {
                return Err("Phím bật/tắt gợi ý trùng với phím phục hồi từ".into());
            }
        }
        if !["system", "light", "dark"].contains(&self.theme.as_str()) {
            return Err(format!("Giao diện \"{}\" không hợp lệ", self.theme));
        }
        for w in &self.keep_words {
            if w.is_empty() || !w.chars().all(|c| c.is_ascii_alphabetic()) {
                return Err(format!("Từ giữ nguyên \"{w}\" chỉ được chứa chữ cái a–z"));
            }
        }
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
            spell_check: self.spell_check,
            auto_restore: self.auto_restore,
            cap_sentence: self.cap_sentence,
            cap_newline: self.cap_newline,
            macros: self.macros.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            auto_correct: self.auto_correct,
            keep_words: self.keep_words.iter().map(|w| w.to_ascii_lowercase()).collect(),
            english: self.suggest_en,
            learn_typos: self.suggest_learn,
        }
    }

    /// Phím phục hồi từ, `None` nếu tắt.
    pub fn restore_hotkey(&self) -> Option<Result<crate::hotkey::Hotkey, crate::hotkey::ParseError>> {
        let s = self.restore_key.trim();
        (!s.is_empty()).then(|| s.parse())
    }

    /// Phím bật/tắt gợi ý, `None` nếu không dùng.
    pub fn suggest_hotkey(&self) -> Option<Result<crate::hotkey::Hotkey, crate::hotkey::ParseError>> {
        let s = self.suggest_key.trim();
        (!s.is_empty()).then(|| s.parse())
    }

    /// Phím chuyển đã đọc từ `toggle_key`; sai cú pháp thì báo và dùng Alt+Z.
    pub fn hotkey(&self) -> crate::hotkey::Hotkey {
        self.toggle_key.parse().unwrap_or_else(|e| {
            eprintln!("toggle_key không hợp lệ: {e}. Dùng Alt+Z.");
            "Alt+Z".parse().expect("phím mặc định hợp lệ")
        })
    }

    /// Ứng dụng luôn tắt tiếng Việt: game có sẵn, game người dùng thêm,
    /// và mọi bản build game Unreal Engine (`*-Win64-Shipping.exe`).
    pub fn is_game(&self, exe: &str) -> bool {
        let lower = exe.to_ascii_lowercase();
        BUILTIN_GAMES.contains(&lower.as_str())
            || lower.ends_with("-win64-shipping.exe")
            || self.games.iter().any(|g| g.eq_ignore_ascii_case(exe))
    }
}

/// Chế độ Anh/Việt đã dùng ở từng ứng dụng (tên exe viết thường → bật tiếng Việt).
/// Lưu riêng ở `apps.toml` để không đụng tới file cấu hình mà giao diện đang sửa.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
pub struct AppModes {
    #[serde(default)]
    pub apps: BTreeMap<String, bool>,
}

impl AppModes {
    pub fn path() -> PathBuf {
        AppConfig::path().with_file_name("apps.toml")
    }

    pub fn load() -> Self {
        std::fs::read_to_string(Self::path()).ok().and_then(|s| toml::from_str(&s).ok()).unwrap_or_default()
    }

    pub fn save(&self) {
        if let Ok(s) = toml::to_string_pretty(self) {
            let _ = std::fs::write(Self::path(), s);
        }
    }

    pub fn get(&self, exe: &str) -> Option<bool> {
        self.apps.get(&exe.to_ascii_lowercase()).copied()
    }

    /// Ghi nhận; trả về `true` nếu có thay đổi.
    pub fn set(&mut self, exe: &str, vietnamese: bool) -> bool {
        self.apps.insert(exe.to_ascii_lowercase(), vietnamese) != Some(vietnamese)
    }
}

/// Ứng dụng có ô gợi ý tự động điền sẵn và bôi đen phần gợi ý (viết thường): luôn cần sửa.
pub const AUTOCOMPLETE_APPS: &[&str] = &[
    // Bảng tính
    "excel.exe",
    "et.exe",       // WPS Spreadsheets
    "soffice.bin",  // LibreOffice (Calc, Writer)
    "scalc.exe",
    // Thư
    "outlook.exe",
    "olk.exe", // Outlook mới
];

/// Trình duyệt nhân Chromium: chỉ sửa ở thanh địa chỉ và trang bảng tính (Google Sheets...).
/// Trên trang web bình thường (typing test, ô chat...) thì không, vì ký tự đệm U+202F
/// bị trang web coi là dấu cách. Firefox không có ở đây: không phân biệt được thanh địa chỉ
/// với nội dung trang.
pub const CHROMIUM_BROWSERS: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "browser.exe", // Cốc Cốc
    "arc.exe",
];

/// Có cần sửa lỗi ô gợi ý ở ứng dụng này không.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Autocomplete {
    No,
    /// Luôn luôn (Excel, Outlook...).
    Always,
    /// Trình duyệt: tuỳ đang gõ ở thanh địa chỉ hay trong trang.
    Browser,
}

impl AppConfig {
    pub fn autocomplete(&self, exe: &str) -> Autocomplete {
        let lower = exe.to_ascii_lowercase();
        if AUTOCOMPLETE_APPS.contains(&lower.as_str()) {
            Autocomplete::Always
        } else if CHROMIUM_BROWSERS.contains(&lower.as_str()) {
            Autocomplete::Browser
        } else {
            Autocomplete::No
        }
    }
}

/// Trình soạn code và terminal: đã có gợi ý riêng và Tab dùng để tự hoàn thành / thụt lề,
/// nên không gợi ý từ tiếng Anh ở đây.
pub fn code_app(exe: &str) -> bool {
    const APPS: &[&str] = &[
        "code.exe", "code - insiders.exe", "cursor.exe", "windsurf.exe", "zed.exe", "devenv.exe",
        "idea64.exe", "pycharm64.exe", "webstorm64.exe", "rider64.exe", "clion64.exe", "goland64.exe",
        "phpstorm64.exe", "rustrover64.exe", "studio64.exe", "sublime_text.exe", "nvim-qt.exe",
        "windowsterminal.exe", "cmd.exe", "powershell.exe", "pwsh.exe", "conhost.exe",
        "wezterm-gui.exe", "alacritty.exe", "mintty.exe", "putty.exe",
    ];
    APPS.contains(&exe.to_ascii_lowercase().as_str())
}

/// Trang web đang mở là bảng tính có ô gợi ý tự động (theo tiêu đề cửa sổ trình duyệt).
pub fn web_spreadsheet(title: &str) -> bool {
    ["Google Sheets", "Google Trang tính", "Microsoft Excel", "Excel Online"].iter().any(|t| title.contains(t))
}

/// Tên tiến trình *của chính cửa sổ game* (không phải launcher), viết thường.
/// Launcher và client sảnh chờ (Riot Client, LeagueClientUx.exe...) không có ở đây,
/// nên vẫn chat tiếng Việt được ở sảnh.
pub const BUILTIN_GAMES: &[&str] = &[
    "valorant-win64-shipping.exe", // Valorant
    "league of legends.exe",       // Liên Minh Huyền Thoại, Đấu Trường Chân Lý (trong trận)
    "cs2.exe",
    "csgo.exe",
    "dota2.exe",
    "r5apex.exe", // Apex Legends
    "r5apex_dx12.exe",
    "overwatch.exe",
    "tslgame.exe", // PUBG
    "rainbowsix.exe",
    "rainbowsix_vulkan.exe",
    "cod.exe", // Call of Duty / Warzone
    "crossfire.exe",
    "escapefromtarkov.exe",
    "rustclient.exe",
    "project8.exe", // Deadlock
    "robloxplayerbeta.exe",
    "minecraft.windows.exe",
    "genshinimpact.exe",
    "starrail.exe",
    "zenlesszonezero.exe",
    // Path of Exile 1 và 2 (bản thường, Steam, Epic, Kakao)
    "pathofexile.exe",
    "pathofexile_x64.exe",
    "pathofexilesteam.exe",
    "pathofexile_x64steam.exe",
    "pathofexileegs.exe",
    "pathofexile_x64egs.exe",
    "pathofexile_kg.exe",
    "pathofexile_x64_kg.exe",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_games() {
        let cfg = AppConfig::default();
        for exe in ["VALORANT-Win64-Shipping.exe", "League of Legends.exe", "cs2.exe", "FortniteClient-Win64-Shipping.exe", "javaw.exe", "PathOfExile.exe", "PathOfExileSteam.exe", "PathOfExile_x64.exe"] {
            assert!(cfg.is_game(exe), "{exe}");
        }
        for exe in ["LeagueClientUx.exe", "RiotClientServices.exe", "chrome.exe", "Code.exe"] {
            assert!(!cfg.is_game(exe), "{exe}");
        }
    }

    #[test]
    fn detects_autocomplete_apps() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.autocomplete("EXCEL.EXE"), Autocomplete::Always);
        assert_eq!(cfg.autocomplete("chrome.exe"), Autocomplete::Browser);
        assert_eq!(cfg.autocomplete("msedge.exe"), Autocomplete::Browser);
        // Firefox: không phân biệt được thanh địa chỉ với trang web, nên không sửa.
        assert_eq!(cfg.autocomplete("firefox.exe"), Autocomplete::No);
        assert_eq!(cfg.autocomplete("WINWORD.EXE"), Autocomplete::No);
        assert_eq!(cfg.autocomplete("notepad.exe"), Autocomplete::No);
        assert!(web_spreadsheet("Bảng tính không có tiêu đề - Google Trang tính - Google Chrome"));
        assert!(web_spreadsheet("Budget - Google Sheets - Microsoft Edge"));
        assert!(!web_spreadsheet("Monkeytype - Google Chrome"));
    }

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
    fn validates_restore_key() {
        let mut cfg = AppConfig::default();
        cfg.restore_key = "Ctrl+Space".into();
        cfg.validate().unwrap();
        cfg.restore_key = cfg.toggle_key.clone();
        assert!(cfg.validate().is_err());
        cfg.restore_key = "Ctrl+Banana".into();
        assert!(cfg.validate().is_err());
        cfg.restore_key = "  ".into();
        cfg.validate().unwrap();
    }

    #[test]
    fn validates_suggest_key() {
        let mut cfg = AppConfig::default();
        cfg.suggest_key = "Ctrl+Alt+S".into();
        cfg.validate().unwrap();
        cfg.suggest_key = cfg.toggle_key.clone();
        assert!(cfg.validate().is_err());
        cfg.restore_key = "F8".into();
        cfg.suggest_key = "F8".into();
        assert!(cfg.validate().is_err());
        cfg.suggest_key = "Ctrl+Banana".into();
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn app_modes_ignore_case() {
        let mut m = AppModes::default();
        assert!(m.set("Code.exe", false));
        assert!(!m.set("code.EXE", false));
        assert_eq!(m.get("CODE.exe"), Some(false));
        assert_eq!(m.get("zalo.exe"), None);
    }

    #[test]
    fn rejects_bad_macro_key() {
        let mut cfg = AppConfig::default();
        cfg.macros.insert("v n".into(), "x".into());
        assert!(cfg.validate().is_err());
    }
}
