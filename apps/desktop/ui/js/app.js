import { GoftarAPI } from "./api.js";
import { ICONS, SIDEBAR_ICONS, TEXT } from "./i18n.js";

let activeMainTab = "dictate";
let activeSettingsTab = "general";

let config = null;
let hwInfo = null;
let installedModels = [];
let catalog = [];
let mics = [];
let historyItems = [];
let autostartEnabled = false;
let isRecording = false;
let recordingTarget = "dictate";
let heroTextDraft = "";
let homeMiniHistOpen = false;
let lastAudioLevel = 0;

let historySearch = "";
let settingsSearchQuery = "";
let updateStatusText = "";
let pendingUpdateInfo = null;
let l4StatusBadge = "";
let l4StatusOk = null;
let llamaStatus = null;
let llamaProgText = "";
let ttsStatus = null;
let ttsState = "idle";
let ttsTextDraft = "";
let ttsDlText = "";
let ttsPopoverOpen = false;
let mediaTools = null;
let mediaSourceDraft = "";
let mediaBusy = false;
let mediaProg = { stage: "", percent: 0 };
let mediaResult = null;
let mediaViewMode = "text";
let meetingsList = [];
let selectedMeetingId = null;
let meetingActive = false;
let meetingTitleDraft = "";
let meetingSource = "both";
let liveSegments = [];
let meetingStartTime = 0;
let meetingTimerId = null;
let meetingSummarizing = false;
let ppDraft = "سلام وقت شما بخیر. امروز برای حل مشکل این سامانه یک نشست مهم داریم.";
let ppReviewMode = true;
let ppSpans = [];

let customMods = { ctrl: false, alt: false, shift: false };
let customMainKey = "";
let systemLocale = "en";

const viewport = document.getElementById("scroll-viewport");
const pageRoot = document.getElementById("page-root");
const navEl = document.getElementById("sidebar-nav");
const settingsBtn = document.getElementById("btn-open-settings");
const dictModal = document.getElementById("dict-modal");
const pickerModal = document.getElementById("picker-modal");
const pickerTitle = document.getElementById("picker-modal-title");
const pickerList = document.getElementById("picker-modal-list");
const modelsModal = document.getElementById("models-modal");
const modelsStrip = document.getElementById("models-cards-strip");
const whatsNewModal = document.getElementById("whatsnew-modal");
const whatsNewList = document.getElementById("whatsnew-list");
const updateModal = document.getElementById("update-modal"); const ttsModal = document.getElementById("tts-settings-modal"); const ttsModBody = document.getElementById("tts-mod-body"); let renamingMeetingId = null;
const noticeModal = document.getElementById("notice-modal");
const equivPop = document.getElementById("equiv-popover");

document.getElementById("settings-icon-slot").innerHTML = SIDEBAR_ICONS.settings;

const friezeMaskEl = document.getElementById("stage-frieze-mask");
const testFriezeImg = new Image();
testFriezeImg.onload = () => {
  friezeMaskEl.style.webkitMaskImage = 'url("icons/stage-frieze.png")';
  friezeMaskEl.style.maskImage = 'url("icons/stage-frieze.png")';
};
testFriezeImg.onerror = () => {
  const fbSvg = encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" width="84" height="48" viewBox="0 0 84 48" fill="none" stroke="#000" stroke-width="1.4"><path d="M0 24L14 10L28 24L14 38Z M28 24L42 10L56 24L42 38Z M56 24L70 10L84 24L70 38Z"/><line x1="0" y1="6" x2="84" y2="6"/><line x1="0" y1="42" x2="84" y2="42"/></svg>`);
  friezeMaskEl.style.webkitMaskImage = `url("data:image/svg+xml,${fbSvg}")`;
  friezeMaskEl.style.maskImage = `url("data:image/svg+xml,${fbSvg}")`;
};
testFriezeImg.src = "icons/stage-frieze.png";

function showNotice(msg, title) {
  document.getElementById("notice-title").textContent = title || t("noticeTitle");
  document.getElementById("notice-body").textContent = String(msg);
  noticeModal.classList.add("open");
}

function effectiveLang() {
  if (!config || !config.ui_language || config.ui_language === "system") {
    return systemLocale === "fa" ? "fa" : "en";
  }
  return config.ui_language === "en" ? "en" : "fa";
}

function t(key) {
  const lang = effectiveLang();
  return TEXT[lang][key] || TEXT.fa[key] || key;
}

function sideChevron() {
  return effectiveLang() === "en" ? ICONS.chevronSideEn : ICONS.chevronSideFa;
}

function applyLocaleDirection() {
  const lang = effectiveLang();
  const theme = config?.ui_theme === "light" ? "light" : "dark";
  document.documentElement.lang = lang;
  document.documentElement.dir = lang === "en" ? "ltr" : "rtl";
  document.documentElement.setAttribute("data-theme", theme);
  document.querySelectorAll("[data-i18n]").forEach((el) => { el.textContent = t(el.dataset.i18n); });
  document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => { el.placeholder = t(el.dataset.i18nPlaceholder); });
}

let scrollTimer = null;
function updateScrollFade() {
  const moreBelow = viewport.scrollTop + viewport.clientHeight < viewport.scrollHeight - 6;
  viewport.classList.toggle("has-more-below", moreBelow);
}
viewport.addEventListener("scroll", () => {
  viewport.classList.add("is-scrolling");
  updateScrollFade();
  clearTimeout(scrollTimer);
  scrollTimer = setTimeout(() => viewport.classList.remove("is-scrolling"), 700);
});
viewport.addEventListener("mousemove", (e) => {
  const rect = viewport.getBoundingClientRect();
  const isRtl = document.documentElement.dir === "rtl";
  const nearEdge = isRtl ? e.clientX - rect.left < 22 : rect.right - e.clientX < 22;
  viewport.classList.toggle("edge-hover", nearEdge);
});
viewport.addEventListener("mouseleave", () => viewport.classList.remove("edge-hover"));
window.addEventListener("resize", updateScrollFade);

function closeAllPopovers() {
  document.querySelectorAll(".popover-glass.open").forEach((p) => p.classList.remove("open"));
}
document.addEventListener("click", (e) => {
  if (!e.target.closest(".inline-picker-wrap")) closeAllPopovers();
  if (!e.target.closest(".equiv-word") && !e.target.closest("#equiv-popover")) equivPop.classList.remove("open");
  if (!e.target.closest(".tts-pop-anchor")) {
    ttsPopoverOpen = false;
    const tp = document.getElementById("tts-pop-card");
    if (tp) tp.classList.remove("open");
  }
});

function openPickerModal(title, options, currentVal, onSelect) {
  pickerTitle.textContent = title;
  pickerList.innerHTML = "";
  options.forEach((opt) => {
    const btn = document.createElement("button");
    const isActive = opt.value === currentVal;
    btn.className = `modal-choice ${isActive ? "active" : ""}`;
    btn.innerHTML = `<div><div>${opt.label}</div>${opt.sub ? `<div class="setting-sub">${opt.sub}</div>` : ""}</div>${isActive ? ICONS.check : ""}`;
    btn.onclick = async () => { pickerModal.classList.remove("open"); await onSelect(opt.value); };
    pickerList.appendChild(btn);
  });
  pickerModal.classList.add("open");
}

function makeModalRow(label, sub, displayVal, rowIcon, valueIcon, onClick) {
  const row = document.createElement("div"); row.className = "setting-row";
  row.innerHTML = `<div class="setting-lead">${rowIcon || ""}<div class="setting-meta"><span class="setting-label">${label}</span>${sub ? `<span class="setting-sub">${sub}</span>` : ""}</div></div>`;
  const btn = document.createElement("button"); btn.className = "picker-trigger";
  btn.innerHTML = `${valueIcon || ""}<span>${displayVal}</span>${sideChevron()}`;
  btn.onclick = onClick; row.appendChild(btn); return row;
}

function makePopoverRow(label, sub, options, currentVal, disabled, rowIcon, onSelect) {
  const row = document.createElement("div"); row.className = "setting-row";
  row.innerHTML = `<div class="setting-lead">${rowIcon || ""}<div class="setting-meta"><span class="setting-label">${label}</span>${sub ? `<span class="setting-sub">${sub}</span>` : ""}</div></div>`;
  const wrap = document.createElement("div"); wrap.className = "inline-picker-wrap";
  const activeOpt = options.find((o) => o.value === currentVal) || options[0];
  const btn = document.createElement("button"); btn.className = "picker-trigger"; btn.disabled = !!disabled;
  btn.innerHTML = `<span>${activeOpt.label}</span>${ICONS.chevronDown}`;
  const pop = document.createElement("div"); pop.className = "popover-glass";
  options.forEach((opt) => {
    const item = document.createElement("button"); item.className = `popover-item ${opt.value === currentVal ? "active" : ""}`;
    item.innerHTML = `<span>${opt.label}</span>${opt.value === currentVal ? ICONS.check : ""}`;
    item.onclick = async (e) => { e.stopPropagation(); pop.classList.remove("open"); await onSelect(opt.value); };
    pop.appendChild(item);
  });
  btn.onclick = (e) => { e.stopPropagation(); const wasOpen = pop.classList.contains("open"); closeAllPopovers(); if (!wasOpen) pop.classList.add("open"); };
  wrap.appendChild(btn); wrap.appendChild(pop); row.appendChild(wrap); return row;
}

function makeSectionBar(title, hint) {
  const bar = document.createElement("div"); bar.className = "section-bar";
  bar.innerHTML = `<span>${title}</span><span class="side-hint">${hint || ""}</span>`;
  return bar;
}

function makeToggleRow(label, sub, checked, rowIcon, onChange) {
  const row = document.createElement("div"); row.className = "setting-row";
  row.innerHTML = `<div class="setting-lead">${rowIcon || ""}<div class="setting-meta"><span class="setting-label">${label}</span>${sub ? `<span class="setting-sub">${sub}</span>` : ""}</div></div>`;
  const lbl = document.createElement("label"); lbl.className = "switch";
  const inp = document.createElement("input"); inp.type = "checkbox"; inp.checked = checked;
  inp.onchange = () => onChange(inp.checked, inp);
  const slider = document.createElement("span"); slider.className = "slider";
  lbl.appendChild(inp); lbl.appendChild(slider); row.appendChild(lbl); return row;
}

function modelDisplayMeta(id) {
  if (id.includes("wlarge")) return { family: "ترانه", variant: "WLarge", strength: 5, strengthLabel: t("strengthHigh") };
  if (id.includes("wmedium")) return { family: "ترانه", variant: "WMedium", strength: 4, strengthLabel: t("strengthMid") };
  if (id.includes("wbase")) return { family: "ترانه", variant: "WBase", strength: 2, strengthLabel: t("strengthLight") };
  if (id.includes("turbo")) return { family: "توربو فارسی", variant: "V3-Turbo", strength: 4, strengthLabel: t("strengthTurbo") };
  if (id.includes("fastconformer")) return { family: "FastConformer", variant: "ONNX INT8", strength: 3, strengthLabel: t("strengthFast") };
  return { family: id, variant: "", strength: 3, strengthLabel: "" };
}

function openModelsModal() {
  modelsStrip.innerHTML = "";
  const orderedIds = ["ggml-taraneh-wbase-q8_0.bin", "ggml-taraneh-wmedium-q5_0.bin", "ggml-taraneh-wlarge-q5_0.bin", "ggml-whisper-large-v3-turbo-persian-q5_0.bin", "fastconformer-fa-ctc-int8.onnx"];
  const sortedCatalog = [...orderedIds.map((id) => catalog.find((c) => c.id === id)).filter(Boolean), ...catalog.filter((c) => !orderedIds.includes(c.id))];
  sortedCatalog.forEach((item) => {
    const meta = modelDisplayMeta(item.id); const isInstalled = installedModels.includes(item.id);
    const isActive = config.model_name === item.id; const isRec = hwInfo?.recommended_model === item.id;
    const card = document.createElement("div"); card.className = `model-col-card ${isActive ? "active" : ""}`;
    const barsHtml = [1, 2, 3, 4, 5].map((n) => `<span class="strength-bar ${n <= meta.strength ? "on" : ""}"></span>`).join("");
    card.innerHTML = `
      ${item.id.includes("taraneh") ? ICONS.modelEmblemWm : ""}
      <div><div class="row-flex" style="justify-content:space-between; margin-bottom:2px;"><div class="model-card-title">${meta.family}</div>${isRec ? `<span class="ver-tag" style="font-size:9.5px;">★</span>` : ""}</div><div class="model-card-sub">${meta.variant}</div></div>
      <div style="margin-top:auto;"><div class="strength-bars">${barsHtml}</div><div class="setting-sub" style="margin-bottom:10px;">${meta.strengthLabel} · ${item.size_label}</div><button class="glass-pill-btn ${isActive || !isInstalled ? "turquoise" : ""}" style="width:100%;">${isInstalled ? (isActive ? t("activeBtn") : t("selectBtn")) : t("downloadBtn")}</button></div>
    `;
    const btn = card.querySelector("button");
    btn.onclick = async () => {
      if (isInstalled) { config.model_name = item.id; await persistConfig(); openModelsModal(); renderMainPage(); }
      else {
        document.getElementById("mm-dl-box").style.display = "block"; document.getElementById("mm-dl-bar").value = 0; document.getElementById("mm-dl-text").textContent = meta.variant || meta.family; btn.disabled = true;
        try { await GoftarAPI.downloadModel(item.id); installedModels = await GoftarAPI.listModels(); config.model_name = item.id; await persistConfig(); document.getElementById("mm-dl-box").style.display = "none"; openModelsModal(); renderMainPage(); }
        catch (err) { showNotice(String(err)); btn.disabled = false; }
      }
    };
    modelsStrip.appendChild(card);
  });
  modelsModal.classList.add("open");
}

