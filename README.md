# mingkey

Bộ gõ tiếng Việt viết bằng Rust cho Windows, **tự tắt khi chơi game** để phím W không bị biến thành `ư`.

## Tính năng

**Gõ**
- Lõi UniKey dịch sang Rust: Telex, đặt dấu kiểu mới / cũ, Backspace rồi gõ tiếp vẫn đặt dấu đúng.
- **Kiểm tra chính tả** và **tự khôi phục**: gõ xong từ không phải tiếng Việt thì trả lại đúng phím đã gõ (`windows` không thành `ưindows`). Danh sách `keep_words` cho những từ luôn giữ nguyên (`rust`).
- **Tự sửa lỗi gõ** khi kết thúc từ: `nhacjccc` → `nhạc`, `biern` → `biển`.
- **Sửa lỗi bàn phím**: bấm nhầm phím bên cạnh (`n`↔`m`, `h`↔`j`), thừa một phím (`trongg`), thiếu một phím (`koa` → khoa), đảo hai phím (`hnaan` → nhân). Chỉ sửa khi chắc chắn; không bao giờ đụng tới từ tiếng Anh, từ lóng (`ko`, `hok`, `lol`) hay từ trong `keep_words`. Xoá ngay sau khi sửa để giữ chữ gốc.
- **Học lỗi riêng của bạn**: mỗi lần bạn xoá rồi gõ lại cho đúng, hoặc giữ một từ đã được sửa, MingKey nhớ lỗi đó (vd. "thiếu h") và lần sau sửa mạnh tay hơn. Xem ở **Gợi ý từ → Lỗi gõ hay gặp**. Lỗi gõ ra một từ có nghĩa khác (`mam` thay vì `nam`) thì không tự sửa, chỉ đưa từ hợp với từ đứng trước lên đầu hộp gợi ý.
- **Phím phục hồi từ** (vd. `Ctrl+Space`): đổi từ đang gõ về đúng các phím đã bấm.
- Tự viết hoa đầu câu / đầu dòng; sửa lỗi xoá chữ ở ô có gợi ý tự động (Excel, thanh địa chỉ trình duyệt).
- Click chuột là kết thúc từ, không sửa nhầm vào chữ cũ.
- **Gõ tắt**: gõ khoá rồi nhấn Space (`vn` → `Việt Nam`), dùng được cả khi đang tắt tiếng Việt.

**Gợi ý từ**
- Hộp gợi ý phía trên chỗ đang gõ: hoàn thành từ (`tr` → trong, trên…) và đoán từ tiếp theo. Chọn bằng phím 1–5 (bật "Chọn gợi ý bằng Tab" nếu muốn dùng Tab).
- Gợi ý tiếng Anh, đoán cả từ gõ sai (`enviroment` → environment). Tự tắt trong game, trình soạn code, terminal.
- Học từ hay gõ (chỉ lưu từ tiếng Việt có trong từ điển, trên máy này). Không gợi ý, không học ở ô mật khẩu.
- Phím bật/tắt gợi ý, hoặc bấm "Gợi ý từ" trong menu khay.

**Chơi game**
- Danh sách game (exe), thêm nhanh "ứng dụng vừa dùng" hoặc chọn từ các ứng dụng đang mở.
- Tự tắt khi có ứng dụng toàn màn hình; giữ phím (giữ W để chạy) thì không thêm dấu.
- **Chat trong game**: Enter mở chat thì bật tiếng Việt, Enter gửi / Esc thì tắt.
- **Gỡ hẳn hook khi trong game** (tuỳ chọn) cho game có anti-cheat khó tính.
- Chạy bằng quyền admin để gõ được trong game / ứng dụng chạy admin.
- Tự cập nhật không bao giờ cài giữa trận: đợi rời game mới cài.

