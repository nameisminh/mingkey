# mingkey

Bộ gõ tiếng Việt viết bằng Rust cho Windows, **tự tắt khi chơi game** để phím W không bị biến thành `ư`.

## Tính năng

- **Ứng dụng có giao diện** (Tauri) theo phong cách [ming-dev.id.vn](https://ming-dev.id.vn/): sáng/tối, 6 màu nhấn, tắt được hiệu ứng chuyển động; phím `T` đổi sáng/tối, `1`–`7` chuyển trang.
- **Icon khay hệ thống**: **V** xanh khi gõ tiếng Việt, **E** xám khi tiếng Anh hoặc đang tạm nghỉ trong game. Bấm trái để chuyển, bấm đúp để mở cửa sổ, bấm phải để mở menu.
- **Cài đặt áp dụng ngay**, không cần khởi động lại.
- **Phím chuyển**: bấm "Ghi phím mới" rồi nhấn tổ hợp, chọn từ phím có sẵn, hoặc tự gõ.
- **Chơi game**: danh sách game, thêm nhanh "ứng dụng vừa dùng" hoặc chọn từ các ứng dụng đang mở, tự tắt khi toàn màn hình, giữ phím thì không thêm dấu.
- **Gõ tắt**: gõ khoá rồi nhấn Space (`vn` → `Việt Nam`).
- **Công cụ**: chuyển cả đoạn văn gõ Telex sang tiếng Việt, khởi động cùng Windows, đóng cửa sổ thì thu xuống khay, mở thư mục cấu hình, khôi phục mặc định.
- Chỉ cho chạy một bản MingKey cùng lúc.

## Cấu trúc

```
mingkey/
├── engine/          mingkey-engine: xử lý Telex và gõ tắt, thuần Rust, có unit test
└── app/             MingKey.exe (Tauri)
    ├── src/
    │   ├── hook.rs        hook bàn phím trên luồng riêng, trạng thái dùng chung, nhận diện game
    │   ├── hotkey.rs      đọc tên phím chuyển và nhận phím chuyển
    │   ├── tray.rs        icon khay V/E và menu
    │   ├── commands.rs    các lệnh giao diện gọi xuống
    │   ├── config.rs      %APPDATA%\mingkey\config.toml
    │   ├── foreground.rs  cửa sổ đang dùng, toàn màn hình, danh sách ứng dụng
    │   └── autostart.rs   khởi động cùng Windows (registry HKCU\…\Run)
    ├── ui/            index.html, style.css, app.js (không cần bundler)
    └── icons/
```

**Luồng xử lý:** hook `WH_KEYBOARD_LL` bắt phím → `Engine::on_char` dựng lại cả từ từ chuỗi phím thô →
nếu khác với chữ gốc thì chặn phím, gửi `Backspace × N` + chữ Unicode bằng `SendInput`.
Phím do `SendInput` sinh ra mang cờ `LLKHF_INJECTED` nên hook bỏ qua, không bị lặp.
Hook chỉ `try_lock` trạng thái: nếu giao diện đang giữ khoá thì phím đi qua, không bao giờ làm treo bàn phím.

## Chống phiền khi chơi game

| Cơ chế | Cách làm | Cấu hình |
|---|---|---|
| Danh sách game | So tên exe của cửa sổ đang dùng (`GetForegroundWindow` → `QueryFullProcessImageNameW`) | `games` |
| Toàn màn hình | `SHQueryUserNotificationState` trả về `QUNS_RUNNING_D3D_FULL_SCREEN` / `QUNS_BUSY` | `auto_off_fullscreen` |
| Giữ phím | Phím đang auto-repeat (giữ W để chạy) thì cho đi thẳng | `pass_held_keys` |
| `w` đứng riêng | Tắt luật `w` → `ư` khi chưa có nguyên âm | `w_standalone` |
| Bật/tắt tay | Phím chuyển Anh/Việt | `toggle_key` |

Cấu hình nằm ở `%APPDATA%\mingkey\config.toml`, tạo tự động lần chạy đầu.

## Phím chuyển Anh/Việt

Đặt trong `config.toml`, ví dụ `toggle_key = "Ctrl+Shift"`, rồi khởi động lại mingkey.

| Kiểu | Ví dụ | Cách bấm |
|---|---|---|
| Có phím chính | `Alt+Z` (mặc định), `Ctrl+Space`, `Win+Alt+V`, `Ctrl+``, `F9`, `Shift+CapsLock` | Giữ phím bổ trợ rồi bấm phím chính. Phím chính bị chặn, ứng dụng không nhận được. |
| Chỉ phím bổ trợ | `Ctrl+Shift`, `Ctrl+Alt`, `Alt+Shift` | Nhấn đủ rồi **nhả ra**, giống UniKey/EVKey. Nếu giữa chừng bấm phím khác (`Ctrl+Shift+T`) thì không chuyển. |

- Phím bổ trợ: `Ctrl`, `Alt`, `Shift`, `Win`. Phím chính: `A`–`Z`, `0`–`9`, `Space`, `F1`–`F24`, `` ` ``, `CapsLock`.
- Không phân biệt hoa thường, thứ tự tuỳ ý: `shift+ctrl` = `Ctrl+Shift`.
- Viết sai thì mingkey báo lỗi và dùng `Alt+Z`.
- Khi dùng tổ hợp có `Alt`/`Win`, mingkey gửi thêm một phím trống để nhả Alt không mở menu và nhả Win không bật Start.
- `Alt+Shift` và `Win+Space` trùng phím đổi bàn phím của Windows. Nên tránh, hoặc tắt phím đó trong Settings.

> Một số anti-cheat có thể để ý tới chương trình hook bàn phím và gửi phím giả. Hãy thêm game vào `games` để mingkey đứng yên hoàn toàn khi chơi.

## Chạy

```powershell
cargo test --workspace
cargo run -p mingkey
cargo build -p mingkey --release
```

- Bản release (`target\release\mingkey.exe`) không mở cửa sổ console. Muốn có bộ cài `.exe` thì cài `cargo install tauri-cli` rồi chạy `cargo tauri build` trong thư mục `app`.
- Chạy với `--tray` thì chỉ hiện icon khay, không mở cửa sổ (khởi động cùng Windows dùng cách này).
- Font của giao diện (Be Vietnam Pro, Bricolage Grotesque, JetBrains Mono) tải từ Google Fonts. Khi không có mạng thì dùng Segoe UI.
- Xem trước giao diện bằng trình duyệt: mở `app/ui/index.html` qua một máy chủ tĩnh. Khi đó `app.js` tự dùng backend giả.

## Luật gõ (Telex)

- Dấu thanh: `s` sắc, `f` huyền, `r` hỏi, `x` ngã, `j` nặng, `z` xoá dấu. Gõ cuối từ được: `tieengs` → `tiếng`.
- `aa` â, `ee` ê, `oo` ô, `aw` ă, `ow` ơ, `uw` ư, `uow` ươ, `dd` đ, `w` → ư.
- Gõ lặp để huỷ: `ass` → `as`, `aaa` → `aa`.
- Đặt dấu kiểu mới (`hoà`, `thuỷ`) hoặc kiểu cũ (`hòa`, `thủy`): `new_tone_style`.
- `qu` và `gi` được coi là phụ âm đầu: `quý`, `già`, `giếng`.

## Việc tiếp theo

- [x] Icon khay hệ thống, ẩn cửa sổ console ở bản release
- [x] Gõ tắt
- [ ] Kiểm tra chính tả: không thêm dấu vào từ không phải tiếng Việt (`bus`, `class`...)
- [ ] Backspace thông minh (hiện tại xoá là bắt đầu từ mới)
- [ ] Hook chuột: click chuột thì kết thúc từ
- [ ] Kiểu gõ VNI
- [ ] Nhớ bật/tắt theo từng ứng dụng
- [ ] Nhúng font vào app để không cần mạng
- [ ] Về lâu dài: IME thật qua Text Services Framework (TSF), game tắt IME nên không cần mẹo

## Tham khảo

Mã ở đây viết mới, không chép từ các dự án dưới đây (nhiều dự án dùng GPL).

**Bộ gõ viết bằng Rust**
- [huytd/goxkey](https://github.com/huytd/goxkey): bộ gõ Telex/VNI bằng Rust cho macOS
- [zerox-dg/vi-rs](https://github.com/zerox-dg/vi-rs) ([crate `vi`](https://docs.rs/crate/vi/latest)): thư viện xử lý tiếng Việt bằng Rust (MIT), dùng cho goxkey
- [bamboo-core (bản Rust)](https://docs.rs/crate/bamboo-core/0.3.8): port từ engine Go của ibus-bamboo; Telex, VNI, VIQR
- [haiphamcoder/unikey-rust](https://github.com/haiphamcoder/unikey-rust): viết lại UniKey bằng Rust (đang phát triển)

**Bộ gõ khác**
- [tuyenvm/OpenKey](https://github.com/tuyenvm/OpenKey): C++, đa nền tảng, GPL-3.0
- [UniKey source](https://www.unikey.org/source.html): engine gốc của UniKey (GPL), x-unikey
- [phatMT97/VKey](https://github.com/phatMT97/VKey): viết lại từ NextKey/OpenKey
- [dct/xvnkb](https://github.com/dct/xvnkb): bộ gõ cổ điển cho X11

**Quy tắc chính tả và đặt dấu**
- [ngonngu.net: Thống nhất vị trí đặt dấu thanh điệu](https://ngonngu.net/cv_datdau_ptl_tltk/85)
- [Keyman: Vietnamese Telex](https://help.keyman.com/keyboard/vietnamese_telex): tuỳ chọn đặt dấu kiểu cũ và kiểu mới
- [Vietnamese alphabet (Wikipedia)](https://en.wikipedia.org/wiki/Vietnamese_alphabet)

**Windows API**
- [LowLevelKeyboardProc](https://learn.microsoft.com/windows/win32/winmsg/lowlevelkeyboardproc), [SendInput](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-sendinput), [SHQueryUserNotificationState](https://learn.microsoft.com/windows/win32/api/shellapi/nf-shellapi-shqueryusernotificationstate)
- [Text Services Framework](https://learn.microsoft.com/windows/win32/tsf/text-services-framework)
- [crate `windows`](https://github.com/microsoft/windows-rs)