function renderNav() {
  const items = [
    { id: "dictate", label: t("navDictate"), icon: SIDEBAR_ICONS.dictate },
    { id: "tts", label: t("navTts"), icon: SIDEBAR_ICONS.tts },
    { id: "media", label: t("navMedia"), icon: SIDEBAR_ICONS.media },
    { id: "meetings", label: t("navMeetings"), icon: SIDEBAR_ICONS.meetings },
  ];
  navEl.innerHTML = "";
  items.forEach((it) => {
    const btn = document.createElement("button");
    btn.className = `nav-btn ${activeMainTab === it.id ? "active" : ""}`;
    btn.innerHTML = `${it.icon}<span>${it.label}</span>`;
    btn.onclick = () => { activeMainTab = it.id; renderNav(); renderMainPage(); };
    navEl.appendChild(btn);
  });
  settingsBtn.classList.toggle("active", activeMainTab === "settings");
}

async function persistConfig() {
  try { config = await GoftarAPI.saveConfig(config); applyLocaleDirection(); renderNav(); return true; }
  catch (e) { showNotice(String(e)); return false; }
}

function syncCustomFromConfig() {
  const parts = config.hotkey.split("+").map((p) => p.trim());
  customMods.ctrl = parts.includes("Ctrl") || parts.includes("ControlLeft") || parts.includes("ControlRight");
  customMods.alt = parts.includes("Alt") || parts.includes("AltLeft") || parts.includes("AltRight");
  customMods.shift = parts.includes("Shift") || parts.includes("ShiftLeft") || parts.includes("ShiftRight");
  customMainKey = parts.find((p) => !["Ctrl","Alt","Shift","Super","AltLeft","AltRight","ControlLeft","ControlRight","ShiftLeft","ShiftRight"].includes(p)) || "";
}

function auroraSvgMarkup() {
  return `
    <svg class="aurora-behind" viewBox="0 0 650 260" preserveAspectRatio="none">
      <defs>
        <radialGradient id="ag1" cx="50%" cy="50%" r="55%">
          <stop offset="0%" stop-color="#4e9a9e" stop-opacity="0.52"/>
          <stop offset="100%" stop-color="#4e9a9e" stop-opacity="0"/>
        </radialGradient>
        <radialGradient id="ag2" cx="50%" cy="50%" r="55%">
          <stop offset="0%" stop-color="#3d7a80" stop-opacity="0.48"/>
          <stop offset="100%" stop-color="#3d7a80" stop-opacity="0"/>
        </radialGradient>
      </defs>
      <path class="aurora-blob-1" fill="url(#ag1)" d="M75,130 C110,25 255,15 355,48 C465,84 570,22 595,125 C615,215 470,242 340,218 C210,195 45,220 75,130 Z"/>
      <path class="aurora-blob-2" fill="url(#ag2)" d="M115,118 C175,205 295,235 415,196 C525,160 575,196 545,98 C515,14 350,34 255,58 C155,84 70,58 115,118 Z"/>
    </svg>
  `;
}

function renderDictateHome() {
  const stage = document.createElement("div"); stage.className = "dictate-stage";
  const isDictRec = isRecording && recordingTarget === "dictate";
  const barHeights = isDictRec
    ? [9 + lastAudioLevel * 15, 15 + lastAudioLevel * 13, 21 + lastAudioLevel * 9, 14 + lastAudioLevel * 14, 9 + lastAudioLevel * 15]
    : [8, 14, 21, 13, 8];
  const hasText = heroTextDraft.trim().length > 0;

  stage.innerHTML = `
    <div class="hero-wrap">
      <div class="hero-tagline">${t("heroTagDictate")}</div>
      ${auroraSvgMarkup()}

      <div class="hero-glass-box ${isDictRec ? "recording" : ""}">
        ${isDictRec ? `
          <button class="hero-cancel-btn" id="btn-hero-cancel" title="${t("cancelMic")}">
            <svg width="15" height="15" viewBox="0 0 16 16"><path d="M4 4l8 8M12 4l-8 8" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"/></svg>
          </button>
        ` : (hasText ? `
          <button class="icon-bare-btn copy-hover" id="btn-hero-copy" title="${t("copy")}">${ICONS.clipboard}</button>
        ` : `<span style="width:24px;"></span>`)}

        <div class="hero-read-box ${hasText ? "has-text selectable" : "empty-hint"}" id="hero-read-box">
          ${hasText ? heroTextDraft : t("heroTapBtn")}
        </div>

        <button class="hero-wave-btn" id="btn-hero-mic" title="${isDictRec ? t("stopMic") : t("startMic")}">
          ${barHeights.map((h) => `<span class="hbar" style="height:${Math.round(h)}px;"></span>`).join("")}
        </button>
      </div>

      <div class="hero-below-row">
        <button class="mini-hist-toggle ${homeMiniHistOpen ? "open" : ""}" id="btn-mini-hist" title="${t("tabHistory")}">
          ${ICONS.rClock}
        </button>
        <div class="quick-chips-row" id="dictate-chips"></div>
      </div>

      <div id="mini-hist-slot"></div>
    </div>
  `;

  stage.querySelector("#btn-hero-mic").onclick = async () => {
    if (!isRecording) {
      recordingTarget = "dictate"; isRecording = true; renderMainPage();
      try { await GoftarAPI.startRecording(); }
      catch (e) { isRecording = false; showNotice(String(e)); renderMainPage(); }
    } else {
      isRecording = false; renderMainPage();
      await GoftarAPI.stopAndTranscribe().catch((e) => showNotice(String(e)));
    }
  };
  const cBtn = stage.querySelector("#btn-hero-cancel"); if (cBtn) cBtn.onclick = () => GoftarAPI.cancelRecording();
  const cpBtn = stage.querySelector("#btn-hero-copy");
  if (cpBtn) {
    cpBtn.onclick = async () => {
      await GoftarAPI.copyText(heroTextDraft);
      cpBtn.classList.add("copy-done"); cpBtn.innerHTML = ICONS.check;
      setTimeout(() => { cpBtn.classList.remove("copy-done"); cpBtn.innerHTML = ICONS.clipboard; }, 1200);
    };
  }

  const chipsSlot = stage.querySelector("#dictate-chips");
  const chips = [
    { label: t("lotusPure"), active: !!(config.layer4_enabled && config.layer4_mode === "pure_persian"), toggle: async () => { if (config.layer4_enabled && config.layer4_mode === "pure_persian") config.layer4_enabled = false; else { config.layer4_enabled = true; config.layer4_mode = "pure_persian"; } await persistConfig(); } },
    { label: t("lotusSelf"), active: config.self_correction ?? true, toggle: async () => { config.self_correction = !(config.self_correction ?? true); await persistConfig(); } },
    { label: t("lotusTech"), active: config.english_tech_terms, toggle: async () => { config.english_tech_terms = !config.english_tech_terms; await persistConfig(); } },
    { label: t("lotusNums"), active: config.convert_numbers, toggle: async () => { config.convert_numbers = !config.convert_numbers; await persistConfig(); } },
  ];
  chips.forEach((ch) => {
    const b = document.createElement("button"); b.className = `glass-chip ${ch.active ? "active" : ""}`; b.textContent = ch.label;
    b.onclick = async () => { await ch.toggle(); renderMainPage(); };
    chipsSlot.appendChild(b);
  });

  const miniSlot = stage.querySelector("#mini-hist-slot");
  if (homeMiniHistOpen) {
    const recent = historyItems.slice(0, 4);
    const box = document.createElement("div"); box.className = "mini-hist-drawer";
    if (!recent.length) {
      box.innerHTML = `<div class="mini-hist-item"><span class="setting-sub">${t("emptyHistoryTitle")}</span></div>`;
    } else {
      recent.forEach((item) => {
        const row = document.createElement("div"); row.className = "mini-hist-item";
        row.innerHTML = `<span class="selectable" style="overflow:hidden; text-overflow:ellipsis; white-space:nowrap; flex:1;">${item.text}</span>`;
        const acts = document.createElement("div"); acts.className = "row-flex";
        const sp = document.createElement("button"); sp.className = "icon-bare-btn copy-hover"; sp.innerHTML = ICONS.speakerBtn;
        sp.onclick = () => GoftarAPI.speakText(item.text).catch((e) => showNotice(String(e)));
        const cp = document.createElement("button"); cp.className = "icon-bare-btn copy-hover"; cp.innerHTML = ICONS.clipboard;
        cp.onclick = async () => { await GoftarAPI.copyText(item.text); cp.classList.add("copy-done"); cp.innerHTML = ICONS.check; setTimeout(() => { cp.classList.remove("copy-done"); cp.innerHTML = ICONS.clipboard; }, 1200); };
        acts.appendChild(sp); acts.appendChild(cp); row.appendChild(acts); box.appendChild(row);
      });
    }
    miniSlot.appendChild(box);
  }
  stage.querySelector("#btn-mini-hist").onclick = () => { homeMiniHistOpen = !homeMiniHistOpen; renderMainPage(); };

  return stage;
}