**Ứng dụng**
- Cửa sổ cài đặt nhỏ gọn (Tauri), 4 tab: Chung, Game, Gõ tắt, Hệ thống. Theo sáng/tối của Windows hoặc chọn tay.
- Icon khay **V** xanh / **E** xám. Bấm trái để chuyển, bấm đúp mở cửa sổ, bấm phải mở menu.
- Nhớ Anh/Việt riêng cho từng ứng dụng; tự tắt khi bàn phím không phải tiếng Anh (bộ gõ Nhật, Trung).
- Phát tiếng / hiện V–E cạnh chỗ gõ khi chuyển; cài đặt áp dụng ngay.
- Khởi động cùng Windows, thu xuống khay, tự cập nhật qua GitHub Releases. Chỉ chạy một bản cùng lúc.

## Cấu trúc

```
mingkey/
├── engine/          mingkey-engine (LGPL)
│   └── src/
│       ├── ukengine.rs    lõi UniKey dịch sang Rust (Telex, kiểm tra chính tả, khôi phục phím)
│       ├── lib.rs         Engine: phím vào → Pass / Replace, gõ tắt, tự sửa, gợi ý
│       ├── dict.rs        từ điển tiếng Việt, đoán từ tiếp theo, thói quen gõ (words.txt, phrases.txt)
│       ├── en.rs          gợi ý tiếng Anh, đoán từ gõ sai (en_words.txt, en_chat.txt, en_phrases.txt)
│       └── typo.rs        lỗi bàn phím (phím kề, thừa, thiếu, đảo) và lỗi riêng đã học
├── app/             MingKey.exe (Tauri, MIT)
│   ├── src/
│   │   ├── hook.rs        hook phím + chuột trên luồng riêng, trạng thái dùng chung, game, chat game
│   │   ├── popup.rs       hộp gợi ý và báo V/E cạnh chỗ đang gõ
│   │   ├── hotkey.rs      đọc tên phím tắt và nhận phím tắt
│   │   ├── tray.rs        icon khay V/E và menu
│   │   ├── commands.rs    các lệnh giao diện gọi xuống
│   │   ├── config.rs      %APPDATA%\mingkey\config.toml
│   │   ├── foreground.rs  cửa sổ đang dùng, toàn màn hình, danh sách ứng dụng
│   │   ├── elevate.rs     chạy lại bằng quyền admin
│   │   ├── updater.rs     tự cập nhật qua GitHub Releases
│   │   └── autostart.rs   khởi động cùng Windows (registry HKCU\…\Run)
│   ├── ui/            index.html, style.css, app.js (không cần bundler)
│   └── icons/
└── scripts/release.ps1   build bộ cài đã ký và đăng GitHub Release
```

**Luồng xử lý:** hook `WH_KEYBOARD_LL` bắt phím → `Engine::on_char` đưa phím vào lõi UniKey →
nếu cần đổi chữ thì chặn phím, gửi `Backspace × N` + chữ Unicode bằng `SendInput`.
Phím do `SendInput` sinh ra mang cờ `LLKHF_INJECTED` nên hook bỏ qua, không bị lặp.
Lõi nhớ trạng thái từng chữ nên Backspace rồi gõ tiếp vẫn đặt dấu đúng; gõ xong một từ sai chính tả
(dấu cách, dấu câu) thì trả lại đúng các phím đã gõ.

## Giấy phép

