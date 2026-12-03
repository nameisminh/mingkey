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
    vietnamese: true, toggle_key: "Alt+Z", new_tone_style: true, w_standalone: true,
    auto_off_fullscreen: true, pass_held_keys: true, close_to_tray: true,
    games: ["valorant.exe", "cs2.exe", "minecraft.exe"], macros: { dc: "được", ko: "không", vn: "Việt Nam" },
  };
  const status = { vietnamese: true, active: true, reason: "", app: "chrome.exe", last_app: "chrome.exe", hotkey: "Alt+Z" };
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
    open_config_folder: () => null,
    config_path: () => "%APPDATA%\\mingkey\\config.toml",
  };
  return { invoke: async (cmd, args = {}) => h[cmd](args), listen: async (_e, fn) => subs.push(fn) };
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
  const paused = s.vietnamese && !s.active;
  $$("#seg button").forEach((b) => b.classList.toggle("on", (b.dataset.v === "1") === s.vietnamese));
  $("#seg").classList.toggle("paused", paused);
  $("#state").className = "state " + (s.active ? "on" : paused ? "paused" : "");
  $("#stateText").textContent = s.active
    ? "Đang gõ tiếng Việt" + (s.app ? ` · ${s.app}` : "")
    : paused
      ? (s.reason === "game" ? `Tạm tắt: ${s.app} là game` : "Tạm tắt: đang toàn màn hình")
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
  if (!recording) renderHotkey();
  renderGames();
  renderMacros();
}
document.addEventListener("change", (e) => {
  const el = e.target.closest("[data-cfg]");
  if (el) save({ [el.dataset.cfg]: el.checked });
});

// ---------- Phím chuyển ----------
const PRESETS = ["Alt+Z", "Ctrl+Shift", "Ctrl+Space", "Ctrl+`", "F9"];
let recording = null;
let resumeVi = false;

function renderHotkey(live) {
  const row = $("#hkRow");
  row.classList.toggle("rec", !!recording);
  $("#hkShow").innerHTML = recording
    ? live ? kbdHtml(live) + " …" : '<span class="val">Nhấn tổ hợp phím… (Esc để huỷ)</span>'
    : kbdHtml(cfg.toggle_key);
  $("#hkRecord").textContent = recording ? "Huỷ" : "Đổi";
  $("#presets").innerHTML = PRESETS.map((p) => `<button class="chip mono ${p === cfg.toggle_key ? "on" : ""}" data-p="${esc(p)}">${esc(p)}</button>`).join("");
}

async function useHotkey(text) {
  const err = $("#hkErr");
  err.hidden = true;
  try {
    const norm = await api.invoke("check_hotkey", { text });
    await save({ toggle_key: norm }, `Phím chuyển: ${norm}`);
  } catch (e) {
    err.textContent = String(e);
    err.hidden = false;
  }
}
$("#presets").addEventListener("click", (e) => {
  const b = e.target.closest("[data-p]");
  if (b) useHotkey(b.dataset.p);
});

const MODS = [["Control", "Ctrl"], ["Alt", "Alt"], ["Shift", "Shift"], ["Meta", "Win"]];
const modNames = (set) => MODS.filter(([k]) => set.has(k)).map(([, n]) => n);
function keyName(e) {
  const c = e.code;
  if (/^Key[A-Z]$/.test(c)) return c.slice(3);
  if (/^Digit\d$/.test(c)) return c.slice(5);
  if (/^F([1-9]|1\d|2[0-4])$/.test(c)) return c;
  return { Space: "Space", Backquote: "`", CapsLock: "CapsLock" }[c] ?? null;
}

async function startRec() {
  // Tạm tắt tiếng Việt để phím bấm khi ghi không bị thêm dấu.
  resumeVi = !!status?.vietnamese;
  if (resumeVi) await setVietnamese(false);
  recording = { down: new Set(), peak: new Set() };
  $("#hkErr").hidden = true;
  renderHotkey();
}
async function stopRec(result) {
  recording = null;
  if (result) await useHotkey(result);
  renderHotkey();
  if (resumeVi) await setVietnamese(true);
}
$("#hkRecord").addEventListener("click", () => (recording ? stopRec() : startRec()));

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
    $("#hkErr").textContent = `Phím “${e.key}” chưa hỗ trợ.`;
    $("#hkErr").hidden = false;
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

// ---------- Khác ----------
$("#autostart").addEventListener("change", async (e) => {
  try {
    e.target.checked = await api.invoke("set_autostart", { on: e.target.checked });
  } catch (err) {
    e.target.checked = !e.target.checked;
    toast(String(err), true);
  }
});
$("#openFolder").addEventListener("click", () => api.invoke("open_config_folder"));
$("#resetAll").addEventListener("click", async () => {
  if (!confirm("Đưa mọi cài đặt về mặc định?")) return;
  cfg = await api.invoke("reset_config");
  render();
  toast("Đã khôi phục mặc định");
});

// ---------- Khởi động ----------
(async () => {
  cfg = await api.invoke("get_config");
  render();
  renderStatus(await api.invoke("get_status"));
  await api.listen("status", renderStatus);
  $("#autostart").checked = await api.invoke("get_autostart");
  $("#cfgPath").textContent = await api.invoke("config_path");
})();