function renderTts() {
  const stage = document.createElement("div"); stage.className = "dictate-stage";
  const isPlaying = ttsState === "playing"; const isSynth = ttsState === "synthesizing";
  const isVoiceRec = isRecording && recordingTarget === "tts";
  const barHeights = isVoiceRec
    ? [9 + lastAudioLevel * 14, 15 + lastAudioLevel * 12, 20 + lastAudioLevel * 8, 14 + lastAudioLevel * 13, 9 + lastAudioLevel * 14]
    : [7, 13, 18, 12, 7];
  const curSpeed = Number(config.tts_speed || 1);

  stage.innerHTML = `
    <div class="hero-wrap">
      <div class="hero-tagline">${t("heroTagVoice")}</div>
      ${auroraSvgMarkup()}

      <div class="hero-glass-box ${isVoiceRec || isPlaying ? "recording" : ""}">
        <button class="hero-wave-btn" id="btn-tts-speak" ${isSynth ? "disabled" : ""} title="${isPlaying ? t("ttsStop") : t("ttsSpeak")}">
          ${isSynth ? "..." : isPlaying ? `<svg width="15" height="15" viewBox="0 0 16 16"><rect x="4" y="4" width="8" height="8" rx="1.5" fill="currentColor"/></svg>` : ICONS.speakerBtn}
        </button>

        <textarea class="hero-textarea" id="tts-textarea" rows="3" placeholder="${t("heroVoicePh")}">${ttsTextDraft}</textarea>

        <button class="hero-wave-btn" id="btn-tts-mic" title="${isVoiceRec ? t("stopMic") : t("startMic")}">
          ${barHeights.map((h) => `<span class="hbar" style="height:${Math.round(h)}px;"></span>`).join("")}
        </button>
      </div>

      <div class="hero-below-row">
        <button class="circle-glass-btn" id="btn-tts-speed" title="${t("ttsSpeedLabel")}">${curSpeed}x</button>

        <div class="row-flex">
          <button class="circle-glass-btn" id="btn-tts-save" title="${t("ttsSaveWav")}">${ICONS.downloadIcon}</button>
          <button class="circle-glass-btn" id="btn-tts-voice-pop" title="${t("ttsEngineLabel")}">${ICONS.rSliders}</button>
        </div>
      </div>
    </div>
  `;

  const area = stage.querySelector("#tts-textarea"); area.oninput = () => { ttsTextDraft = area.value; };
  stage.querySelector("#btn-tts-speak").onclick = async () => { if (ttsState === "playing") { await GoftarAPI.stopTts(); return; } try { await GoftarAPI.speakText(area.value); } catch (e) { showNotice(String(e)); } };
  stage.querySelector("#btn-tts-mic").onclick = async () => {
    if (!isRecording) { recordingTarget = "tts"; isRecording = true; renderMainPage(); try { await GoftarAPI.startRecording(); } catch (e) { isRecording = false; showNotice(String(e)); renderMainPage(); } }
    else { isRecording = false; renderMainPage(); await GoftarAPI.stopAndTranscribe().catch((e) => showNotice(String(e))); }
  };

  const speeds = [0.85, 1.0, 1.15, 1.3];
  stage.querySelector("#btn-tts-speed").onclick = async () => {
    const idx = speeds.findIndex((s) => Math.abs(s - curSpeed) < 0.05);
    config.tts_speed = speeds[(idx + 1) % speeds.length];
    await persistConfig(); renderMainPage();
  };
  stage.querySelector("#btn-tts-save").onclick = async () => { try { const p = await GoftarAPI.saveTtsWav(); showNotice(`${t("ttsSavedMsg")}\n${p}`); } catch (e) { showNotice(String(e)); } };

  function renderTtsModalContent() {
    ttsModBody.innerHTML = "";
    const curEngine = config.tts_engine || "piper";
    const engRow = document.createElement("div"); engRow.className = "row-flex";
    const bPiper = document.createElement("button"); bPiper.className = `glass-pill-btn ${curEngine === "piper" ? "turquoise" : ""}`; bPiper.style.flex = "1"; bPiper.textContent = t("ttsPiper");
    bPiper.onclick = async () => { config.tts_engine = "piper"; await persistConfig(); renderTtsModalContent(); };
    const bGem = document.createElement("button"); bGem.className = `glass-pill-btn ${curEngine === "gemini" ? "turquoise" : ""}`; bGem.style.flex = "1"; bGem.textContent = t("ttsGemini");
    bGem.onclick = async () => { config.tts_engine = "gemini"; await persistConfig(); renderTtsModalContent(); };
    engRow.appendChild(bPiper); engRow.appendChild(bGem); ttsModBody.appendChild(engRow);

    const listWrap = document.createElement("div"); listWrap.className = "modal-list";
    if (curEngine === "piper") {
      const voices = ttsStatus?.voices || [{ id: "fa_IR-mana-medium", label: "مانا", installed: false }];
      const curVoiceId = config.tts_piper_voice || "fa_IR-mana-medium";
      const curV = voices.find((v) => v.id === curVoiceId) || voices[0];
      voices.forEach((v) => {
        const vb = document.createElement("button"); vb.className = `modal-choice ${v.id === curVoiceId ? "active" : ""}`;
        vb.innerHTML = `<span>${v.label}</span>${v.id === curVoiceId ? ICONS.check : ""}`;
        vb.onclick = async () => { config.tts_piper_voice = v.id; await persistConfig(); renderTtsModalContent(); };
        listWrap.appendChild(vb);
      });
      ttsModBody.appendChild(listWrap);
      if (!ttsStatus?.engine_installed || !curV.installed) {
        const dl = document.createElement("button"); dl.className = "glass-pill-btn turquoise"; dl.style.width = "100%"; dl.textContent = ttsDlText || t("ttsInstallVoice");
        dl.onclick = async () => { dl.disabled = true; try { await GoftarAPI.installPiperVoice(curV.id); ttsStatus = await GoftarAPI.getTtsStatus(); ttsDlText = ""; } catch (err) { showNotice(String(err)); ttsDlText = ""; } renderTtsModalContent(); };
        ttsModBody.appendChild(dl);
      }
    } else {
      const kIn = document.createElement("input"); kIn.className = "control-input"; kIn.type = "password"; kIn.style.direction = "ltr"; kIn.placeholder = t("l4ApiKey");
      kIn.value = config.layer4_api_key || "";
      kIn.onchange = async () => { config.layer4_api_key = kIn.value.trim(); await persistConfig(); };
      ttsModBody.appendChild(kIn);
      ["Kore", "Puck", "Charon", "Zephyr", "Aoede", "Fenrir"].forEach((gv) => {
        const vb = document.createElement("button"); vb.className = `modal-choice ${(config.tts_gemini_voice || "Kore") === gv ? "active" : ""}`;
        vb.innerHTML = `<span>${gv}</span>${(config.tts_gemini_voice || "Kore") === gv ? ICONS.check : ""}`;
        vb.onclick = async () => { config.tts_gemini_voice = gv; await persistConfig(); renderTtsModalContent(); };
        listWrap.appendChild(vb);
      });
      ttsModBody.appendChild(listWrap);
    }
  }
  stage.querySelector("#btn-tts-voice-pop").onclick = () => {
    renderTtsModalContent();
    ttsModal.classList.add("open");
  };

  return stage;
}

function renderMedia() {
  const wrap = document.createElement("div");
  const toolsOk = mediaTools && mediaTools.ffmpeg_ready && mediaTools.ytdlp_ready && mediaTools.deno_ready;
  if (!toolsOk) {
    const toolPanel = document.createElement("div"); toolPanel.className = "panel";
    const row = document.createElement("div"); row.className = "setting-row";
    row.innerHTML = `<div class="setting-lead">${ICONS.rCloud}<div class="setting-meta"><span class="setting-label">FFmpeg · yt-dlp · Deno</span><span class="setting-sub" id="media-tool-sub">${mediaProg.stage || t("mediaSideHint")}</span></div></div>`;
    const btn = document.createElement("button"); btn.className = "glass-pill-btn turquoise"; btn.textContent = t("mediaInstallTools");
    btn.onclick = async () => { btn.disabled = true; try { await GoftarAPI.installMediaTools(); mediaTools = await GoftarAPI.getMediaToolsStatus(); mediaProg = { stage: "", percent: 0 }; } catch (e) { showNotice(String(e)); } renderMainPage(); };
    row.appendChild(btn); toolPanel.appendChild(row); wrap.appendChild(toolPanel);
  }

  const grid = document.createElement("div");
  grid.className = "media-split-grid";

  // مربع سمت شروع: درگ فایل در بالا + چسباندن لینک یوتیوب/سایت‌ها در پایین
  const leftSquare = document.createElement("div");
  leftSquare.className = "media-square-card";
  const isLocalFile = mediaSourceDraft && !mediaSourceDraft.startsWith("http");
  leftSquare.innerHTML = `
    <div class="media-drop-zone" id="media-drop-zone" style="flex:1; display:flex; flex-direction:column; align-items:center; justify-content:center; margin-bottom:14px;">
      <div style="margin-bottom:10px; color:var(--turquoise);">${ICONS.rCloud}</div>
      <div style="font-size:13px; font-weight:600; margin-bottom:4px; word-break:break-all;">${isLocalFile ? mediaSourceDraft : t("mediaDropTitle")}</div>
      <div class="setting-sub">${t("mediaDropSub")}</div>
    </div>
    <div>
      <div class="row-flex" style="margin-bottom:8px;">
        <input class="control-input" id="media-src-input" style="flex:1; direction:ltr;" placeholder="${t("mediaUrlLabel")}" value="${mediaSourceDraft.startsWith("http") ? mediaSourceDraft : ""}" />
      </div>
      <div class="row-flex" style="justify-content:space-between;">
        <button class="glass-pill-btn turquoise" id="btn-media-run" style="flex:1;" ${mediaBusy ? "disabled" : ""}>${t("mediaStart")}</button>
        ${mediaBusy ? `<button class="glass-pill-btn" id="btn-media-cancel">${t("cancel")}</button>` : ""}
      </div>
      <div id="media-prog-wrap" style="display:${mediaBusy || mediaProg.stage ? "block" : "none"}; margin-top:10px;">
        <div class="setting-sub" id="media-prog-txt" style="margin-bottom:4px;">${mediaProg.stage} · ${mediaProg.percent}%</div>
        <progress id="media-prog-bar" max="100" value="${mediaProg.percent}"></progress>
      </div>
    </div>
  `;

  leftSquare.querySelector("#media-drop-zone").onclick = async () => {
    const picked = await GoftarAPI.pickMediaFile();
    if (picked) { mediaSourceDraft = picked; renderMainPage(); }
  };
  const srcIn = leftSquare.querySelector("#media-src-input");
  srcIn.oninput = () => { mediaSourceDraft = srcIn.value; };
  const cancelBtn = leftSquare.querySelector("#btn-media-cancel");
  if (cancelBtn) cancelBtn.onclick = () => GoftarAPI.cancelMediaTranscription();
  leftSquare.querySelector("#btn-media-run").onclick = async () => {
    mediaBusy = true; mediaProg = { stage: t("processing"), percent: 2 }; renderMainPage();
    try { mediaResult = await GoftarAPI.transcribeMediaSource(mediaSourceDraft); mediaProg = { stage: "", percent: 100 }; }
    catch (e) { showNotice(String(e)); mediaProg = { stage: "", percent: 0 }; }
    finally { mediaBusy = false; renderMainPage(); }
  };

  // مربع سمت مقابل: متن کامل و زیرنویس SRT
  const rightSquare = document.createElement("div");
  rightSquare.className = "media-square-card";
  if (mediaResult) {
    const shownText = mediaViewMode === "srt" ? mediaResult.srt_text : mediaResult.full_text;
    rightSquare.innerHTML = `
      <div class="row-flex" style="justify-content:space-between; margin-bottom:10px;">
        <div class="row-flex">
          <button class="glass-pill-btn ${mediaViewMode === "text" ? "turquoise" : ""}" id="btn-mv-text">${t("mediaTabText")}</button>
          <button class="glass-pill-btn ${mediaViewMode === "srt" ? "turquoise" : ""}" id="btn-mv-srt">${t("mediaTabSrt")}</button>
        </div>
        <span class="setting-sub">${mediaResult.audio_sec.toFixed(1)} s</span>
      </div>
      <textarea class="control-textarea" style="flex:1; min-height:260px; ${mediaViewMode === "srt" ? "direction:ltr; text-align:left;" : ""}" readonly>${shownText}</textarea>
      <div class="row-flex" style="margin-top:10px;">
        <button class="glass-pill-btn turquoise" id="btn-m-copy">${t("copy")}</button>
        <button class="glass-pill-btn" id="btn-m-save-txt">${t("mediaSaveTxt")}</button>
        <button class="glass-pill-btn" id="btn-m-save-srt">${t("mediaSaveSrt")}</button>
        <button class="icon-bare-btn copy-hover" id="btn-m-speak">${ICONS.speakerBtn}</button>
      </div>
    `;
    rightSquare.querySelector("#btn-mv-text").onclick = () => { mediaViewMode = "text"; renderMainPage(); };
    rightSquare.querySelector("#btn-mv-srt").onclick = () => { mediaViewMode = "srt"; renderMainPage(); };
    rightSquare.querySelector("#btn-m-copy").onclick = () => GoftarAPI.copyText(shownText);
    rightSquare.querySelector("#btn-m-speak").onclick = () => GoftarAPI.speakText(mediaResult.full_text).catch((e) => showNotice(String(e)));
    rightSquare.querySelector("#btn-m-save-txt").onclick = async () => { try { const p = await GoftarAPI.saveMediaOutput("txt", mediaResult.full_text); showNotice(`${t("mediaSavedAt")}\n${p}`); } catch (e) { showNotice(String(e)); } };
    rightSquare.querySelector("#btn-m-save-srt").onclick = async () => { try { const p = await GoftarAPI.saveMediaOutput("srt", mediaResult.srt_text); showNotice(`${t("mediaSavedAt")}\n${p}`); } catch (e) { showNotice(String(e)); } };
  } else {
    rightSquare.innerHTML = `<div style="margin:auto; text-align:center;" class="setting-sub">${t("mediaEmptyOut")}</div>`;
  }

  grid.appendChild(leftSquare);
  grid.appendChild(rightSquare);
  wrap.appendChild(grid);
  return wrap;
}
function fmtOffset(ms) {
  const s = Math.floor((ms || 0) / 1000);
  return `${String(Math.floor(s / 60)).padStart(2, "0")}:${String(s % 60).padStart(2, "0")}`;
}