- `engine/` dịch từ lõi `ukengine` của UniKey (Copyright © 2000-2005 Phạm Kim Long), nên theo
  **GNU LGPL phiên bản 2 trở lên**, xem [engine/COPYING](engine/COPYING). Mã nguồn gốc lấy từ
  [ibus-unikey](https://github.com/vn-input/ibus-unikey/tree/master/ukengine).
- Phần còn lại (`app/`, `scripts/`) theo MIT.

## Chống phiền khi chơi game

| Cơ chế | Cách làm | Cấu hình |
|---|---|---|
| Danh sách game | So tên exe của cửa sổ đang dùng (`GetForegroundWindow` → `QueryFullProcessImageNameW`) | `games` |
| Toàn màn hình | `SHQueryUserNotificationState` trả về `QUNS_RUNNING_D3D_FULL_SCREEN` / `QUNS_BUSY` | `auto_off_fullscreen` |
| Giữ phím | Phím đang auto-repeat (giữ W để chạy) thì cho đi thẳng | `pass_held_keys` |
| `w` đứng riêng | Tắt luật `w` → `ư` khi chưa có nguyên âm | `w_standalone` |
| Chat trong game | Enter mở chat thì bật tiếng Việt, Enter / Esc thì tắt | `game_chat_enter` |
| Gỡ hook | Trong game gỡ hẳn hook phím và chuột, rời game gắn lại | `unhook_in_game` |
| Không cập nhật giữa trận | Có bản mới khi đang trong game thì đợi rời game mới cài | `auto_update` |
| Bật/tắt tay | Phím chuyển Anh/Việt | `toggle_key` |

Cấu hình nằm ở `%APPDATA%\mingkey\config.toml`, tạo tự động lần chạy đầu.

## Phím chuyển Anh/Việt

Đổi trong tab **Chung** (bấm "Đổi" rồi nhấn tổ hợp), hoặc đặt trong `config.toml`, ví dụ `toggle_key = "Ctrl+Shift"`.

| Kiểu | Ví dụ | Cách bấm |
|---|---|---|
| Có phím chính | `Alt+Z` (mặc định), `Ctrl+Space`, `Win+Alt+V`, `Ctrl+``, `F9`, `Shift+CapsLock` | Giữ phím bổ trợ rồi bấm phím chính. Phím chính bị chặn, ứng dụng không nhận được. |
| Chỉ phím bổ trợ | `Ctrl+Shift`, `Ctrl+Alt`, `Alt+Shift` | Nhấn đủ rồi **nhả ra**, giống UniKey/EVKey. Nếu giữa chừng bấm phím khác (`Ctrl+Shift+T`) thì không chuyển. |

- Phím bổ trợ: `Ctrl`, `Alt`, `Shift`, `Win`. Phím chính: `A`–`Z`, `0`–`9`, `Space`, `F1`–`F24`, `` ` ``, `CapsLock`.
- Không phân biệt hoa thường, thứ tự tuỳ ý: `shift+ctrl` = `Ctrl+Shift`.
- Viết sai thì mingkey báo lỗi và dùng `Alt+Z`.
- Khi dùng tổ hợp có `Alt`/`Win`, mingkey gửi thêm một phím trống để nhả Alt không mở menu và nhả Win không bật Start.
- `Alt+Shift` và `Win+Space` trùng phím đổi bàn phím của Windows. Nên tránh, hoặc tắt phím đó trong Settings.

> Một số anti-cheat (Vanguard, FACEIT…) có thể để ý tới chương trình hook bàn phím và gửi phím giả. Hãy thêm game vào `games` và bật `unhook_in_game` để mingkey không còn hook nào khi chơi.

## Chạy

```powershell
cargo test --workspace
cargo run -p mingkey
cargo build -p mingkey --release
```

- Bản release (`target\release\mingkey.exe`) không mở cửa sổ console. Muốn có bộ cài `.exe` thì cài `cargo install tauri-cli` rồi chạy `cargo tauri build` trong thư mục `app`.
- Chạy với `--tray` thì chỉ hiện icon khay, không mở cửa sổ (khởi động cùng Windows dùng cách này).
- Xem trước giao diện bằng trình duyệt: mở `app/ui/index.html` qua một máy chủ tĩnh. Khi đó `app.js` tự dùng backend giả.

## Tự cập nhật

App kiểm tra bản mới 15 giây sau khi mở, rồi cứ 6 tiếng kiểm tra lại. Bạn cũng có thể bấm **Khác → Cập nhật → Kiểm tra**. Nếu có bản mới:
- Một dòng báo hiện ở đầu cửa sổ. Bấm **Cập nhật ngay** để tải và cài.
- Nếu bật **Tự cập nhật** (mặc định bật), app tự tải, cài ở chế độ chỉ hiện thanh tiến trình, rồi tự mở lại. Đang chơi game hoặc dùng ứng dụng toàn màn hình thì app đợi, cứ mỗi phút xem lại, rời game rồi mới cài.

App đọc `latest.json` từ bản phát hành mới nhất trên GitHub (`releases/latest/download/latest.json`). Bộ cài tải về được kiểm tra chữ ký bằng khoá công khai trong `app/tauri.conf.json`, nên chỉ những bản do bạn ký mới cài được.

**Phát hành bản mới:**

```powershell
.\scripts\release.ps1 -Version 0.3.0   # đổi phiên bản, commit, đẩy tag v0.3.0
```

Đẩy tag xong, GitHub Actions ([release.yml](.github/workflows/release.yml)) tự build bộ cài, ký và đăng GitHub Release kèm `latest.json`.

> **Khoá riêng** nằm trong GitHub Secrets của repo (`TAURI_SIGNING_PRIVATE_KEY`, không mật khẩu), nên cài lại Windows không mất. Không commit khoá vào repo. Nên giữ thêm một bản sao (vd. trình quản lý mật khẩu): GitHub không cho đọc lại secret, mất cả hai thì các bản đã cài không nhận được bản cập nhật mới nữa.

## Luật gõ (Telex)

- Dấu thanh: `s` sắc, `f` huyền, `r` hỏi, `x` ngã, `j` nặng, `z` xoá dấu. Gõ cuối từ được: `tieengs` → `tiếng`.
- `aa` â, `ee` ê, `oo` ô, `aw` ă, `ow` ơ, `uw` ư, `uow` ươ, `dd` đ, `w` → ư.
- Gõ lặp để huỷ: `ass` → `as`, `aaa` → `aa`.
- Đặt dấu kiểu mới (`hoà`, `thuỷ`) hoặc kiểu cũ (`hòa`, `thủy`): `new_tone_style`.
- `qu` và `gi` được coi là phụ âm đầu: `quý`, `già`, `giếng`.

## Việc tiếp theo

- [x] Icon khay hệ thống, ẩn cửa sổ console ở bản release
- [x] Gõ tắt
- [x] Kiểm tra chính tả, tự khôi phục từ không phải tiếng Việt (`bus`, `class`...)
- [x] Backspace thông minh
- [x] Hook chuột: click chuột thì kết thúc từ
- [x] Nhớ bật/tắt theo từng ứng dụng
- [x] Gợi ý từ, đoán từ tiếp theo, tự sửa lỗi gõ, gợi ý tiếng Anh
- [x] Chat trong game, gỡ hook khi trong game, chạy bằng quyền admin
- [x] Tự cập nhật (không cài giữa trận game)
- [ ] Kiểu gõ VNI
- [ ] Về lâu dài: IME thật qua Text Services Framework (TSF), game tắt IME nên không cần mẹo

## Tham khảo

Trừ lõi gõ dịch từ UniKey (xem phần Giấy phép), mã ở đây viết mới, không chép từ các dự án dưới đây.

**Bộ gõ viết bằng Rust**
- [huytd/goxkey](https://github.com/huytd/goxkey): bộ gõ Telex/VNI bằng Rust cho macOS
- [zerox-dg/vi-rs](https://github.com/zerox-dg/vi-rs) ([crate `vi`](https://docs.rs/crate/vi/latest)): thư viện xử lý tiếng Việt bằng Rust (MIT), dùng cho goxkey
- [bamboo-core (bản Rust)](https://docs.rs/crate/bamboo-core/0.3.8): port từ engine Go của ibus-bamboo; Telex, VNI, VIQR
- [haiphamcoder/unikey-rust](https://github.com/haiphamcoder/unikey-rust): viết lại UniKey bằng Rust (đang phát triển)

**Bộ gõ khác**
- [tuyenvm/OpenKey](https://github.com/tuyenvm/OpenKey): C++, đa nền tảng, GPL-3.0
- [UniKey source](https://www.unikey.org/source.html): engine gốc của UniKey (LGPL), x-unikey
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
