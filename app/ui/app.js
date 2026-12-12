// MingKey UI. Trong Tauri thì gọi lõi Rust; mở bằng trình duyệt thường thì dùng backend giả để xem trước.
"use strict";

const $ = (s) => document.querySelector(s);
const $$ = (s) => [...document.querySelectorAll(s)];
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);

// ---------- Backend ----------
const T = window.__TAURI__;
const api = T
  ? { invoke: (cmd, args) => T.core.invoke(cmd, args), listen: (ev, fn) => T.event.listen(ev, (e) => fn(e.payload)) }
  : mockBackend();

function mockBackend() {
  let cfg = {
    vietnamese: true, toggle_key: "Alt+Z", new_tone_style: true, w_standalone: true, spell_check: true, auto_restore: true, cap_sentence: true, cap_newline: true, fix_autocomplete: true, game_chat_enter: true, unhook_in_game: false,
    auto_off_fullscreen: true, pass_held_keys: true, close_to_tray: true, auto_update: true,
    remember_per_app: false, restore_key: "", off_non_us_layout: true, macro_when_off: false, sound: false, mode_hint: true, show_on_start: false, theme: "system",
    auto_correct: true, suggest: true, suggest_tab: false, suggest_digits: true, suggest_learn: true, suggest_key: "", suggest_en: true, keep_words: [],
    games: ["valorant.exe", "cs2.exe", "minecraft.exe"], macros: { dc: "được", ko: "không", vn: "Việt Nam" },
  };
  const status = { vietnamese: true, active: true, reason: "", app: "chrome.exe", last_app: "chrome.exe", hotkey: "Alt+Z", suggest: true };
  let auto = false;
  const subs = [];
  const emit = () => subs.forEach((f) => f({ ...status }));
  const h = {
    get_config: () => structuredClone(cfg),
    save_config: ({ cfg: c }) => { cfg = structuredClone(c); status.hotkey = c.toggle_key; emit(); return structuredClone(cfg); },
    reset_config: () => structuredClone(cfg),
    get_status: () => ({ ...status }),
    set_vietnamese: ({ on }) => { status.vietnamese = on; status.active = on; emit(); return { ...status }; },
    check_hotkey: ({ text }) => text,
    list_apps: () => [{ exe: "chrome.exe", title: "Google Chrome" }, { exe: "Discord.exe", title: "Discord" }, { exe: "steam.exe", title: "Steam" }],
    get_autostart: () => auto,
    set_autostart: ({ on }) => (auto = on),
    is_elevated: () => false,
    set_run_as_admin: ({ on }) => { cfg.run_as_admin = on; return structuredClone(cfg); },
    relaunch_as_admin: () => null,
    clear_app_modes: () => null,
    clear_habits: () => null,
    typo_profile: () => [["n → m", 5], ["thiếu h", 3], ["hn → nh", 2]],
    typo_keys: () => [["i", 12], ["l", 7], ["p", 6], ["o", 4], ["h", 3], ["n", 3], ["g", 2]],
    open_config_folder: () => null,
    config_path: () => "%APPDATA%\\mingkey\\config.toml",
    app_version: () => "0.1.0",
    check_update: () => new Promise((r) => setTimeout(() => r({ version: "0.2.0", current: "0.1.0", notes: "Sửa lỗi gõ uw, giao diện mới" }), 500)),
    install_update: async () => {
      for (let d = 0; d <= 4; d++) {
        await new Promise((r) => setTimeout(r, 250));
        events["update-progress"]?.({ state: "downloading", downloaded: d * 550000, total: 2200000 });
      }
      events["update-progress"]?.({ state: "installing" });
    },
  };
  const events = {};
  return {
    invoke: async (cmd, args = {}) => h[cmd](args),
    listen: async (ev, fn) => (ev === "status" ? subs.push(fn) : (events[ev] = fn)),
  };
}

// ---------- Tiện ích ----------
let cfg = null;
let status = null;

let toastTimer;
function toast(msg, err = false) {
  const t = $("#toast");
  t.textContent = msg;
  t.classList.toggle("err", err);
  t.classList.add("on");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => t.classList.remove("on"), 1800);
}

async function save(patch, msg) {
  const prev = cfg;
  cfg = { ...cfg, ...patch };
  render();
  try {
    cfg = await api.invoke("save_config", { cfg });
    render();
    if (msg) toast(msg);
  } catch (e) {
    cfg = prev;
    render();
    toast(String(e), true);
  }
}