function renderMeetings() {
  const wrap = document.createElement("div"); wrap.className = "history-layout";
  wrap.innerHTML = `
    <div class="history-col">
      <div class="panel" style="padding:12px;">
        <input class="control-input" id="meet-title-in" style="width:100%; margin-bottom:8px;" placeholder="${t("meetTitlePh")}" value="${meetingTitleDraft}" ${meetingActive ? "disabled" : ""} />
        <div id="meet-src-slot" style="margin-bottom:6px;"></div>
        <div class="row-flex" style="justify-content:space-between; margin-top:6px;">
          <button class="glass-pill-btn ${meetingActive ? "" : "turquoise"}" id="btn-meet-toggle">${meetingActive ? t("meetStop") : t("meetStart")}</button>
          <span class="setting-sub" id="meet-clock">${meetingActive ? fmtOffset(Date.now() - meetingStartTime) : ""}</span>
        </div>
      </div>
      <div class="panel" id="meet-auto-panel"></div>
      <div id="meet-list-box"></div>
    </div>
    <div class="history-ornament-side" id="meet-detail-side" style="align-items:flex-start;"></div>
  `;
  wrap.querySelector("#meet-auto-panel").appendChild(makeToggleRow(t("meetAutoDetectLabel"), t("meetAutoDetectSub"), config.meeting_auto_detect ?? true, ICONS.rCall, async (val) => { config.meeting_auto_detect = val; await persistConfig(); }));
  const srcRow = makePopoverRow("", "", [{ value: "both", label: t("meetSrcBoth") }, { value: "system", label: t("meetSrcSys") }, { value: "mic", label: t("meetSrcMic") }], meetingSource, meetingActive, ICONS.rVolume, async (val) => { meetingSource = val; renderMainPage(); });
  srcRow.style.padding = "2px 0"; srcRow.style.borderBottom = "none"; wrap.querySelector("#meet-src-slot").appendChild(srcRow);

  const titleIn = wrap.querySelector("#meet-title-in"); titleIn.oninput = () => { meetingTitleDraft = titleIn.value; };
  wrap.querySelector("#btn-meet-toggle").onclick = async () => {
    if (!meetingActive) {
      try { liveSegments = []; await GoftarAPI.startMeeting(titleIn.value, meetingSource); meetingActive = true; meetingStartTime = Date.now(); meetingTimerId = setInterval(() => { const clk = document.getElementById("meet-clock"); if (clk && meetingActive) clk.textContent = fmtOffset(Date.now() - meetingStartTime); }, 1000); renderMainPage(); }
      catch (e) { showNotice(String(e)); }
    } else {
      try { if (meetingTimerId) { clearInterval(meetingTimerId); meetingTimerId = null; } const saved = await GoftarAPI.stopMeeting(); meetingActive = false; meetingTitleDraft = ""; selectedMeetingId = saved.id; meetingsList = await GoftarAPI.getMeetings(); renderMainPage(); }
      catch (e) { meetingActive = false; showNotice(String(e)); renderMainPage(); }
    }
  };

  const listBox = wrap.querySelector("#meet-list-box"); const detailSide = wrap.querySelector("#meet-detail-side");
  if (!meetingsList.length && !meetingActive) {
    listBox.innerHTML = `<div class="panel" style="padding:18px; text-align:center;"><div style="font-size:12.5px; font-weight:500; margin-bottom:4px;">${t("meetEmpty")}</div><div class="setting-sub">${t("meetEmptySub")}</div></div>`;
  } else if (meetingsList.length) {
    const lp = document.createElement("div"); lp.className = "panel";
    meetingsList.forEach((m) => {
      const row = document.createElement("div"); row.className = `hist-list-item ${!meetingActive && m.id === selectedMeetingId ? "selected" : ""}`;
      row.onclick = () => { selectedMeetingId = m.id; renderMainPage(); };
      row.innerHTML = `<div class="hist-snippet">${m.title}</div><div class="row-flex" style="justify-content:space-between;"><span class="setting-sub">${fmtOffset(m.duration_ms)} · ${m.segments.length}</span><button class="icon-bare-btn del-hover">${ICONS.trash}</button></div>`;
      row.querySelector("button").onclick = (e) => { e.stopPropagation(); GoftarAPI.deleteMeeting(m.id); };
      lp.appendChild(row);
    });
    listBox.appendChild(lp);
  }

  if (meetingActive) {
    const segsHtml = liveSegments.length ? liveSegments.map((s) => `<div style="margin-bottom:8px;"><span class="ver-tag" style="margin-inline-end:6px;">${fmtOffset(s.offset_ms)}</span>${s.speaker ? `<strong style="color:var(--ice); margin-inline-end:6px;">${s.speaker}:</strong>` : ""}<span class="selectable">${s.text}</span></div>`).join("") : `<div class="setting-sub">${t("listening")}</div>`;
    detailSide.innerHTML = `<div class="hist-detail-card" style="max-width:100%;"><div class="panel" style="padding:16px;"><div style="font-weight:600; margin-bottom:12px;">${meetingTitleDraft || t("navMeetings")}</div><div id="live-meet-segs">${segsHtml}</div></div></div>`;
  } else {
    if (!selectedMeetingId && meetingsList.length) selectedMeetingId = meetingsList[0].id;
    const sel = meetingsList.find((m) => m.id === selectedMeetingId);
    if (sel) {
      const segsHtml = sel.segments.map((s) => `<div style="margin-bottom:8px;"><span class="ver-tag" style="margin-inline-end:6px;">${fmtOffset(s.offset_ms)}</span>${s.speaker ? `<strong style="color:var(--ice); margin-inline-end:6px;">${s.speaker}:</strong>` : ""}<span class="selectable">${s.text}</span></div>`).join("");
      detailSide.innerHTML = `<div class="hist-detail-card" style="max-width:100%;"><div class="panel" style="padding:16px;"><div class="row-flex" style="justify-content:space-between; margin-bottom:12px;">${renamingMeetingId === sel.id ? `<div class="row-flex" style="flex:1;"><input class="control-input" id="meet-rename-in" value="${sel.title}" style="flex:1;" /><button class="glass-pill-btn turquoise" id="btn-meet-rename-save">${t("meetRenameSave")}</button></div>` : `<div class="row-flex"><strong>${sel.title}</strong><button class="icon-bare-btn copy-hover" id="btn-meet-rename-open" title="${t("meetRenamePh")}">${ICONS.editIcon}</button></div>`}<div class="row-flex"><button class="glass-pill-btn turquoise" id="btn-meet-sum" ${meetingSummarizing ? "disabled" : ""}>${meetingSummarizing ? t("meetSummarizing") : t("meetSummarize")}</button><button class="glass-pill-btn" id="btn-meet-md">${t("meetExportMd")}</button></div></div>${sel.summary ? `<div style="padding:12px; border-radius:10px; background:var(--turquoise-soft); margin-bottom:14px;"><div class="row-flex" style="justify-content:space-between; margin-bottom:6px;"><strong style="color:var(--turquoise); font-size:12px;">${t("meetSummaryHead")}</strong><button class="icon-bare-btn copy-hover" id="btn-meet-speak">${ICONS.speakerBtn}</button></div><div class="selectable" style="white-space:pre-wrap; line-height:1.7;">${sel.summary}</div></div>` : ""}<div style="max-height:360px; overflow-y:auto;">${segsHtml}</div></div></div>`;
            const rOpen = detailSide.querySelector("#btn-meet-rename-open");
      if (rOpen) rOpen.onclick = () => { renamingMeetingId = sel.id; renderMainPage(); };
      const rSave = detailSide.querySelector("#btn-meet-rename-save");
      if (rSave) rSave.onclick = async () => {
        const val = detailSide.querySelector("#meet-rename-in").value.trim();
        if (!val) return;
        meetingsList = await GoftarAPI.renameMeeting(sel.id, val);
        renamingMeetingId = null;
        renderMainPage();
      };
      detailSide.querySelector("#btn-meet-sum").onclick = async () => { meetingSummarizing = true; renderMainPage(); try { await GoftarAPI.summarizeMeeting(sel.id); meetingsList = await GoftarAPI.getMeetings(); } catch (e) { showNotice(String(e)); } finally { meetingSummarizing = false; renderMainPage(); } };
      detailSide.querySelector("#btn-meet-md").onclick = async () => { try { const p = await GoftarAPI.exportMeetingMd(sel.id); showNotice(`${t("mediaSavedAt")}\n${p}`); } catch (e) { showNotice(String(e)); } };
      const spk = detailSide.querySelector("#btn-meet-speak"); if (spk) spk.onclick = () => GoftarAPI.speakText(sel.summary).catch((e) => showNotice(String(e)));
    } else { detailSide.innerHTML = ICONS.shamsehWatermark; }
  }
  return wrap;
}

function renderSettingsFullPage() {
  const wrap = document.createElement("div");
  wrap.innerHTML = `
    <div class="settings-full-tabs">
      <div class="settings-h-tabs" id="sf-tabs"></div>
      <div class="search-box" style="max-width:230px;">${ICONS.search}<input id="sf-search" type="text" placeholder="${t("searchSettingsPh")}" value="${settingsSearchQuery}" /></div>
    </div>
    <div id="sf-body"></div>
  `;
  const tabsEl = wrap.querySelector("#sf-tabs"); const bodyEl = wrap.querySelector("#sf-body");
  [{ id: "general", label: t("tabGeneral") }, { id: "audio", label: t("tabAudio") }, { id: "output", label: t("tabOutput") }, { id: "labs", label: t("tabLabs") }, { id: "history", label: t("tabHistory") }].forEach((tb) => {
    const b = document.createElement("button"); b.className = `settings-h-tab ${activeSettingsTab === tb.id ? "active" : ""}`; b.textContent = tb.label;
    b.onclick = () => { activeSettingsTab = tb.id; renderMainPage(); }; tabsEl.appendChild(b);
  });

  let contentNode;
  if (activeSettingsTab === "general") contentNode = renderSettingsGeneral();
  else if (activeSettingsTab === "audio") contentNode = renderSettingsAudio();
  else if (activeSettingsTab === "output") contentNode = renderSettingsOutput();
  else if (activeSettingsTab === "labs") contentNode = renderSettingsLabs();
  else contentNode = renderSettingsHistory();

  if (settingsSearchQuery.trim()) {
    const q = settingsSearchQuery.trim().toLowerCase();
    contentNode.querySelectorAll(".setting-row").forEach((r) => { if (!r.textContent.toLowerCase().includes(q)) r.style.opacity = "0.25"; });
  }
  bodyEl.appendChild(contentNode);

  const sIn = wrap.querySelector("#sf-search");
  sIn.oninput = () => { settingsSearchQuery = sIn.value; renderMainPage(); const nx = document.getElementById("sf-search"); if (nx) { nx.focus(); nx.setSelectionRange(settingsSearchQuery.length, settingsSearchQuery.length); } };
  return wrap;
}

