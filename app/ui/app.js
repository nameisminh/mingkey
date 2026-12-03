// MingKey UI. Chạy trong Tauri thì gọi lõi Rust; mở bằng trình duyệt thường thì
// dùng backend giả để xem trước giao diện.
"use strict";

const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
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
    games: ["valorant.exe", "cs2.exe", "leagueoflegends.exe", "minecraft.exe"],
    macros: { dc: "được", ko: "không", vn: "Việt Nam" },
  };
  let status = { vietnamese: true, active: true, reason: "", app: "chrome.exe", last_app: "chrome.exe", hotkey: "Alt+Z" };
  let auto = false;
  const subs = [];
  const emit = () => subs.forEach((f) => f({ ...status }));
  const handlers = {
    get_config: () => structuredClone(cfg),
    save_config: ({ cfg: c }) => { cfg = structuredClone(c); status.hotkey = c.toggle_key; emit(); return structuredClone(cfg); },
    reset_config: () => handlers.save_config({ cfg: mockBackend.defaults ?? cfg }),
    get_status: () => ({ ...status }),
    set_vietnamese: ({ on }) => { status.vietnamese = on; status.active = on && !status.reason; emit(); return { ...status }; },
    check_hotkey: ({ text }) => {
      const parts = text.split("+").map((p) => p.trim()).filter(Boolean);
      if (!parts.length) throw "Chưa có phím";
      return parts.map((p) => (p.length === 1 ? p.toUpperCase() : p[0].toUpperCase() + p.slice(1).toLowerCase())).join("+");
    },
    list_apps: () => [
      { exe: "chrome.exe", title: "ming-dev.id.vn - Google Chrome" },
      { exe: "Code.exe", title: "mingkey - Visual Studio Code" },
      { exe: "Discord.exe", title: "Discord" },
      { exe: "steam.exe", title: "Steam" },
    ],
    get_autostart: () => auto,
    set_autostart: ({ on }) => (auto = on),
    convert_text: ({ text }) => text,
    open_config_folder: () => null,
    config_path: () => "C:\\Users\\ban\\AppData\\Roaming\\mingkey\\config.toml",
  };
  return {
    invoke: async (cmd, args = {}) => handlers[cmd](args),
    listen: async (_ev, fn) => subs.push(fn),
  };
}

// ---------- Trạng thái ----------
let cfg = null;
let status = null;

const toastEl = $("#toast");
let toastTimer;
function toast(msg, err = false) {
  $("span", toastEl).textContent = msg;
  toastEl.classList.toggle("err", err);
  toastEl.classList.add("on");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => toastEl.classList.remove("on"), 2200);
}

let saveTimer;
async function save(patch, { quiet = false, delay = 0 } = {}) {
  const prev = structuredClone(cfg);
  cfg = { ...cfg, ...patch };
  renderConfig();
  clearTimeout(saveTimer);
  saveTimer = setTimeout(async () => {
    try {
      cfg = await api.invoke("save_config", { cfg });
      renderConfig();
      if (!quiet) toast("Đã lưu, áp dụng ngay");
    } catch (e) {
      cfg = prev;
      renderConfig();
      toast(String(e), true);
    }
  }, delay);
}

// ---------- Giao diện chung: trang, theme, màu nhấn ----------
const root = document.documentElement;
const pages = $$("#tabs button").map((b) => b.dataset.page);

function go(page) {
  $$("#tabs button").forEach((b) => b.classList.toggle("on", b.dataset.page === page));
  $$(".page").forEach((p) => p.classList.toggle("on", p.id === "page-" + page));
  $("#main").scrollTop = 0;
  if (page === "games") loadApps();
}
$("#tabs").addEventListener("click", (e) => { const b = e.target.closest("button"); if (b) go(b.dataset.page); });
document.addEventListener("click", (e) => { const g = e.target.closest("[data-goto]"); if (g) go(g.dataset.goto); });