const kbdHtml = (hk) => hk.split("+").map((k) => `<kbd>${esc(k)}</kbd>`).join(" + ");
const has = (list, exe) => list.some((g) => g.toLowerCase() === exe.toLowerCase());

// ---------- Tab ----------
$("#tabs").addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (!b) return;
  $$("#tabs button").forEach((x) => x.classList.toggle("on", x === b));
  $$(".page").forEach((p) => p.classList.toggle("on", p.id === "page-" + b.dataset.page));
});

// ---------- Trạng thái ----------
function renderStatus(s) {
  status = s;
  // Phím bật/tắt gợi ý đổi cấu hình từ bên ngoài cửa sổ: cập nhật công tắc cho khớp.
  if (cfg && typeof s.suggest === "boolean" && cfg.suggest !== s.suggest) {
    cfg = { ...cfg, suggest: s.suggest };
    $$('[data-cfg="suggest"]').forEach((el) => (el.checked = s.suggest));
  }
  const paused = s.vietnamese && !s.active;
  $$("#seg button").forEach((b) => b.classList.toggle("on", (b.dataset.v === "1") === s.vietnamese));
  $("#seg").classList.toggle("paused", paused);
  $("#state").className = "state " + (s.active ? "on" : paused ? "paused" : "");
  $("#stateText").textContent = s.active
    ? (s.reason ? "Đang gõ tiếng Việt trong khung chat game" : "Đang gõ tiếng Việt" + (s.app ? ` · ${s.app}` : ""))
    : paused
      ? (s.reason === "game" ? `Tạm tắt: ${s.app} là game (Enter để chat có dấu)`
        : s.reason === "layout" ? "Tạm tắt: bàn phím đang không phải tiếng Anh"
        : "Tạm tắt: đang toàn màn hình (Enter để chat có dấu)")
      : "Đang gõ tiếng Anh";
  $("#stateKey").innerHTML = s.hotkey ? kbdHtml(s.hotkey) : "";
  renderLastApp();
}

async function setVietnamese(on) {
  renderStatus(await api.invoke("set_vietnamese", { on }));
}
$("#seg").addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (b) setVietnamese(b.dataset.v === "1");
});

// ---------- Cấu hình ----------
function render() {
  $$("[data-cfg]").forEach((el) => (el.checked = !!cfg[el.dataset.cfg]));
  $("#toneDemo").textContent = cfg.new_tone_style ? "hoà, thuỷ, khoẻ" : "hòa, thủy, khỏe";
  document.documentElement.dataset.theme = cfg.theme || "system";
  $("#theme").value = cfg.theme || "system";
  if (!recording) renderHotkey();
  renderGames();
  renderMacros();
  renderKeepWords();
}
document.addEventListener("change", (e) => {
  const el = e.target.closest("[data-cfg]");
  if (el) save({ [el.dataset.cfg]: el.checked });
});

// ---------- Phím chuyển / phím phục hồi từ ----------
// Hai ô ghi phím dùng chung một bộ ghi; `recording.target` cho biết đang ghi ô nào.
const HK = {
  toggle: { key: "toggle_key", row: "#hkRow", show: "#hkShow", rec: "#hkRecord", chips: "#presets", err: "#hkErr", label: "Phím chuyển",
    presets: ["Alt+Z", "Ctrl+Shift", "Ctrl+Space", "Ctrl+`", "F9"] },
  restore: { key: "restore_key", row: "#rkRow", show: "#rkShow", rec: "#rkRecord", chips: "#rkPresets", err: "#rkErr", label: "Phím phục hồi từ",
    presets: ["Ctrl+Space", "Ctrl+Shift+Space", "Alt+X", "F8"], clear: "#rkClear" },
  suggest: { key: "suggest_key", row: "#skRow", show: "#skShow", rec: "#skRecord", chips: "#skPresets", err: "#skErr", label: "Phím bật/tắt gợi ý",
    presets: ["Ctrl+Alt+S", "Alt+S", "Ctrl+`", "F10"], clear: "#skClear" },
};
let recording = null;
let resumeVi = false;

function renderHotkey(live) {
  for (const [id, h] of Object.entries(HK)) {
    const rec = recording?.target === id;
    const val = cfg[h.key];
    $(h.row).classList.toggle("rec", rec);
    $(h.show).innerHTML = rec
      ? live ? kbdHtml(live) + " …" : '<span class="val">Nhấn tổ hợp phím… (Esc để huỷ)</span>'
      : val ? kbdHtml(val) : '<span class="val">Đang tắt</span>';
    $(h.rec).textContent = rec ? "Huỷ" : "Đổi";
    $(h.chips).innerHTML = h.presets.map((p) => `<button class="chip mono ${p === val ? "on" : ""}" data-p="${esc(p)}">${esc(p)}</button>`).join("");
    if (h.clear) $(h.clear).hidden = !val || rec;
  }
}