function renderSettingsGeneral() {
  const wrap = document.createElement("div");
  wrap.appendChild(makeSectionBar(t("statusSection"), t("statusSideHint")));
  const statusPanel = document.createElement("div"); statusPanel.className = "panel";
  const enabled = config.system_enabled ?? true;
  const masterRow = document.createElement("div"); masterRow.className = "setting-row";
  masterRow.innerHTML = `<div class="setting-lead"><span style="width:8px; height:8px; border-radius:50%; background:${enabled ? "var(--turquoise)" : "var(--danger)"}; display:inline-block;"></span><div class="setting-meta"><span class="setting-label" style="font-weight:600;">${enabled ? t("statusEnabled") : t("statusDisabled")}</span><span class="setting-sub">${enabled ? `${t("statusReadySub")} · ${config.hotkey}` : t("statusDisabledSub")}</span></div></div>`;
  const toggleSysBtn = document.createElement("button"); toggleSysBtn.className = enabled ? "glass-pill-btn" : "glass-pill-btn turquoise"; toggleSysBtn.textContent = enabled ? t("btnDisable") : t("btnEnable");
  toggleSysBtn.onclick = async () => { config.system_enabled = !enabled; await persistConfig(); renderMainPage(); };
  masterRow.appendChild(toggleSysBtn); statusPanel.appendChild(masterRow);

  statusPanel.appendChild(makeModalRow(t("hotkeyMode"), t("hotkeyModeSub"), config.hotkey_mode === "hold" ? t("modeHold") : t("modeToggle"), ICONS.rHand, "", () => {
    openPickerModal(t("hotkeyMode"), [{ value: "hold", label: t("modeHold") }, { value: "toggle", label: t("modeToggle") }], config.hotkey_mode || "hold", async (val) => { config.hotkey_mode = val; await persistConfig(); renderMainPage(); });
  }));

  const recentList = (config.recent_models && config.recent_models.length ? config.recent_models : ["ggml-taraneh-wbase-q8_0.bin", "ggml-taraneh-wmedium-q5_0.bin", "ggml-taraneh-wlarge-q5_0.bin"]).slice(0, 3);
  if (!recentList.includes(config.model_name)) { recentList.unshift(config.model_name); recentList.length = Math.min(3, recentList.length); }
  const modelOpts = recentList.map((id) => { const m = modelDisplayMeta(id); return { value: id, label: m.variant ? `${m.family} · ${m.variant}` : m.family }; });
  statusPanel.appendChild(makePopoverRow(t("speechModel"), t("speechModelSub"), modelOpts, config.model_name, false, ICONS.rBrain, async (val) => { config.model_name = val; await persistConfig(); renderMainPage(); }));

  const presets = [
    { value: "AltRight|hold", label: "AltRight · Hold" }, { value: "AltLeft|hold", label: "AltLeft · Hold" },
    { value: "Ctrl+Slash|toggle", label: "Ctrl + / · Toggle" }, { value: "Ctrl+Alt+Space|toggle", label: "Ctrl + Alt + Space · Toggle" },
    { value: "Alt+Shift+Space|toggle", label: "Shift + Alt + Space · Toggle" }, { value: "F9|toggle", label: "F9 · Toggle" },
  ];
  statusPanel.appendChild(makeModalRow(t("quickPresets"), t("quickPresetsSub"), config.hotkey, ICONS.rKeyboard, "", () => {
    openPickerModal(t("quickPresets"), presets, `${config.hotkey}|${config.hotkey_mode}`, async (val) => { const [hk, md] = val.split("|"); config.hotkey = hk; config.hotkey_mode = md; syncCustomFromConfig(); await persistConfig(); renderMainPage(); });
  }));

  const customRow = document.createElement("div"); customRow.className = "setting-row";
  customRow.innerHTML = `<div class="setting-lead">${ICONS.rSliders}<div class="setting-meta"><span class="setting-label">${t("customCombo")}</span><span class="setting-sub">${t("customComboSub")}</span></div></div>`;
  const customControls = document.createElement("div"); customControls.className = "row-flex";
  const dock = document.createElement("div"); dock.className = "keycap-dock";
  [{ key: "ctrl", label: "Ctrl" }, { key: "alt", label: "Alt" }, { key: "shift", label: "Shift" }].forEach((m) => {
    const kbtn = document.createElement("button"); kbtn.className = `keycap-btn ${customMods[m.key] ? "active" : ""}`; kbtn.textContent = m.label;
    kbtn.onclick = () => { customMods[m.key] = !customMods[m.key]; kbtn.classList.toggle("active", customMods[m.key]); };
    dock.appendChild(kbtn);
  });
  const mainKeyOptions = [{ value: "", label: t("onlyMods") }, { value: "Space", label: "Space" }, { value: "Slash", label: "/" }, { value: "Period", label: "." }, { value: "Comma", label: "," }, { value: "Semicolon", label: ";" }, { value: "F8", label: "F8" }, { value: "F9", label: "F9" }, { value: "F10", label: "F10" }, { value: "KeyG", label: "G" }, { value: "KeyZ", label: "Z" }];
  const activeKeyObj = mainKeyOptions.find((k) => k.value === customMainKey) || mainKeyOptions[0];
  const mainKeyTrigger = document.createElement("button"); mainKeyTrigger.className = "picker-trigger"; mainKeyTrigger.innerHTML = `<span>${activeKeyObj.label}</span>${sideChevron()}`;
  mainKeyTrigger.onclick = () => openPickerModal(t("pickKeyTitle"), mainKeyOptions, customMainKey, async (val) => { customMainKey = val; renderMainPage(); });
  const applyBtn = document.createElement("button"); applyBtn.className = "glass-pill-btn"; applyBtn.textContent = t("apply");
  applyBtn.onclick = async () => {
    const mods = []; if (customMods.ctrl) mods.push("Ctrl"); if (customMods.alt) mods.push("Alt"); if (customMods.shift) mods.push("Shift");
    if (!mods.length && !customMainKey) return;
    config.hotkey = customMainKey ? [...mods, customMainKey].join("+") : mods.join("+");
    await persistConfig(); renderMainPage();
  };
  customControls.appendChild(dock); customControls.appendChild(mainKeyTrigger); customControls.appendChild(applyBtn); customRow.appendChild(customControls); statusPanel.appendChild(customRow);
  wrap.appendChild(statusPanel);

  wrap.appendChild(makeSectionBar(t("appSysSection"), t("audioSideHint")));
  const sysPanel = document.createElement("div"); sysPanel.className = "panel";
  sysPanel.appendChild(makeToggleRow(t("autostart"), t("autostartSub"), autostartEnabled, ICONS.rPower, async (val, inp) => { autostartEnabled = await GoftarAPI.setAutostart(val); inp.checked = autostartEnabled; }));
  sysPanel.appendChild(makePopoverRow(t("uiLang"), t("langSub"), [{ value: "system", label: t("langSystem") }, { value: "fa", label: "فارسی" }, { value: "en", label: "English" }], config.ui_language || "system", false, ICONS.rGlobe, async (val) => { config.ui_language = val; await persistConfig(); renderMainPage(); }));
  sysPanel.appendChild(makePopoverRow(t("uiTheme"), t("themeSub"), [{ value: "dark", label: t("themeDark") }, { value: "light", label: t("themeLight") }], config.ui_theme || "dark", false, ICONS.rSun, async (val) => { config.ui_theme = val; await persistConfig(); renderMainPage(); }));
  sysPanel.appendChild(makePopoverRow(t("hudPos"), t("hudPosSub"), [{ value: "bottom", label: t("hudBottom") }, { value: "top", label: t("hudTop") }], config.hud_position || "bottom", false, ICONS.rDot, async (val) => { config.hud_position = val; await persistConfig(); }));
  sysPanel.appendChild(makeToggleRow(t("autoUpdate"), t("autoUpdateSub"), config.auto_check_updates ?? true, ICONS.rCloud, async (val) => { config.auto_check_updates = val; await persistConfig(); }));

  const checkUpdRow = document.createElement("div"); checkUpdRow.className = "setting-row";
  checkUpdRow.innerHTML = `<div class="setting-lead">${ICONS.rCloud}<div class="setting-meta"><span class="setting-label">GitHub Releases</span><span class="setting-sub">${updateStatusText || "v0.6.1-beta"}</span></div></div>`;
  const checkUpdBtn = document.createElement("button"); checkUpdBtn.className = "glass-pill-btn"; checkUpdBtn.textContent = t("checkUpdateBtn");
  checkUpdBtn.onclick = async () => { updateStatusText = t("checkingUpdate"); renderMainPage(); try { const info = await GoftarAPI.checkForUpdates(); if (info.has_update) { updateStatusText = info.latest_version; openUpdateModal(info); } else { updateStatusText = t("upToDate"); } } catch (e) { updateStatusText = String(e); } renderMainPage(); };
  checkUpdRow.appendChild(checkUpdBtn); sysPanel.appendChild(checkUpdRow);
  wrap.appendChild(sysPanel);
  return wrap;
}

function renderSettingsAudio() {
  const wrap = document.createElement("div");
  wrap.appendChild(makeSectionBar(t("audioSection"), t("audioOnlyHint")));
  const p = document.createElement("div"); p.className = "panel";
  p.appendChild(makeModalRow(t("micLabel"), t("micSub"), config.input_device || t("sysDefault"), ICONS.rMic, ICONS.micSmall, () => {
    openPickerModal(t("micLabel"), [{ value: "", label: t("sysDefault") }, ...mics.map((m) => ({ value: m, label: m }))], config.input_device || "", async (val) => { config.input_device = val || null; await persistConfig(); renderMainPage(); });
  }));
  p.appendChild(makeToggleRow(t("micActiveLabel"), t("micActiveSub"), config.mic_enabled ?? true, ICONS.rMicOff, async (val) => { config.mic_enabled = val; await persistConfig(); }));
  p.appendChild(makePopoverRow(t("audioActionLabel"), t("audioActionSub"), [{ value: "none", label: t("actNone") }, { value: "mute", label: t("actMute") }, { value: "pause", label: t("actPause") }, { value: "duck", label: t("actDuck") }], config.dictation_audio_action || "none", false, ICONS.rVolume, async (val) => { config.dictation_audio_action = val; await persistConfig(); renderMainPage(); }));
  p.appendChild(makePopoverRow(t("soundPresetLabel"), t("soundPresetSub"), [{ value: "soft_pop", label: t("sndSoftPop") }, { value: "crystal", label: t("sndCrystal") }, { value: "click", label: t("sndClick") }, { value: "warm_synth", label: t("sndWarm") }], config.sound_preset || "soft_pop", false, ICONS.rBell, async (val) => { config.sound_preset = val; await persistConfig(); const vol = (config.sound_volume ?? 50) > 0 ? config.sound_volume : 50; GoftarAPI.previewSound(val, vol); renderMainPage(); }));
  p.appendChild(makePopoverRow(t("soundVolLabel"), t("soundVolSub"), [{ value: "0", label: t("volOff") }, { value: "50", label: t("vol50") }, { value: "100", label: t("vol100") }], String(config.sound_volume ?? 50), false, ICONS.rGauge, async (val) => { const v = parseInt(val, 10) || 0; config.sound_volume = v; await persistConfig(); if (v > 0) GoftarAPI.previewSound(config.sound_preset || "soft_pop", v); renderMainPage(); }));
  wrap.appendChild(p);
  return wrap;
}