const ACCENTS = [["reu", "#8bf0a8"], ["lam", "#8ec5ff"], ["tim", "#b9a4ff"], ["hong", "#ff9ec4"], ["amber", "#ffc477"], ["mono", "#e8e8e8"]];
function setAccent(a) {
  root.dataset.accent = a;
  localStorage.setItem("accent", a);
  $$(".dot").forEach((d) => d.classList.toggle("on", d.dataset.a === a));
}
$("#accentDots").innerHTML = ACCENTS.map(([a, c]) => `<button class="dot" data-a="${a}" style="background:${c}" title="${a}"></button>`).join("");
$("#accentDots").addEventListener("click", (e) => { const d = e.target.closest(".dot"); if (d) setAccent(d.dataset.a); });

function setTheme(t) {
  root.dataset.theme = t;
  localStorage.setItem("theme", t);
  $("#themeBtn use").setAttribute("href", t === "light" ? "#i-sun" : "#i-moon");
}
$("#themeBtn").addEventListener("click", () => setTheme(root.dataset.theme === "light" ? "dark" : "light"));
$("#motionBtn").addEventListener("click", () => {
  const off = root.dataset.motion !== "off";
  root.dataset.motion = off ? "off" : "on";
  localStorage.setItem("motion", root.dataset.motion);
  toast(off ? "Đã tắt hiệu ứng chuyển động" : "Đã bật hiệu ứng chuyển động");
});
setTheme(localStorage.getItem("theme") || "dark");
setAccent(localStorage.getItem("accent") || "reu");
root.dataset.motion = localStorage.getItem("motion") || "on";

const typing = (el) => el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA");
document.addEventListener("keydown", (e) => {
  if (recording || typing(document.activeElement) || e.ctrlKey || e.altKey || e.metaKey) return;
  if (e.key === "t" || e.key === "T") setTheme(root.dataset.theme === "light" ? "dark" : "light");
  const n = Number(e.key);
  if (n >= 1 && n <= pages.length) go(pages[n - 1]);
});

// ---------- Trạng thái bật/tắt ----------
function keycapsHtml(hk) {
  return hk.split("+").map((k) => `<b>${esc(k)}</b>`).join("");
}

function renderStatus(s) {
  status = s;
  const paused = s.vietnamese && !s.active;
  const big = $("#bigMode");
  big.textContent = s.active ? "Tiếng Việt" : paused ? "Tạm nghỉ" : "English";
  big.classList.toggle("off", !s.active);
  $("#bigToggle span").textContent = s.vietnamese ? "Chuyển sang English" : "Chuyển sang Tiếng Việt";

  const reason = s.reason === "game" ? `${s.app} là game` : s.reason === "fullscreen" ? "đang toàn màn hình" : "";
  $("#statusText").textContent = s.active ? "Tiếng Việt" : paused ? "Tạm nghỉ · " + reason : "English";
  $("#statusPill").className = "status-pill " + (s.active ? "on" : paused ? "paused" : "");
  $("#metaApp").textContent = "app: " + (s.app || "—") + (paused ? " · " + reason : "");
  $("#metaKey").innerHTML = keycapsHtml(s.hotkey || "");

  $$("#langToggle span").forEach((x) => x.classList.toggle("on", (x.dataset.v === "1") === s.vietnamese));
  $("#langToggle").classList.toggle("paused", paused);

  const last = s.last_app;
  const show = last && cfg && !cfg.games.some((g) => g.toLowerCase() === last.toLowerCase());
  $("#lastAppRow").hidden = !show;
  if (show) $("#lastApp").textContent = last;
}

async function setVietnamese(on) {
  renderStatus(await api.invoke("set_vietnamese", { on }));
}
$("#bigToggle").addEventListener("click", () => setVietnamese(!status.vietnamese));
$("#langToggle").addEventListener("click", () => setVietnamese(!status.vietnamese));

function dayMeter() {
  const d = new Date();
  const pct = Math.round(((d.getHours() * 60 + d.getMinutes()) / 1440) * 100);
  $("#meter").style.width = pct + "%";
  $("#meter").parentElement.title = `Hôm nay đã trôi qua ${pct}%`;
}
dayMeter();
setInterval(dayMeter, 60_000);