async function useHotkey(target, text) {
  const h = HK[target];
  const err = $(h.err);
  err.hidden = true;
  try {
    const norm = text ? await api.invoke("check_hotkey", { text }) : "";
    const prev = cfg;
    cfg = { ...cfg, [h.key]: norm };
    try {
      cfg = await api.invoke("save_config", { cfg });
    } catch (e) {
      cfg = prev;
      throw e;
    }
    render();
    toast(norm ? `${h.label}: ${norm}` : `Đã tắt ${h.label.toLowerCase()}`);
  } catch (e) {
    render();
    err.textContent = String(e);
    err.hidden = false;
  }
}
for (const [id, h] of Object.entries(HK)) {
  $(h.chips).addEventListener("click", (e) => {
    const b = e.target.closest("[data-p]");
    if (b) useHotkey(id, b.dataset.p);
  });
  $(h.rec).addEventListener("click", () => (recording ? stopRec() : startRec(id)));
  if (h.clear) $(h.clear).addEventListener("click", () => useHotkey(id, ""));
}

const MODS = [["Control", "Ctrl"], ["Alt", "Alt"], ["Shift", "Shift"], ["Meta", "Win"]];
const modNames = (set) => MODS.filter(([k]) => set.has(k)).map(([, n]) => n);
function keyName(e) {
  const c = e.code;
  if (/^Key[A-Z]$/.test(c)) return c.slice(3);
  if (/^Digit\d$/.test(c)) return c.slice(5);
  if (/^F([1-9]|1\d|2[0-4])$/.test(c)) return c;
  return { Space: "Space", Backquote: "`", CapsLock: "CapsLock" }[c] ?? null;
}

async function startRec(target) {
  // Tạm tắt tiếng Việt để phím bấm khi ghi không bị thêm dấu.
  resumeVi = !!status?.vietnamese;
  if (resumeVi) await setVietnamese(false);
  recording = { target, down: new Set(), peak: new Set() };
  $(HK[target].err).hidden = true;
  renderHotkey();
}
async function stopRec(result) {
  const target = recording.target;
  recording = null;
  if (result) await useHotkey(target, result);
  renderHotkey();
  if (resumeVi) await setVietnamese(true);
}