function renderSettingsOutput() {
  const wrap = document.createElement("div");
  wrap.appendChild(makeSectionBar(t("smartRulesHead"), t("smartRulesSideHint")));
  const rules = document.createElement("div"); rules.className = "panel";
  rules.appendChild(makeToggleRow(t("ruleSpokenPunct"), t("ruleSpokenPunctSub"), config.spoken_punctuation ?? true, ICONS.rMic, async (v) => { config.spoken_punctuation = v; await persistConfig(); }));
  rules.appendChild(makeToggleRow(t("ruleSelfCorrect"), t("ruleSelfCorrectSub"), config.self_correction ?? true, ICONS.rScissors, async (v) => { config.self_correction = v; await persistConfig(); }));
  rules.appendChild(makeToggleRow(t("ruleSpell"), t("ruleSpellSub"), config.spell_check ?? true, ICONS.rSpell, async (v) => { config.spell_check = v; await persistConfig(); }));
  rules.appendChild(makeToggleRow(t("ruleZwnj"), t("ruleZwnjSub"), config.normalize_half_space, ICONS.rSliders, async (v) => { config.normalize_half_space = v; await persistConfig(); }));
  rules.appendChild(makeToggleRow(t("ruleNumbers"), t("ruleNumbersSub"), config.convert_numbers, ICONS.rHash, async (v) => { config.convert_numbers = v; await persistConfig(); }));
  rules.appendChild(makeToggleRow(t("ruleTech"), t("ruleTechSub"), config.english_tech_terms, ICONS.rCode, async (v) => { config.english_tech_terms = v; await persistConfig(); }));
  const l4Modes = [{ value: "off", label: t("l4Off") }, { value: "cleanup", label: t("l4Cleanup") }, { value: "formal", label: t("l4Formal") }, { value: "pure_persian", label: t("l4PurePersian") }, { value: "developer", label: t("l4Dev") }, { value: "custom", label: t("l4Custom") }];
  const curL4 = config.layer4_enabled ? (config.layer4_mode || "cleanup") : "off";
  rules.appendChild(makeModalRow(t("l4ModeLabel"), t("l4ModeSub"), (l4Modes.find((m) => m.value === curL4) || l4Modes[0]).label, ICONS.rSparkles, "", () => {
    openPickerModal(t("l4ModeLabel"), l4Modes, curL4, async (val) => { if (val === "off") config.layer4_enabled = false; else { config.layer4_enabled = true; config.layer4_mode = val; } await persistConfig(); renderMainPage(); });
  }));
  rules.appendChild(makeToggleRow(t("rulePaste"), t("rulePasteSub"), config.auto_paste, ICONS.rKeyboard, async (v) => { config.auto_paste = v; await persistConfig(); }));
  wrap.appendChild(rules);

  wrap.appendChild(makeSectionBar(t("dictHead"), t("dictSideHint")));
  const dictPanel = document.createElement("div"); dictPanel.className = "panel";
  dictPanel.innerHTML = `<div class="setting-row"><span class="setting-lead">${ICONS.rType}<span class="setting-sub">${t("dictHead")}</span></span><button class="glass-pill-btn turquoise" id="btn-open-dict-modal">${t("addRule")}</button></div><div id="dict-rows"></div>`;
  const dictRows = dictPanel.querySelector("#dict-rows");
  config.custom_terms.forEach((term, idx) => {
    const r = document.createElement("div"); r.className = "setting-row";
    r.innerHTML = `<span>${term.from} ← <strong style="color:var(--ice); direction:ltr; display:inline-block;">${term.to}</strong></span>`;
    const del = document.createElement("button"); del.className = "icon-bare-btn del-hover"; del.innerHTML = ICONS.trash;
    del.onclick = async () => { config.custom_terms.splice(idx, 1); await persistConfig(); renderMainPage(); };
    r.appendChild(del); dictRows.appendChild(r);
  });
  dictPanel.querySelector("#btn-open-dict-modal").onclick = () => { document.getElementById("modal-from").value = ""; document.getElementById("modal-to").value = ""; dictModal.classList.add("open"); };
  wrap.appendChild(dictPanel);

  wrap.appendChild(makeSectionBar(t("ppEditorHead"), t("ppEditorHint")));
  const ppPanel = document.createElement("div"); ppPanel.className = "panel";
  ppPanel.innerHTML = `
    <div class="panel-head"><div class="row-flex"><button class="glass-pill-btn ${ppReviewMode ? "turquoise" : ""}" id="btn-pp-review">${t("ppModeReview")}</button><button class="glass-pill-btn ${!ppReviewMode ? "turquoise" : ""}" id="btn-pp-edit">${t("ppModeEdit")}</button><span class="ver-tag" id="pp-count-badge">0</span></div><div class="row-flex"><button class="glass-pill-btn" id="btn-pp-replace-all">${t("ppReplaceAll")}</button><button class="glass-pill-btn" id="btn-pp-l4">${t("l4TestBtn")}</button><button class="glass-pill-btn turquoise" id="btn-pp-copy">${t("copy")}</button></div></div>
    <div style="padding:12px 15px;" id="pp-body-slot"></div>
  `;
  const ppBody = ppPanel.querySelector("#pp-body-slot"); const countBadge = ppPanel.querySelector("#pp-count-badge");
  async function refreshEquiv() {
    ppSpans = await GoftarAPI.analyzePurePersian(ppDraft);
    countBadge.textContent = `${ppSpans.filter((s) => s.suggestions && s.suggestions.length).length} ${t("ppCountWords")}`;
    if (!ppReviewMode) {
      ppBody.innerHTML = `<textarea class="control-textarea" id="pp-raw-area" rows="4">${ppDraft}</textarea>`;
      ppBody.querySelector("#pp-raw-area").oninput = (e) => { ppDraft = e.target.value; };
    } else {
      const canvas = document.createElement("div"); canvas.className = "equiv-canvas selectable";
      ppSpans.forEach((sp, idx) => {
        if (sp.suggestions && sp.suggestions.length) {
          const w = document.createElement("span"); w.className = "equiv-word"; w.textContent = sp.text;
          w.onclick = (ev) => {
            ev.stopPropagation(); const rect = w.getBoundingClientRect(); equivPop.innerHTML = "";
            sp.suggestions.forEach((alt) => {
              const b = document.createElement("button"); b.className = "popover-item"; b.textContent = alt;
              b.onclick = () => { ppSpans[idx].text = alt; ppSpans[idx].suggestions = []; ppDraft = ppSpans.map((x) => x.text).join(""); equivPop.classList.remove("open"); refreshEquiv(); };
              equivPop.appendChild(b);
            });
            const kb = document.createElement("button"); kb.className = "popover-item"; kb.style.opacity = "0.65"; kb.textContent = t("ppKeepOrig");
            kb.onclick = () => { ppSpans[idx].suggestions = []; equivPop.classList.remove("open"); refreshEquiv(); };
            equivPop.appendChild(kb);
            equivPop.style.left = `${Math.min(window.innerWidth - 180, Math.max(10, rect.left))}px`;
            equivPop.style.top = `${Math.min(window.innerHeight - 160, rect.bottom + 6)}px`;
            equivPop.classList.add("open");
          };
          canvas.appendChild(w);
        } else { canvas.appendChild(document.createTextNode(sp.text)); }
      });
      ppBody.innerHTML = ""; ppBody.appendChild(canvas);
    }
  }
  ppPanel.querySelector("#btn-pp-review").onclick = () => { ppReviewMode = true; renderMainPage(); };
  ppPanel.querySelector("#btn-pp-edit").onclick = () => { ppReviewMode = false; renderMainPage(); };
  ppPanel.querySelector("#btn-pp-replace-all").onclick = () => { ppDraft = ppSpans.map((s) => (s.suggestions && s.suggestions.length ? s.suggestions[0] : s.text)).join(""); ppReviewMode = true; refreshEquiv(); };
  ppPanel.querySelector("#btn-pp-l4").onclick = async () => { try { ppDraft = await GoftarAPI.previewLayer4(ppDraft); ppReviewMode = true; await refreshEquiv(); } catch (e) { showNotice(String(e)); } };
  ppPanel.querySelector("#btn-pp-copy").onclick = () => GoftarAPI.copyText(ppDraft);
  refreshEquiv();
  wrap.appendChild(ppPanel);
  return wrap;
}

function renderSettingsLabs() {
  const wrap = document.createElement("div");
  const tierKey = hwInfo?.recommendation_reason === "strong" ? "tierStrong" : hwInfo?.recommendation_reason === "balanced" ? "tierBalanced" : "tierLight";
  const recMeta = modelDisplayMeta(hwInfo?.recommended_model || "");
  const curMeta = modelDisplayMeta(config.model_name);

  wrap.appendChild(makeSectionBar(t("hwHead"), ""));
  const hwPanel = document.createElement("div"); hwPanel.className = "panel";
  hwPanel.innerHTML = `<div class="setting-row"><div class="setting-lead">${ICONS.rCpu}<div class="setting-meta"><span class="setting-label">${t(tierKey)}</span><span class="setting-sub">${t("tierRecPrefix")} ${recMeta.family} ${recMeta.variant}</span></div></div></div>`;
  hwPanel.appendChild(makeModalRow(t("modelsHead"), "", `${curMeta.family} · ${curMeta.variant}`, ICONS.rBrain, "", openModelsModal));

  const manualGpuOptions = (hwInfo?.gpus?.length ? hwInfo.gpus : [{ index: 0, name: "GPU 0", vram_mb: 0 }]).map((g) => ({ value: String(g.index), label: `${g.index} · ${g.name}`, sub: g.vram_mb ? `${g.vram_mb} MB VRAM` : "" }));
  const gpuOptions = [{ value: "-1", label: t("gpuAutoStrongest"), sub: manualGpuOptions.find((x) => x.value === String(hwInfo?.recommended_gpu_index ?? 0))?.label || "" }, ...manualGpuOptions];
  const curGpuVal = !config.gpu_user_override ? "-1" : String(config.gpu_device ?? 0);
  hwPanel.appendChild(makeModalRow(t("gpuDevice"), t("gpuSub"), (gpuOptions.find((g) => g.value === curGpuVal) || gpuOptions[0]).label, ICONS.rCpu, "", () => {
    openPickerModal(t("gpuDevice"), gpuOptions, curGpuVal, async (val) => {
      if (val === "-1") { config.gpu_user_override = false; config.use_gpu = true; config.gpu_device = hwInfo?.recommended_gpu_index ?? 0; }
      else { config.gpu_user_override = true; config.gpu_device = parseInt(val, 10) || 0; }
      await persistConfig(); renderMainPage();
    });
  }));
  hwPanel.appendChild(makeToggleRow(t("gpuEnable"), t("gpuEnableSub"), config.use_gpu, ICONS.rSparkles, async (val) => { config.gpu_user_override = true; config.use_gpu = val; await persistConfig(); }));
  wrap.appendChild(hwPanel);

  wrap.appendChild(makeSectionBar(t("layer4Head"), ""));
  const l4Panel = document.createElement("div"); l4Panel.className = "panel";
  l4Panel.appendChild(makeToggleRow(t("l4ModeLabel"), t("l4LocalSub"), config.layer4_enabled ?? false, ICONS.rSparkles, async (val) => { config.layer4_enabled = val; await persistConfig(); }));
  const providers = [
    { value: "builtin_llama", label: t("l4Builtin"), endpoint: "http://127.0.0.1:18432/v1/chat/completions", model: "qwen2.5-1.5b-instruct-q4_k_m.gguf" },
    { value: "ollama", label: t("l4Ollama"), endpoint: "http://127.0.0.1:11434/v1/chat/completions", model: "qwen2.5:1.5b" },
    { value: "gemini", label: t("l4Gemini"), endpoint: "", model: "gemini-2.5-flash" },
    { value: "openai_compat", label: t("l4OpenAiCompat"), endpoint: "https://api.x.ai/v1/chat/completions", model: "grok-3-mini" },
  ];
  const curProv = providers.find((p) => p.value === (config.layer4_provider || "ollama")) || providers[0];
  l4Panel.appendChild(makeModalRow(t("l4Provider"), "", curProv.label, ICONS.rCloud, "", () => {
    openPickerModal(t("l4Provider"), providers, curProv.value, async (val) => {
      const picked = providers.find((p) => p.value === val); config.layer4_provider = val;
      if (picked) { config.layer4_endpoint = picked.endpoint; config.layer4_model = picked.model; }
      l4StatusBadge = ""; l4StatusOk = null; await persistConfig(); renderMainPage();
    });
  }));

  if (config.layer4_provider === "builtin_llama") {
    const bRow = document.createElement("div"); bRow.className = "setting-row";
    const ready = llamaStatus && llamaStatus.engine_installed && llamaStatus.model_installed;
    bRow.innerHTML = `<div class="setting-lead">${ICONS.rCpu}<div class="setting-meta"><span class="setting-label">${t("l4Builtin")}</span><span class="setting-sub" id="llama-sub-txt">${llamaProgText || (ready ? t("l4BuiltinReady") : "Qwen2.5-1.5B")}</span></div></div>`;
    if (!ready) {
      const dlB = document.createElement("button"); dlB.className = "glass-pill-btn turquoise"; dlB.textContent = t("l4SetupBuiltin");
      dlB.onclick = async () => { dlB.disabled = true; try { await GoftarAPI.setupBuiltinLlama(); llamaStatus = await GoftarAPI.getBuiltinLlamaStatus(); llamaProgText = ""; } catch (err) { showNotice(String(err)); llamaProgText = ""; } renderMainPage(); };
      bRow.appendChild(dlB);
    }
    l4Panel.appendChild(bRow);
  }

  const modelRow = document.createElement("div"); modelRow.className = "setting-row";
  modelRow.innerHTML = `<div class="setting-lead">${ICONS.rBrain}<div class="setting-meta"><span class="setting-label">${t("l4Model")}</span></div></div>`;
  const mControls = document.createElement("div"); mControls.className = "row-flex";
  const mInput = document.createElement("input"); mInput.className = "control-input"; mInput.style.direction = "ltr"; mInput.value = config.layer4_model || "qwen2.5:1.5b";
  mInput.onchange = async () => { config.layer4_model = mInput.value.trim(); if (await persistConfig()) l4StatusBadge = t("l4Saved"); renderMainPage(); };
  mControls.appendChild(mInput);
  if ((config.layer4_provider || "ollama") === "ollama") {
    const scanBtn = document.createElement("button"); scanBtn.className = "glass-pill-btn"; scanBtn.textContent = t("l4DetectOllama");
    scanBtn.onclick = async () => {
      try { const found = await GoftarAPI.detectOllamaModels(); if (!found.length) { showNotice("Ollama model not found"); return; } openPickerModal(t("l4Model"), found.map((n) => ({ value: n, label: n })), config.layer4_model, async (v) => { config.layer4_model = v; await persistConfig(); renderMainPage(); }); }
      catch (err) { showNotice(String(err)); }
    };
    mControls.appendChild(scanBtn);
  }
  modelRow.appendChild(mControls); l4Panel.appendChild(modelRow);

  let epIn = null;
  if ((config.layer4_provider || "ollama") !== "gemini" && config.layer4_provider !== "builtin_llama") {
    const epRow = document.createElement("div"); epRow.className = "setting-row";
    epRow.innerHTML = `<div class="setting-lead">${ICONS.rGlobe}<div class="setting-meta"><span class="setting-label">${t("l4Endpoint")}</span></div></div>`;
    epIn = document.createElement("input"); epIn.className = "control-input"; epIn.style.width = "240px"; epIn.style.direction = "ltr"; epIn.value = config.layer4_endpoint || "";
    epIn.onchange = async () => { config.layer4_endpoint = epIn.value.trim(); if (await persistConfig()) l4StatusBadge = t("l4Saved"); renderMainPage(); };
    epRow.appendChild(epIn); l4Panel.appendChild(epRow);
  }

  let keyIn = null;
  if ((config.layer4_provider || "ollama") !== "ollama" && config.layer4_provider !== "builtin_llama") {
    const keyRow = document.createElement("div"); keyRow.className = "setting-row";
    keyRow.innerHTML = `<div class="setting-lead">${ICONS.rKey}<div class="setting-meta"><span class="setting-label">${t("l4ApiKey")}</span></div></div>`;
    keyIn = document.createElement("input"); keyIn.className = "control-input"; keyIn.type = "password"; keyIn.style.width = "240px"; keyIn.style.direction = "ltr"; keyIn.value = config.layer4_api_key || "";
    keyIn.onchange = async () => { config.layer4_api_key = keyIn.value.trim(); if (await persistConfig()) l4StatusBadge = t("l4Saved"); renderMainPage(); };
    keyRow.appendChild(keyIn); l4Panel.appendChild(keyRow);
  }

  const cpRow = document.createElement("div"); cpRow.className = "setting-row"; cpRow.style.flexDirection = "column"; cpRow.style.alignItems = "stretch";
  cpRow.innerHTML = `<span class="setting-lead" style="margin-bottom:6px;">${ICONS.rType}<span class="setting-label">${t("l4CustomPrompt")}</span></span>`;
  const cpArea = document.createElement("textarea"); cpArea.className = "control-textarea"; cpArea.rows = 2; cpArea.placeholder = t("l4CustomPromptPh"); cpArea.value = config.layer4_custom_prompt || "";
  cpArea.onchange = async () => { config.layer4_custom_prompt = cpArea.value; if (await persistConfig()) l4StatusBadge = t("l4Saved"); renderMainPage(); };
  cpRow.appendChild(cpArea); l4Panel.appendChild(cpRow);

  const testRow = document.createElement("div"); testRow.className = "setting-row";
  const statusColor = l4StatusOk === true ? "var(--turquoise)" : l4StatusOk === false ? "var(--danger)" : "var(--text-dim)";
  testRow.innerHTML = `<span class="setting-sub" style="color:${statusColor};">${l4StatusBadge || (config.layer4_api_key ? t("l4Saved") : "")}</span>`;
  const testBtn = document.createElement("button"); testBtn.className = "glass-pill-btn turquoise"; testBtn.textContent = t("l4SaveAndTest");
  testBtn.onclick = async () => {
    config.layer4_model = mInput.value.trim(); config.layer4_custom_prompt = cpArea.value;
    if (epIn) config.layer4_endpoint = epIn.value.trim(); if (keyIn) config.layer4_api_key = keyIn.value.trim();
    await persistConfig(); l4StatusOk = null; l4StatusBadge = t("l4Testing"); renderMainPage();
    try { const res = await GoftarAPI.testLayer4Connection(); l4StatusOk = res.ok; l4StatusBadge = res.ok ? `${t("l4Connected")} · ${res.latency_ms} ms` : res.message; if (!res.ok) showNotice(res.message); }
    catch (err) { l4StatusOk = false; l4StatusBadge = String(err); showNotice(String(err)); }
    renderMainPage();
  };
  testRow.appendChild(testBtn); l4Panel.appendChild(testRow);
  wrap.appendChild(l4Panel);
  return wrap;
}