const words = ["Tiếng Việt", "Telex", "Gõ tắt", "Chơi game", "Rust", "Không còn W thành ư", "MingKey"];
$("#marquee").innerHTML = [...words, ...words].map((w) => `<span>${esc(w)}</span><span>/</span>`).join("");

// ---------- Cấu hình: công tắc ----------
function renderConfig() {
  $$("[data-cfg]").forEach((el) => { el.checked = !!cfg[el.dataset.cfg]; });
  $("#toneDemo").textContent = cfg.new_tone_style ? "Kiểu mới: hoà · thuỷ · khoẻ" : "Kiểu cũ: hòa · thủy · khỏe";
  renderHotkey();
  renderGames();
  renderMacros();
  const n = Object.keys(cfg.macros).length;
  $("#macroSummary").textContent = n ? `${n} cụm · ` + Object.entries(cfg.macros).slice(0, 3).map(([k, v]) => `${k} → ${v}`).join(", ") : "Chưa có cụm nào";
  $("#gameSummary").textContent = `${cfg.games.length} game trong danh sách` + (cfg.auto_off_fullscreen ? " · tự tắt khi toàn màn hình" : "");
  if (status) renderStatus(status);
}
document.addEventListener("change", (e) => {
  const el = e.target.closest("[data-cfg]");
  if (el) save({ [el.dataset.cfg]: el.checked });
});

// ---------- Phím chuyển ----------
const PRESETS = ["Alt+Z", "Ctrl+Shift", "Ctrl+Space", "Ctrl+`", "Alt+`", "F9", "Shift+CapsLock"];
let recording = null;
let resumeVietnamese = false;

function renderHotkey(live) {
  const hk = live ?? cfg.toggle_key;
  const keys = hk ? hk.split("+") : [];
  let html = keys.map((k, i) => (i ? '<span class="plus">+</span>' : "") + `<span class="keycap">${esc(k)}</span>`).join("");
  if (recording) html += (keys.length ? '<span class="plus">+</span>' : "") + '<span class="keycap ghost">…</span>';
  $("#keycaps").innerHTML = html;
  $("#presets").innerHTML = PRESETS.map((p) => `<button class="chip pick mono ${p === cfg.toggle_key ? "on" : ""}" data-p="${esc(p)}">${esc(p)}</button>`).join("");
}

async function useHotkey(text) {
  $("#hotkeyErr").textContent = "";
  try {
    const norm = await api.invoke("check_hotkey", { text });
    await save({ toggle_key: norm }, { quiet: true });
    toast(`Phím chuyển mới: ${norm}`);
  } catch (e) {
    $("#hotkeyErr").textContent = String(e);
  }
}
$("#presets").addEventListener("click", (e) => { const b = e.target.closest("[data-p]"); if (b) useHotkey(b.dataset.p); });
$("#hotkeyApply").addEventListener("click", () => useHotkey($("#hotkeyInput").value));
$("#hotkeyInput").addEventListener("keydown", (e) => { if (e.key === "Enter") useHotkey(e.target.value); });

const MOD_ORDER = [["Control", "Ctrl"], ["Alt", "Alt"], ["Shift", "Shift"], ["Meta", "Win"]];
const modsOf = (set) => MOD_ORDER.filter(([k]) => set.has(k)).map(([, n]) => n);
function mainKeyName(e) {
  const c = e.code;
  if (/^Key[A-Z]$/.test(c)) return c.slice(3);
  if (/^Digit\d$/.test(c)) return c.slice(5);
  if (/^F([1-9]|1\d|2[0-4])$/.test(c)) return c;
  return { Space: "Space", Backquote: "`", CapsLock: "CapsLock" }[c] ?? null;
}