window.addEventListener("keydown", (e) => {
  if (!recording) return;
  e.preventDefault();
  e.stopPropagation();
  if (e.key === "Escape" && !recording.down.size) return stopRec();
  if (MODS.some(([k]) => k === e.key)) {
    recording.down.add(e.key);
    recording.peak.add(e.key);
    return renderHotkey(modNames(recording.down).join("+"));
  }
  const name = keyName(e);
  if (!name) {
    const err = $(HK[recording.target].err);
    err.textContent = `Phím “${e.key}” chưa hỗ trợ.`;
    err.hidden = false;
    return;
  }
  const held = new Set([e.ctrlKey && "Control", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Meta"].filter(Boolean));
  stopRec([...modNames(held), name].join("+"));
}, true);
window.addEventListener("keyup", (e) => {
  if (!recording || !MODS.some(([k]) => k === e.key)) return;
  e.preventDefault();
  if (recording.peak.size >= 2) return stopRec(modNames(recording.peak).join("+"));
  recording.down.delete(e.key);
  if (!recording.down.size) recording.peak.clear();
  renderHotkey(modNames(recording.down).join("+"));
}, true);

// ---------- Game ----------
function renderGames() {
  $("#gameTitle").textContent = `Luôn tắt trong các ứng dụng (${cfg.games.length})`;
  $("#gameList").innerHTML = cfg.games
    .map((g) => `<div class="row"><div class="t mono">${esc(g)}</div><button class="x" data-rm="${esc(g)}" title="Bỏ">×</button></div>`)
    .join("");
  renderLastApp();
}
function renderLastApp() {
  if (!cfg || !status) return;
  const last = status.last_app;
  $("#lastRow").hidden = !last || has(cfg.games, last);
  $("#lastApp").textContent = last || "";
}
function addGame(name) {
  let exe = name.trim();
  if (!exe) return;
  if (!/\.exe$/i.test(exe)) exe += ".exe";
  if (has(cfg.games, exe)) return toast(`${exe} đã có`);
  $("#gameInput").value = "";
  save({ games: [...cfg.games, exe] }, `Đã thêm ${exe}`).then(() => { if ($("#appList").innerHTML) loadApps(); });
}
$("#gameAdd").addEventListener("click", () => addGame($("#gameInput").value));
$("#gameInput").addEventListener("keydown", (e) => e.key === "Enter" && addGame(e.target.value));
$("#lastAdd").addEventListener("click", () => addGame($("#lastApp").textContent));
$("#gameList").addEventListener("click", (e) => {
  const b = e.target.closest("[data-rm]");
  if (b) save({ games: cfg.games.filter((g) => g !== b.dataset.rm) });
});

async function loadApps() {
  const apps = await api.invoke("list_apps");
  $("#appsLoad").textContent = "Làm mới";
  $("#appList").innerHTML = apps.length
    ? apps.map((a) => `<div class="row"><div class="t mono">${esc(a.exe)}<small>${esc(a.title)}</small></div>${
        has(cfg.games, a.exe) ? '<span class="val">Đã có</span>' : `<button class="btn" data-add="${esc(a.exe)}">Thêm</button>`}</div>`).join("")
    : '<div class="empty">Không có cửa sổ nào.</div>';
}
$("#appsLoad").addEventListener("click", loadApps);
$("#appList").addEventListener("click", (e) => {
  const b = e.target.closest("[data-add]");
  if (b) addGame(b.dataset.add);
});

// ---------- Gõ tắt ----------
function renderMacros() {
  const rows = Object.entries(cfg.macros);
  $("#mList").innerHTML = rows.length
    ? rows.map(([k, v]) => `<div class="row"><span class="mono" style="width:90px;flex:none">${esc(k)}</span><div class="t">${esc(v)}</div><button class="x" data-del="${esc(k)}" title="Xoá">×</button></div>`).join("")
    : '<div class="empty">Chưa có cụm gõ tắt nào.</div>';
}
function addMacro() {
  const key = $("#mKey").value.trim().toLowerCase();
  const text = $("#mText").value.trim();
  const err = $("#mErr");
  err.hidden = true;
  const fail = (m) => { err.textContent = m; err.hidden = false; };
  if (!/^[a-z]+$/.test(key)) return fail("Khoá chỉ gồm chữ a–z, không dấu, không khoảng trắng.");
  if (!text) return fail("Chưa có nội dung.");
  save({ macros: { ...cfg.macros, [key]: text } }, `${key} → ${text}`);
  $("#mKey").value = $("#mText").value = "";
  $("#mKey").focus();
}
$("#mAdd").addEventListener("click", addMacro);
$("#mKey").addEventListener("keydown", (e) => e.key === "Enter" && $("#mText").focus());
$("#mText").addEventListener("keydown", (e) => e.key === "Enter" && addMacro());
$("#mList").addEventListener("click", (e) => {
  const b = e.target.closest("[data-del]");
  if (!b) return;
  const m = { ...cfg.macros };
  delete m[b.dataset.del];
  save({ macros: m });
});

// Nhập / xuất gõ tắt theo định dạng của UniKey: mỗi dòng "khoá:nội dung", dòng bắt đầu bằng ; là ghi chú.
$("#mImport").addEventListener("click", () => $("#mFile").click());
$("#mFile").addEventListener("change", async (e) => {
  const file = e.target.files[0];
  e.target.value = "";
  if (!file) return;
  const text = (await file.text()).replace(/^﻿/, "");
  const add = {};
  let skipped = 0;
  for (const line of text.split(/\r?\n/)) {
    if (!line.trim() || line.startsWith(";")) continue;
    const i = line.indexOf(":");
    const key = line.slice(0, i).trim().toLowerCase();
    const val = line.slice(i + 1).trim();
    if (i > 0 && /^[a-z]+$/.test(key) && val) add[key] = val;
    else skipped++;
  }
  const n = Object.keys(add).length;
  if (!n) return toast("Không đọc được cụm gõ tắt nào trong file", true);
  await save({ macros: { ...cfg.macros, ...add } }, `Đã nhập ${n} cụm gõ tắt` + (skipped ? `, bỏ qua ${skipped} dòng (khoá phải là chữ a–z)` : ""));
});
$("#mExport").addEventListener("click", () => {
  const body = ";DO NOT DELETE THIS LINE*** version=1 ***\r\n" +
    Object.entries(cfg.macros).map(([k, v]) => `${k}:${v}`).join("\r\n") + "\r\n";
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob(["﻿" + body], { type: "text/plain;charset=utf-8" }));
  a.download = "mingkey-go-tat.txt";
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  toast("Đã xuất vào thư mục Tải về");
});

// ---------- Từ giữ nguyên ----------
function renderKeepWords() {
  const words = cfg.keep_words || [];
  $("#kwTitle").textContent = `Từ giữ nguyên (${words.length})`;
  $("#kwList").innerHTML = words.length
    ? words.map((w) => `<div class="row"><div class="t mono">${esc(w)}</div><button class="x" data-kw="${esc(w)}" title="Bỏ">×</button></div>`).join("")
    : '<div class="empty">Chưa có từ nào.</div>';
}
function addKeepWord() {
  const words = $("#kwInput").value.toLowerCase().split(/[\s,]+/).filter(Boolean);
  const err = $("#kwErr");
  err.hidden = true;
  const bad = words.find((w) => !/^[a-z]+$/.test(w));
  if (bad) {
    err.textContent = `“${bad}”: chỉ gồm chữ a–z, không dấu.`;
    err.hidden = false;
    return;
  }
  const add = words.filter((w) => !(cfg.keep_words || []).includes(w));
  if (!add.length) return;
  $("#kwInput").value = "";
  save({ keep_words: [...(cfg.keep_words || []), ...add] }, `Đã thêm ${add.join(", ")}`);
}
$("#kwAdd").addEventListener("click", addKeepWord);
$("#kwInput").addEventListener("keydown", (e) => e.key === "Enter" && addKeepWord());
$("#kwList").addEventListener("click", (e) => {
  const b = e.target.closest("[data-kw]");
  if (b) save({ keep_words: cfg.keep_words.filter((w) => w !== b.dataset.kw) });
});

// ---------- Khác ----------
$("#autostart").addEventListener("change", async (e) => {
  try {
    e.target.checked = await api.invoke("set_autostart", { on: e.target.checked });
  } catch (err) {
    e.target.checked = !e.target.checked;
    toast(String(err), true);
  }
});
$("#runAdmin").addEventListener("change", async (e) => {
  try {
    cfg = await api.invoke("set_run_as_admin", { on: e.target.checked });
    $("#autostart").checked = await api.invoke("get_autostart");
  } catch (err) {
    e.target.checked = !e.target.checked;
    toast(String(err), true);
  }
});
$("#relaunchAdmin").addEventListener("click", async () => {
  try {
    await api.invoke("relaunch_as_admin");
  } catch (err) {
    toast(String(err), true);
  }
});
async function renderAdmin() {
  const elevated = await api.invoke("is_elevated");
  $("#runAdmin").checked = !!cfg.run_as_admin;
  $("#adminText").textContent = elevated ? "Đang chạy bằng quyền admin" : "Đang chạy bằng quyền thường";
  $("#relaunchAdmin").hidden = elevated;
}
$("#theme").addEventListener("change", (e) => save({ theme: e.target.value }));
$("#clearModes").addEventListener("click", async () => {
  await api.invoke("clear_app_modes");
  toast("Đã quên chế độ của mọi ứng dụng");
});
// Bản đồ lỗi phím: tô màu theo số lỗi đã học (nhiều nhất = đỏ đậm).
async function renderKeymap() {
  const counts = Object.fromEntries(await api.invoke("typo_keys"));
  const max = Math.max(0, ...Object.values(counts));
  const box = $("#keymap");
  box.replaceChildren();
  ["qwertyuiop", "asdfghjkl", "zxcvbnm"].forEach((row, r) => {
    const line = document.createElement("div");
    line.style.paddingLeft = `${r * 17}px`;
    for (const k of row) {
      const key = document.createElement("span");
      const n = counts[k] || 0;
      key.textContent = k;
      key.title = n ? `${k}: sai ${n} lần` : `${k}: chưa sai lần nào`;
      if (n) {
        // Ít lỗi: cam nhạt; nhiều nhất: đỏ.
        const t = n / max;
        key.classList.add("hot");
        key.style.background = `hsl(${Math.round(35 - 30 * t)} 90% ${Math.round(62 - 14 * t)}%)`;
      }
      line.append(key);
    }
    box.append(line);
  });
}
// Lỗi gõ đã học: "n → m ×5 · thiếu h ×3".
async function renderTypos() {
  const list = await api.invoke("typo_profile");
  $("#typoList").textContent = list.length
    ? list.map(([e, n]) => `${e} ×${n}`).join(" · ")
    : "Chưa có. MingKey học khi bạn xoá rồi gõ lại cho đúng";
  renderKeymap();
}
$("#typoRefresh").addEventListener("click", renderTypos);
$("#clearHabits").addEventListener("click", async () => {
  if (!confirm("Xoá các từ và lỗi gõ MingKey đã học từ cách bạn gõ?")) return;
  await api.invoke("clear_habits");
  renderTypos();
  toast("Đã xoá dữ liệu đã học");
});
renderTypos();
$("#openFolder").addEventListener("click", () => api.invoke("open_config_folder"));
$("#resetAll").addEventListener("click", async () => {
  if (!confirm("Đưa mọi cài đặt về mặc định?")) return;
  cfg = await api.invoke("reset_config");
  render();
  toast("Đã khôi phục mặc định");
});

// ---------- Cập nhật ----------
let pendingUpdate = null;

function showUpdate(info) {
  pendingUpdate = info;
  const has = !!info;
  $("#updRow").hidden = !has;
  $("#updBanner").hidden = !has;
  if (!has) return;
  $("#newVer").textContent = info.version;
  $("#updNotes").textContent = info.notes || "";
  $("#updText").textContent = `Có bản ${info.version}`;
  if (!$("#updInstall").disabled) $("#updBanner").innerHTML = `Có bản mới MingKey ${esc(info.version)} <b>Cập nhật ngay</b>`;
}

async function checkUpdate() {
  const btn = $("#updCheck");
  btn.disabled = true;
  btn.textContent = "Đang kiểm tra…";
  $("#updText").textContent = "Đang kiểm tra…";
  try {
    const info = await api.invoke("check_update");
    showUpdate(info);
    if (!info) $("#updText").textContent = "Đang dùng bản mới nhất";
  } catch (e) {
    $("#updText").textContent = String(e);
  } finally {
    btn.disabled = false;
    btn.textContent = "Kiểm tra";
  }
}

// Nút "Cập nhật ngay" và dải báo bản mới phía trên luôn cùng một trạng thái.
function setUpdating(text) {
  const busy = text != null;
  $("#updInstall").disabled = busy;
  $("#updBanner").disabled = busy;
  $("#updProgRow").hidden = !busy;
  if (busy) {
    $("#updProgText").textContent = text;
    $("#updBanner").textContent = text;
  } else if (pendingUpdate) {
    $("#updBanner").innerHTML = `Có bản mới MingKey ${esc(pendingUpdate.version)} <b>Cập nhật ngay</b>`;
  }
}

async function installUpdate() {
  if ($("#updInstall").disabled) return;
  setUpdating("Đang tải bản mới…");
  try {
    await api.invoke("install_update");
  } catch (e) {
    setUpdating(null);
    toast(String(e), true);
  }
}

// Tiến trình cập nhật (bấm nút, bấm dải phía trên, hay tự cập nhật): hiện ở cả hai chỗ.
function onProgress(p) {
  $("#updBanner").hidden = false;
  const bar = $("#updBar");
  if (p.state === "downloading") {
    const mb = (n) => (n / 1048576).toFixed(1);
    bar.parentElement.classList.toggle("indeterminate", !p.total);
    bar.style.width = p.total ? `${Math.min(100, (p.downloaded / p.total) * 100)}%` : "";
    setUpdating(p.total ? `Đang tải bản mới… ${Math.round((p.downloaded / p.total) * 100)}% (${mb(p.total)} MB)` : `Đang tải bản mới… ${mb(p.downloaded)} MB`);
  } else if (p.state === "installing") {
    bar.parentElement.classList.add("indeterminate");
    setUpdating("Đang cài, MingKey sẽ tự mở lại…");
  }
}

$("#updCheck").addEventListener("click", checkUpdate);
$("#updInstall").addEventListener("click", installUpdate);
// Bấm dải báo bản mới phía trên: cập nhật luôn (như nút "Cập nhật ngay").
$("#updBanner").addEventListener("click", installUpdate);

// ---------- Khởi động ----------
(async () => {
  cfg = await api.invoke("get_config");
  render();
  renderStatus(await api.invoke("get_status"));
  await api.listen("status", renderStatus);
  $("#autostart").checked = await api.invoke("get_autostart");
  await renderAdmin();
  $("#cfgPath").textContent = await api.invoke("config_path");
  $("#curVer").textContent = await api.invoke("app_version");
  await api.listen("update-available", showUpdate);
  await api.listen("update-progress", onProgress);
})();