function renderSettingsHistory() {
  const wrap = document.createElement("div");
  wrap.appendChild(makeSectionBar(t("histSection"), t("histSideHint")));
  const retPanel = document.createElement("div"); retPanel.className = "panel";
  retPanel.appendChild(makePopoverRow(t("histRetentionLabel"), t("histRetentionSub"), [
    { value: "off", label: t("retOff") }, { value: "24h", label: t("ret24h") }, { value: "7d", label: t("ret7d") },
    { value: "30d", label: t("ret30d") }, { value: "forever", label: t("retForever") },
  ], config.history_retention || "30d", false, ICONS.rClock, async (val) => { config.history_retention = val; await persistConfig(); historyItems = await GoftarAPI.getHistory(); renderMainPage(); }));
  wrap.appendChild(retPanel);

  const toolbar = document.createElement("div"); toolbar.className = "history-toolbar";
  toolbar.innerHTML = `<div class="search-box">${ICONS.search}<input id="hist-search" type="text" placeholder="${t("searchHistory")}" value="${historySearch}" /></div>${historyItems.length ? `<button class="icon-bare-btn del-hover" id="btn-clear-hist" title="${t("clearAll")}">${ICONS.trash}</button>` : ""}`;
  wrap.appendChild(toolbar);

  const q = historySearch.trim().toLowerCase();
  const filtered = q ? historyItems.filter((i) => i.text.toLowerCase().includes(q)) : historyItems;
  if (!filtered.length) {
    const empty = document.createElement("div"); empty.className = "panel"; empty.style.padding = "20px"; empty.style.textAlign = "center";
    empty.innerHTML = `<div style="font-size:12.5px; font-weight:500;">${t("emptyHistoryTitle")}</div><div class="setting-sub">${t("emptyHistorySub")}</div>`;
    wrap.appendChild(empty);
  } else {
    const panel = document.createElement("div"); panel.className = "panel";
    filtered.forEach((item) => {
      const row = document.createElement("div"); row.className = "hist-list-item";
      row.innerHTML = `<div class="selectable" style="white-space:pre-wrap; margin-bottom:6px;">${item.text}</div>`;
      const foot = document.createElement("div"); foot.className = "row-flex"; foot.style.justifyContent = "space-between";
      const time = new Date(item.timestamp_ms).toLocaleTimeString(effectiveLang() === "en" ? "en-US" : "fa-IR", { hour: "2-digit", minute: "2-digit" });
      const mInfo = modelDisplayMeta(item.model_name || config.model_name);
      foot.innerHTML = `<span class="setting-sub">${time} · ${mInfo.variant || mInfo.family} · ${item.duration_ms} ms</span>`;
      const acts = document.createElement("div"); acts.className = "row-flex";
      const sp = document.createElement("button"); sp.className = "icon-bare-btn copy-hover"; sp.innerHTML = ICONS.speakerBtn;
      sp.onclick = () => GoftarAPI.speakText(item.text).catch((e) => showNotice(String(e)));
      const ed = document.createElement("button"); ed.className = "icon-bare-btn copy-hover"; ed.title = t("ppSendEditor"); ed.innerHTML = ICONS.rType;
      ed.onclick = () => { ppDraft = item.text; ppReviewMode = true; activeSettingsTab = "output"; renderMainPage(); };
      const cp = document.createElement("button"); cp.className = "icon-bare-btn copy-hover"; cp.innerHTML = ICONS.clipboard;
      cp.onclick = async () => { await GoftarAPI.copyText(item.text); cp.classList.add("copy-done"); cp.innerHTML = ICONS.check; setTimeout(() => { cp.classList.remove("copy-done"); cp.innerHTML = ICONS.clipboard; }, 1200); };
      const dl = document.createElement("button"); dl.className = "icon-bare-btn del-hover"; dl.innerHTML = ICONS.trash;
      dl.onclick = () => GoftarAPI.deleteHistoryItem(item.id);
      acts.appendChild(sp); acts.appendChild(ed); acts.appendChild(cp); acts.appendChild(dl);
      foot.appendChild(acts); row.appendChild(foot); panel.appendChild(row);
    });
    wrap.appendChild(panel);
  }
  const clr = toolbar.querySelector("#btn-clear-hist"); if (clr) clr.onclick = () => GoftarAPI.clearHistory();
  const si = toolbar.querySelector("#hist-search");
  si.oninput = () => { historySearch = si.value; renderMainPage(); const n = document.getElementById("hist-search"); if (n) { n.focus(); n.setSelectionRange(historySearch.length, historySearch.length); } };
  return wrap;
}

function openWhatsNewModal() {
  const isEn = effectiveLang() === "en";
  const releases = [
    {
      ver: "v0.6.1-beta",
      date: isEn ? "Jan 1, 2027" : "۱۱ دی ۱۴۰۵",
      features: [
        { text: isEn ? "Compact rounded hero boxes with bold taglines & seamless Persepolis header" : "تکست‌باکس‌های گرد و جمع‌وجور با تیتر بزرگ و حاشیه پیوسته تخت‌جمشید", tab: "dictate", cta: isEn ? "Dictate" : "گفتار" },
        { text: isEn ? "Two-square Media workspace, Voice modal & meeting title renaming" : "طراحی دو مربعی رسانه، مودال تنظیمات خوانش و تغییر نام جلسات", tab: "media", cta: isEn ? "Media" : "رسانه" },
        { text: isEn ? "Full-page horizontal Settings view" : "صفحه کامل تنظیمات با تب‌های افقی", tab: "settings", cta: isEn ? "Settings" : "تنظیمات" },
      ],
    },
    {
      ver: "v0.6.0-beta",
      date: isEn ? "Dec 30, 2026" : "۹ دی ۱۴۰۵",
      features: [
        { text: isEn ? "New Obsidian-Teal palette, borderless window & Mana female Persian TTS" : "پالت رنگی جدید، پنجره بدون حاشیه، صدای زن مانا و رفع کرش amdvlk64", tab: "tts", cta: isEn ? "Voice" : "خوانش" },
      ],
    },
    {
      ver: "v0.5.0-beta",
      date: isEn ? "Dec 24, 2026" : "۳ دی ۱۴۰۵",
      features: [
        { text: isEn ? "Chrome Extension, YouTube/Media SRT & Meetings with WASAPI Loopback" : "اکستنشن کروم، تبدیل یوتیوب به SRT و جلسات با ضبط صدای سیستم", tab: "meetings", cta: isEn ? "Meetings" : "جلسات" },
      ],
    },
    {
      ver: "v0.4.0-beta",
      date: isEn ? "Dec 21, 2026" : "۱ دی ۱۴۰۵",
      features: [
        { text: isEn ? "Two-way Persian Voice: Offline Piper & Google Gemini TTS" : "گوینده فارسی آفلاین Piper و استودیویی Gemini TTS با خروجی WAV", tab: "tts", cta: null },
      ],
    },
    {
      ver: "v0.3.2-beta / v0.3.3-beta",
      date: isEn ? "Dec 20, 2026" : "۲۹ آذر ۱۴۰۵",
      features: [
        { text: isEn ? "Built-in llama.cpp + Qwen2.5, 35k MIT spell-checker, media Duck/Mute/Pause & cue sounds" : "موتور داخلی llama.cpp، املایاب ۳۵ هزار کلمه‌ای، کنترل مدیا و افکت‌های صوتی", tab: "settings", cta: null },
      ],
    },
    {
      ver: "v0.3.0-beta / v0.3.1-beta",
      date: isEn ? "Dec 19, 2026" : "۲۸ آذر ۱۴۰۵",
      features: [
        { text: isEn ? "Layer 4 AI Rewriter, NVIDIA FastConformer ONNX, Givia V3-Turbo & Pure Persian Editor" : "هوش مصنوعی لایه ۴، موتور FastConformer، توربو فارسی و ویرایشگر پارسی سره", tab: "settings", cta: null },
      ],
    },
    {
      ver: "v0.2.6-beta / v0.2.7-beta",
      date: isEn ? "Dec 17, 2026" : "۲۶ آذر ۱۴۰۵",
      features: [
        { text: isEn ? "Circular Dot-Matrix HUD, Vulkan GPU detection, History Inspector & Auto-Updater" : "HUD دایره‌ای ماتریس‌نقطه‌ای، تشخیص Vulkan، جزئیات تاریخچه و آپدیت خودکار", tab: null, cta: null },
      ],
    },
    {
      ver: "v0.1.5-beta / v0.1.6-beta",
      date: isEn ? "Dec 15, 2026" : "۲۴ آذر ۱۴۰۵",
      features: [
        { text: isEn ? "Single-key Hold-to-Talk, In-app Model Downloader, Decimals/Math & ZWNJ" : "ضبط با نگه‌داشتن کلید تکی Alt، دانلودر مدل، اعداد/ممیز و نیم‌فاصله خودکار", tab: null, cta: null },
      ],
    },
  ];
  whatsNewList.innerHTML = "";
  releases.forEach((rel) => {
    const box = document.createElement("div"); box.className = "wn-release";
    box.innerHTML = `<div class="row-flex" style="justify-content:space-between; margin-bottom:6px;"><span class="ver-tag">${rel.ver}</span><span class="setting-sub">${rel.date}</span></div>`;
    rel.features.forEach((f) => {
      const row = document.createElement("div"); row.className = "wn-feature-row"; row.innerHTML = `<span>• ${f.text}</span>`;
      if (f.tab) {
        const jump = document.createElement("button"); jump.className = "glass-pill-btn turquoise"; jump.style.padding = "3px 9px"; jump.style.fontSize = "10.5px"; jump.textContent = f.cta;
        jump.onclick = () => { whatsNewModal.classList.remove("open"); activeMainTab = f.tab; renderNav(); renderMainPage(); };
        row.appendChild(jump);
      }
      box.appendChild(row);
    });
    whatsNewList.appendChild(box);
  });
  whatsNewModal.classList.add("open");
}
function renderMainPage() {
  const titleMap = { dictate: t("navDictate"), tts: t("navTts"), media: t("navMedia"), meetings: t("navMeetings"), settings: t("navSettings") };
  document.getElementById("stage-page-title").textContent = titleMap[activeMainTab] || "";
  viewport.classList.toggle("no-pad", activeMainTab === "meetings");
  pageRoot.innerHTML = "";
  let node;
  if (activeMainTab === "dictate") node = renderDictateHome();
  else if (activeMainTab === "tts") node = renderTts();
  else if (activeMainTab === "media") node = renderMedia();
  else if (activeMainTab === "meetings") node = renderMeetings();
  else node = renderSettingsFullPage();
  pageRoot.appendChild(node);
  requestAnimationFrame(updateScrollFade);
}