async function startRecording() {
  // Tạm tắt tiếng Việt để phím bấm không bị thêm dấu khi đang ghi.
  resumeVietnamese = status?.vietnamese;
  if (resumeVietnamese) await setVietnamese(false);
  recording = { down: new Set(), peak: new Set() };
  $("#keycapCard").classList.add("recording");
  $("#recordBtn span").textContent = "Đang nghe phím…";
  $("#cancelRecord").hidden = false;
  $("#hotkeyErr").textContent = "";
  renderHotkey("");
}
async function stopRecording(result) {
  recording = null;
  $("#keycapCard").classList.remove("recording");
  $("#recordBtn span").textContent = "Ghi phím mới";
  $("#cancelRecord").hidden = true;
  if (result) await useHotkey(result);
  else renderHotkey();
  if (resumeVietnamese) await setVietnamese(true);
}
$("#recordBtn").addEventListener("click", () => (recording ? stopRecording() : startRecording()));
$("#cancelRecord").addEventListener("click", () => stopRecording());

window.addEventListener("keydown", (e) => {
  if (!recording) return;
  e.preventDefault();
  e.stopPropagation();
  if (e.key === "Escape" && recording.down.size === 0) return stopRecording();
  if (MOD_ORDER.some(([k]) => k === e.key)) {
    recording.down.add(e.key);
    recording.peak.add(e.key);
    renderHotkey(modsOf(recording.down).join("+"));
    return;
  }
  const name = mainKeyName(e);
  if (!name) {
    $("#hotkeyErr").textContent = `Phím “${e.key}” chưa được hỗ trợ, thử phím khác.`;
    return;
  }
  const mods = modsOf(new Set([e.ctrlKey && "Control", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Meta"].filter(Boolean)));
  stopRecording([...mods, name].join("+"));
}, true);
window.addEventListener("keyup", (e) => {
  if (!recording) return;
  e.preventDefault();
  if (!MOD_ORDER.some(([k]) => k === e.key)) return;
  if (recording.peak.size >= 2) return stopRecording(modsOf(recording.peak).join("+"));
  recording.down.delete(e.key);
  if (recording.down.size === 0) recording.peak.clear();
  renderHotkey(modsOf(recording.down).join("+"));
}, true);

// ---------- Game ----------
function renderGames() {
  $("#gameCount").textContent = `${cfg.games.length} ứng dụng`;
  $("#gameChips").innerHTML = cfg.games.length
    ? cfg.games.map((g) => `<span class="chip mono">${esc(g)}<button data-rm="${esc(g)}" title="Bỏ">×</button></span>`).join("")
    : '<span class="muted" style="font-size:.86rem">Chưa có game nào.</span>';
}
function addGame(name) {
  let exe = name.trim();
  if (!exe) return;
  if (!/\.exe$/i.test(exe)) exe += ".exe";
  if (cfg.games.some((g) => g.toLowerCase() === exe.toLowerCase())) return toast(`${exe} đã có trong danh sách`);
  save({ games: [...cfg.games, exe] }, { quiet: true });
  toast(`Đã thêm ${exe}: MingKey sẽ tự tắt trong game này`);
  $("#gameInput").value = "";
  if ($("#page-games").classList.contains("on")) loadApps();
}
$("#gameChips").addEventListener("click", (e) => {
  const b = e.target.closest("[data-rm]");
  if (b) save({ games: cfg.games.filter((g) => g !== b.dataset.rm) });
});
$("#gameAdd").addEventListener("click", () => addGame($("#gameInput").value));
$("#gameInput").addEventListener("keydown", (e) => { if (e.key === "Enter") addGame(e.target.value); });
$("#lastAppAdd").addEventListener("click", () => addGame($("#lastApp").textContent));

async function loadApps() {
  const apps = await api.invoke("list_apps");
  const has = (exe) => cfg.games.some((g) => g.toLowerCase() === exe.toLowerCase());
  $("#appList").innerHTML = apps.length
    ? apps.map((a) => `
      <div class="app">
        <div class="t"><b>${esc(a.exe)}</b><small>${esc(a.title)}</small></div>
        ${has(a.exe) ? '<span class="chip">Đã có</span>' : `<button class="btn line sm" data-add="${esc(a.exe)}">Thêm</button>`}
      </div>`).join("")
    : '<div class="empty">Không thấy ứng dụng nào đang mở.</div>';
}
$("#appList").addEventListener("click", (e) => { const b = e.target.closest("[data-add]"); if (b) { addGame(b.dataset.add); setTimeout(loadApps, 100); } });
$("#appsRefresh").addEventListener("click", loadApps);

// ---------- Gõ tắt ----------
function renderMacros() {
  const q = $("#macroSearch").value.trim().toLowerCase();
  const rows = Object.entries(cfg.macros).filter(([k, v]) => !q || k.includes(q) || v.toLowerCase().includes(q));
  $("#macroRows").innerHTML = rows.length
    ? rows.map(([k, v]) => `<tr><td class="k">${esc(k)}</td><td>${esc(v)}</td><td class="x"><button class="btn line sm danger" data-del="${esc(k)}">Xoá</button></td></tr>`).join("")
    : `<tr><td colspan="3" class="empty">${q ? "Không tìm thấy." : "Chưa có cụm gõ tắt nào."}</td></tr>`;
}
function addMacro() {
  const key = $("#macroKey").value.trim().toLowerCase();
  const text = $("#macroText").value.trim();
  $("#macroErr").textContent = "";
  if (!/^[a-z]+$/.test(key)) return ($("#macroErr").textContent = "Khoá chỉ gồm chữ cái a–z, không dấu, không khoảng trắng.");
  if (!text) return ($("#macroErr").textContent = "Chưa có nội dung.");
  const existed = key in cfg.macros;
  save({ macros: { ...cfg.macros, [key]: text } }, { quiet: true });
  toast(existed ? `Đã sửa “${key}”` : `Đã thêm “${key}” → ${text}`);
  $("#macroKey").value = "";
  $("#macroText").value = "";
  $("#macroKey").focus();
}
$("#macroAdd").addEventListener("click", addMacro);
$("#macroText").addEventListener("keydown", (e) => { if (e.key === "Enter") addMacro(); });
$("#macroKey").addEventListener("keydown", (e) => { if (e.key === "Enter") $("#macroText").focus(); });
$("#macroSearch").addEventListener("input", renderMacros);
$("#macroRows").addEventListener("click", (e) => {
  const b = e.target.closest("[data-del]");
  if (!b) return;
  const m = { ...cfg.macros };
  delete m[b.dataset.del];
  save({ macros: m });
});

// ---------- Công cụ ----------
let convTimer;
$("#convIn").addEventListener("input", (e) => {
  clearTimeout(convTimer);
  convTimer = setTimeout(async () => { $("#convOut").value = await api.invoke("convert_text", { text: e.target.value }); }, 120);
});
$("#convCopy").addEventListener("click", async () => {
  await navigator.clipboard.writeText($("#convOut").value);
  toast("Đã chép kết quả");
});

async function setAutostart(on) {
  try {
    const now = await api.invoke("set_autostart", { on });
    $("#autostart").checked = $("#autostart2").checked = now;
    toast(now ? "MingKey sẽ chạy cùng Windows" : "Đã tắt khởi động cùng Windows");
  } catch (e) {
    toast(String(e), true);
  }
}
$("#autostart").addEventListener("change", (e) => setAutostart(e.target.checked));
$("#autostart2").addEventListener("change", (e) => setAutostart(e.target.checked));
$("#openFolder").addEventListener("click", () => api.invoke("open_config_folder"));
$("#resetAll").addEventListener("click", async () => {
  if (!confirm("Đưa mọi cài đặt (phím chuyển, danh sách game, gõ tắt…) về mặc định?")) return;
  cfg = await api.invoke("reset_config");
  renderConfig();
  toast("Đã khôi phục mặc định");
});

// ---------- Khởi động ----------
(async () => {
  cfg = await api.invoke("get_config");
  renderConfig();
  renderStatus(await api.invoke("get_status"));
  await api.listen("status", renderStatus);
  const auto = await api.invoke("get_autostart");
  $("#autostart").checked = $("#autostart2").checked = auto;
  $("#cfgPath").textContent = await api.invoke("config_path");
  if (!T) toast("Bản xem trước: chưa nối với lõi MingKey");
})();