document.getElementById("win-min").onclick = () => GoftarAPI.winMinimize();
document.getElementById("win-max").onclick = () => GoftarAPI.winToggleMaximize();
document.getElementById("win-close").onclick = () => GoftarAPI.winHide();
settingsBtn.onclick = () => { activeMainTab = "settings"; renderNav(); renderMainPage(); };

document.getElementById("btn-mm-close").onclick = () => modelsModal.classList.remove("open");
document.getElementById("btn-mm-open-dir").onclick = () => GoftarAPI.openModelsFolder();
document.getElementById("btn-mm-dl-cancel").onclick = () => { GoftarAPI.cancelDownload(); document.getElementById("mm-dl-box").style.display = "none"; };
modelsModal.onclick = (e) => { if (e.target === modelsModal) modelsModal.classList.remove("open"); };

document.getElementById("btn-whats-new").onclick = openWhatsNewModal;
document.getElementById("btn-wn-close").onclick = () => whatsNewModal.classList.remove("open");
document.getElementById("btn-wn-github").onclick = () => GoftarAPI.openReleases();
whatsNewModal.onclick = (e) => { if (e.target === whatsNewModal) whatsNewModal.classList.remove("open"); };

document.getElementById("btn-upd-close").onclick = () => updateModal.classList.remove("open");
document.getElementById("btn-upd-gh").onclick = () => GoftarAPI.openExternal(pendingUpdateInfo?.release_url || "https://github.com/benastronaut2009/Goftar/releases");
document.getElementById("btn-upd-install").onclick = async () => {
  if (!pendingUpdateInfo?.download_url) return;
  document.getElementById("upd-prog-box").style.display = "block"; document.getElementById("btn-upd-install").disabled = true;
  try { await GoftarAPI.installUpdate(pendingUpdateInfo.download_url); }
  catch (e) { document.getElementById("upd-prog-txt").textContent = String(e); document.getElementById("btn-upd-install").disabled = false; }
};
updateModal.onclick = (e) => { if (e.target === updateModal) updateModal.classList.remove("open"); };

document.getElementById("link-author").onclick = () => GoftarAPI.openExternal("https://github.com/benastronaut2009");
document.getElementById("link-gemini").onclick = () => GoftarAPI.openExternal("https://gemini.google.com/");
document.getElementById("btn-restart").onclick = () => GoftarAPI.restartApp();
document.getElementById("btn-quit").onclick = () => GoftarAPI.quitApp();
document.getElementById("btn-notice-ok").onclick = () => noticeModal.classList.remove("open");
noticeModal.onclick = (e) => { if (e.target === noticeModal) noticeModal.classList.remove("open"); };

document.getElementById("btn-modal-cancel").onclick = () => dictModal.classList.remove("open");
document.getElementById("btn-modal-save").onclick = async () => {
  const from = document.getElementById("modal-from").value.trim(); const to = document.getElementById("modal-to").value.trim();
  if (!from || !to) return;
  config.custom_terms.push({ from, to }); dictModal.classList.remove("open"); await persistConfig();
  if (activeMainTab === "settings") renderMainPage();
};
dictModal.onclick = (e) => { if (e.target === dictModal) dictModal.classList.remove("open"); };

document.getElementById("btn-tts-mod-close").onclick = () => ttsModal.classList.remove("open"); ttsModal.onclick = (e) => { if (e.target === ttsModal) ttsModal.classList.remove("open"); }; document.getElementById("btn-picker-close").onclick = () => pickerModal.classList.remove("open");
pickerModal.onclick = (e) => { if (e.target === pickerModal) pickerModal.classList.remove("open"); };
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    dictModal.classList.remove("open"); pickerModal.classList.remove("open"); modelsModal.classList.remove("open");
    whatsNewModal.classList.remove("open"); updateModal.classList.remove("open"); noticeModal.classList.remove("open");
    equivPop.classList.remove("open"); closeAllPopovers();
  }
});

GoftarAPI.onAudioLevel((lvl) => {
  lastAudioLevel = lvl || 0;
  if (isRecording) {
    const sel = recordingTarget === "tts" ? "#btn-tts-mic .hbar" : "#btn-hero-mic .hbar";
    const bars = document.querySelectorAll(sel);
    if (bars.length === 5) {
      const hs = [9 + lastAudioLevel * 15, 14 + lastAudioLevel * 14, 20 + lastAudioLevel * 10, 14 + lastAudioLevel * 14, 9 + lastAudioLevel * 15];
      bars.forEach((b, i) => { b.style.height = `${Math.round(hs[i])}px`; });
    }
  }
});

GoftarAPI.onLastTranscription((res) => {
  isRecording = false;
  if (res?.processed_text) {
    if (recordingTarget === "tts") {
      ttsTextDraft = ttsTextDraft ? `${ttsTextDraft} ${res.processed_text}` : res.processed_text;
    } else {
      heroTextDraft = res.processed_text;
      ppDraft = res.processed_text;
    }
  }
  recordingTarget = "dictate";
  renderMainPage();
});
GoftarAPI.onDictationCancelled(() => { isRecording = false; renderMainPage(); });
GoftarAPI.onHistoryUpdated((items) => {
  historyItems = items;
  if ((activeMainTab === "dictate" && homeMiniHistOpen) || (activeMainTab === "settings" && activeSettingsTab === "history")) renderMainPage();
});
GoftarAPI.onNativeFileDrop((filePath) => {
  if (!filePath) return;
  mediaSourceDraft = filePath;
  activeMainTab = "media";
  renderNav();
  renderMainPage();
});
GoftarAPI.onUpdateAvailable((info) => { updateStatusText = info.latest_version; openUpdateModal(info); });
GoftarAPI.onUpdateProgress((p) => {
  const bar = document.getElementById("upd-prog-bar"); const txt = document.getElementById("upd-prog-txt");
  if (bar && txt) { bar.value = p.percent; txt.textContent = `${(p.downloaded_bytes / (1024 * 1024)).toFixed(1)} MB · ${p.percent}%`; }
});
GoftarAPI.onExtensionTranscribeUrl((url) => {
  if (!url) return;
  mediaSourceDraft = url; activeMainTab = "media"; renderNav(); renderMainPage();
  const runBtn = document.getElementById("btn-media-run");
  if (runBtn && !mediaBusy) runBtn.click();
});
GoftarAPI.onMeetingAutoStarted(() => {
  meetingActive = true; meetingStartTime = Date.now(); liveSegments = [];
  activeMainTab = "meetings"; renderNav(); renderMainPage();
});
GoftarAPI.onMeetingSegment((seg) => {
  liveSegments.push(seg);
  if (activeMainTab === "meetings" && meetingActive) {
    const box = document.getElementById("live-meet-segs");
    if (box) {
      const div = document.createElement("div"); div.style.marginBottom = "8px";
      div.innerHTML = `<span class="ver-tag" style="margin-inline-end:6px;">${fmtOffset(seg.offset_ms)}</span>${seg.speaker ? `<strong style="color:var(--ice); margin-inline-end:6px;">${seg.speaker}:</strong>` : ""}<span class="selectable">${seg.text}</span>`;
      box.appendChild(div);
    }
  }
});
GoftarAPI.onMeetingsUpdated((items) => { meetingsList = items; if (activeMainTab === "meetings") renderMainPage(); });
GoftarAPI.onMediaProgress((p) => {
  mediaProg = { stage: p.stage, percent: p.percent };
  const bar = document.getElementById("media-prog-bar"); const txt = document.getElementById("media-prog-txt"); const sub = document.getElementById("media-tool-sub");
  if (bar) bar.value = p.percent; if (txt) txt.textContent = `${p.stage} · ${p.percent}%`; if (sub) sub.textContent = `${p.stage} · ${p.percent}%`;
});
GoftarAPI.onTtsState((st) => { ttsState = st; if (activeMainTab === "tts") renderMainPage(); });
GoftarAPI.onTtsDownloadProgress((p) => {
  const mb = (p.downloaded_bytes / (1024 * 1024)).toFixed(1); const tot = p.total_bytes ? (p.total_bytes / (1024 * 1024)).toFixed(1) : "?";
  ttsDlText = `${p.stage}: ${mb} / ${tot} MB · ${p.percent}%`;
  const el = document.getElementById("tts-dl-txt"); if (el) el.textContent = ttsDlText;
});
GoftarAPI.onDownloadProgress((p) => {
  const mbDone = (p.downloaded_bytes / (1024 * 1024)).toFixed(1); const mbTotal = p.total_bytes ? (p.total_bytes / (1024 * 1024)).toFixed(1) : "?";
  const bar = document.getElementById("mm-dl-bar"); const txt = document.getElementById("mm-dl-text"); const box = document.getElementById("mm-dl-box");
  if (box && bar && txt) { box.style.display = "block"; bar.value = p.percent; txt.textContent = `${p.model_name}: ${mbDone} / ${mbTotal} MB · ${p.percent}%`; }
});
GoftarAPI.onLlamaSetupProgress((p) => {
  const mb = (p.downloaded_bytes / (1024 * 1024)).toFixed(1); const tot = p.total_bytes ? (p.total_bytes / (1024 * 1024)).toFixed(1) : "?";
  llamaProgText = `${p.stage}: ${mb} / ${tot} MB · ${p.percent}%`;
  const el = document.getElementById("llama-sub-txt"); if (el) el.textContent = llamaProgText;
});

async function init() {
  const [models, micList, cfg, hw, cat, auto, hist, llSt, sysLoc, ttsSt, mTools, mList] = await Promise.all([
    GoftarAPI.listModels(), GoftarAPI.listMicrophones(), GoftarAPI.getConfig(), GoftarAPI.getHardware(),
    GoftarAPI.getModelCatalog(), GoftarAPI.getAutostart(), GoftarAPI.getHistory(), GoftarAPI.getBuiltinLlamaStatus(),
    GoftarAPI.getSystemLocale(), GoftarAPI.getTtsStatus(), GoftarAPI.getMediaToolsStatus(), GoftarAPI.getMeetings(),
  ]);
  installedModels = models; mics = micList; config = cfg; hwInfo = hw; catalog = cat;
  autostartEnabled = auto; historyItems = hist; llamaStatus = llSt; systemLocale = sysLoc || "en";
  ttsStatus = ttsSt; mediaTools = mTools; meetingsList = mList;

  syncCustomFromConfig();
  applyLocaleDirection();
  renderNav();
  renderMainPage();
}

init();
// غیرفعال کردن منوی راست‌کلیک و کلیدهای مرورگر Edge برای حس کاملاً بومی
window.addEventListener("contextmenu", (e) => e.preventDefault());
window.addEventListener("keydown", (e) => {
  if (
    e.key === "F5" ||
    e.key === "F12" ||
    (e.ctrlKey && ["r", "R", "p", "P", "s", "S", "u", "U", "f", "F"].includes(e.key))
  ) {
    e.preventDefault();
  }
});