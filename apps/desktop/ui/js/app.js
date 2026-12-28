import { GoftarAPI } from "./api.js";
import { ICONS, TEXT } from "./i18n.js";

let activeTab = "general";
let config = null;
let hwInfo = null;
let installedModels = [];
let catalog = [];
let mics = [];
let historyItems = [];
let selectedHistoryId = null;
let showRawInDetail = false;
let autostartEnabled = false;
let isRecording = false;
let lastResult = null;
let historySearch = "";
let dlProgressState = null;
let systemLocale = "en";
let updateStatusText = "";
let pendingUpdateInfo = null;
let l4StatusBadge = "";
let l4StatusOk = null;
let llamaStatus = null;
let llamaProgText = "";
let ttsStatus = null;
let ttsState = "idle";
let ttsTextDraft = "سلام! من گفتار هستم و اکنون می‌توانم متن‌های فارسی را با صدای طبیعی بخوانم.";
let ttsDlText = "";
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
let pendingHighlightId = null;

let customMods = { ctrl: false, alt: false, shift: false };
let customMainKey = "";

const appShell = document.getElementById("app-shell");
const viewport = document.getElementById("scroll-viewport");
const pageRoot = document.getElementById("page-root");
const navEl = document.getElementById("sidebar-nav");
const dictModal = document.getElementById("dict-modal");
const pickerModal = document.getElementById("picker-modal");
const pickerTitle = document.getElementById("picker-modal-title");
const pickerList = document.getElementById("picker-modal-list");
const modelsModal = document.getElementById("models-modal");
const modelsStrip = document.getElementById("models-cards-strip");
const whatsNewModal = document.getElementById("whatsnew-modal");
const whatsNewList = document.getElementById("whatsnew-list");
const updateModal = document.getElementById("update-modal");
const noticeModal = document.getElementById("notice-modal");
const searchIn = document.getElementById("sidebar-search-in");
const searchResEl = document.getElementById("sidebar-search-results");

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
  const strokeCol = theme === "light" ? "#0f172a" : "#ffffff";
  const frieze = encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" width="56" height="44" viewBox="0 0 56 44" fill="none" stroke="${strokeCol}" stroke-width="0.9"><path d="M0 22L14 8L28 22L14 36Z M28 22L42 8L56 22L42 36Z"/><path d="M14 14L22 22L14 30L6 22Z M42 14L50 22L42 30L34 22Z"/><circle cx="28" cy="22" r="2"/></svg>`
  );
  document.getElementById("stage-frieze").style.backgroundImage = `url("data:image/svg+xml,${frieze}")`;
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    el.textContent = t(el.dataset.i18n);
  });
  document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => {
    el.placeholder = t(el.dataset.i18nPlaceholder);
  });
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
  if (!e.target.closest(".sidebar-search-wrap")) searchResEl.classList.remove("open");
});

// فهرست تمام بخش‌ها برای جستجوی سریع از سایدبار + هاله فیروزه‌ای بیرون‌تاب
function getSearchIndex() {
  return [
    { id: "row-status", tab: "general", title: t("statusSection"), kw: "status enable disable فعال غیرفعال" },
    { id: "row-hk-mode", tab: "general", title: t("hotkeyMode"), kw: "trigger hold toggle mode کلید حالت" },
    { id: "row-model", tab: "general", title: t("speechModel"), kw: "speech model taraneh مدل ترانه" },
    { id: "row-presets", tab: "general", title: t("quickPresets"), kw: "shortcut preset alt ctrl کلید میانبر" },
    { id: "row-custom-hk", tab: "general", title: t("customCombo"), kw: "custom shortcut key ترکیب کلید" },
    { id: "row-mic", tab: "general", title: t("micLabel"), kw: "microphone input mic میکروفون ورودی" },
    { id: "row-mic-active", tab: "general", title: t("micActiveLabel"), kw: "mute mic off on قطع میکروفون" },
    { id: "row-audio-act", tab: "general", title: t("audioActionLabel"), kw: "mute pause duck media مدیا صدا" },
    { id: "row-cue-preset", tab: "general", title: t("soundPresetLabel"), kw: "cue sound chime pop زنگ صدا افکت" },
    { id: "row-cue-vol", tab: "general", title: t("soundVolLabel"), kw: "volume 50 100 ولوم بلندی صدا" },
    { id: "row-hist-ret", tab: "general", title: t("histRetentionLabel"), kw: "history retention delete تاریخچه نگهداری" },
    { id: "row-autostart", tab: "general", title: t("autostart"), kw: "autostart login windows اجرا خودکار ویندوز" },
    { id: "row-lang", tab: "general", title: t("uiLang"), kw: "language persian english زبان فارسی" },
    { id: "row-theme", tab: "general", title: t("uiTheme"), kw: "theme dark light appearance پوسته تیره روشن" },
    { id: "row-hud-pos", tab: "general", title: t("hudPos"), kw: "hud position top bottom موقعیت دایره" },
    { id: "row-gpu-dev", tab: "general", title: t("gpuDevice"), kw: "gpu vulkan nvidia rtx کارت گرافیک" },
    { id: "row-auto-upd", tab: "general", title: t("autoUpdate"), kw: "update github آپدیت" },
    { id: "row-auto-punct", tab: "output", title: t("ruleAutoPunct"), kw: "punctuation comma question نقطه‌گذاری ویرگول" },
    { id: "row-spell", tab: "output", title: t("ruleSpell"), kw: "spell check homophone املایاب لایه ۳" },
    { id: "row-zwnj", tab: "output", title: t("ruleZwnj"), kw: "half space zwnj نیم‌فاصله" },
    { id: "row-numbers", tab: "output", title: t("ruleNumbers"), kw: "numbers math decimal اعداد ممیز" },
    { id: "row-tech", tab: "output", title: t("ruleTech"), kw: "tech english code انگلیسی فنی" },
    { id: "row-l4-mode", tab: "output", title: t("l4ModeLabel"), kw: "layer 4 ai rewrite formal لایه ۴ رسمی پارسی" },
    { id: "row-dict", tab: "output", title: t("dictHead"), kw: "dictionary custom دیکشنری شخصی" },
    { id: "row-tts", tab: "tts", title: t("ttsSection"), kw: "tts piper gemini voice گوینده متن به صدا" },
    { id: "row-media", tab: "media", title: t("mediaSection"), kw: "media video mp4 srt youtube رسانه زیرنویس یوتیوب" },
    { id: "row-meet-auto", tab: "meetings", title: t("meetAutoDetectLabel"), kw: "meeting chrome discord call تماس جلسه" },
    { id: "row-labs-models", tab: "labs", title: t("modelsHead"), kw: "models download taraneh fastconformer مدل دانلود" },
    { id: "row-l4-cfg", tab: "labs", title: t("layer4Head"), kw: "llama qwen ollama gemini grok api هوش مصنوعی" },
  ];
}

function jumpAndHighlight(tab, rowId) {
  searchResEl.classList.remove("open");
  searchIn.value = "";
  pendingHighlightId = rowId;
  activeTab = tab;
  renderNav();
  renderPage();
}

searchIn.oninput = () => {
  const q = searchIn.value.trim().toLowerCase();
  if (!q) {
    searchResEl.classList.remove("open");
    return;
  }
  const matches = getSearchIndex().filter(
    (item) => item.title.toLowerCase().includes(q) || item.kw.toLowerCase().includes(q)
  );
  searchResEl.innerHTML = "";
  if (!matches.length) {
    searchResEl.classList.remove("open");
    return;
  }
  matches.slice(0, 8).forEach((m) => {
    const btn = document.createElement("button");
    btn.className = "popover-item";
    btn.textContent = m.title;
    btn.onclick = () => jumpAndHighlight(m.tab, m.id);
    searchResEl.appendChild(btn);
  });
  searchResEl.classList.add("open");
};

function openPickerModal(title, options, currentVal, onSelect) {
  pickerTitle.textContent = title;
  pickerList.innerHTML = "";
  options.forEach((opt) => {
    const btn = document.createElement("button");
    const isActive = opt.value === currentVal;
    btn.className = `modal-choice ${isActive ? "active" : ""}`;
    btn.innerHTML = `
      <div>
        <div>${opt.label}</div>
        ${opt.sub ? `<div class="setting-sub">${opt.sub}</div>` : ""}
      </div>
      ${isActive ? ICONS.check : ""}
    `;
    btn.onclick = async () => {
      pickerModal.classList.remove("open");
      await onSelect(opt.value);
    };
    pickerList.appendChild(btn);
  });
  pickerModal.classList.add("open");
}

function makeModalRow(label, sub, displayVal, rowIcon, valueIcon, onClick, searchId) {
  const row = document.createElement("div");
  row.className = "setting-row";
  if (searchId) row.dataset.searchId = searchId;
  row.innerHTML = `
    <div class="setting-lead">
      ${rowIcon || ""}
      <div class="setting-meta">
        <span class="setting-label">${label}</span>
        ${sub ? `<span class="setting-sub">${sub}</span>` : ""}
      </div>
    </div>
  `;
  const btn = document.createElement("button");
  btn.className = "picker-trigger";
  btn.innerHTML = `${valueIcon || ""}<span>${displayVal}</span>${sideChevron()}`;
  btn.onclick = onClick;
  row.appendChild(btn);
  return row;
}

function makePopoverRow(label, sub, options, currentVal, disabled, rowIcon, onSelect, searchId) {
  const row = document.createElement("div");
  row.className = "setting-row";
  if (searchId) row.dataset.searchId = searchId;
  row.innerHTML = `
    <div class="setting-lead">
      ${rowIcon || ""}
      <div class="setting-meta">
        <span class="setting-label">${label}</span>
        ${sub ? `<span class="setting-sub">${sub}</span>` : ""}
      </div>
    </div>
  `;
  const wrap = document.createElement("div");
  wrap.className = "inline-picker-wrap";
  const activeOpt = options.find((o) => o.value === currentVal) || options[0];
  const btn = document.createElement("button");
  btn.className = "picker-trigger";
  btn.disabled = !!disabled;
  btn.innerHTML = `<span>${activeOpt.label}</span>${ICONS.chevronDown}`;
  const pop = document.createElement("div");
  pop.className = "popover-glass";
  options.forEach((opt) => {
    const item = document.createElement("button");
    item.className = `popover-item ${opt.value === currentVal ? "active" : ""}`;
    item.innerHTML = `<span>${opt.label}</span>${opt.value === currentVal ? ICONS.check : ""}`;
    item.onclick = async (e) => {
      e.stopPropagation();
      pop.classList.remove("open");
      await onSelect(opt.value);
    };
    pop.appendChild(item);
  });
  btn.onclick = (e) => {
    e.stopPropagation();
    const wasOpen = pop.classList.contains("open");
    closeAllPopovers();
    if (!wasOpen) pop.classList.add("open");
  };
  wrap.appendChild(btn);
  wrap.appendChild(pop);
  row.appendChild(wrap);
  return row;
}

function makeSectionBar(title, hint) {
  const bar = document.createElement("div");
  bar.className = "section-bar";
  bar.innerHTML = `<span>${title}</span><span class="side-hint">${hint || ""}</span>`;
  return bar;
}

function makeToggleRow(label, sub, checked, rowIcon, onChange, searchId) {
  const row = document.createElement("div");
  row.className = "setting-row";
  if (searchId) row.dataset.searchId = searchId;
  row.innerHTML = `
    <div class="setting-lead">
      ${rowIcon || ""}
      <div class="setting-meta">
        <span class="setting-label">${label}</span>
        ${sub ? `<span class="setting-sub">${sub}</span>` : ""}
      </div>
    </div>
  `;
  const lbl = document.createElement("label");
  lbl.className = "switch";
  const inp = document.createElement("input");
  inp.type = "checkbox";
  inp.checked = checked;
  inp.onchange = () => onChange(inp.checked, inp);
  const slider = document.createElement("span");
  slider.className = "slider";
  lbl.appendChild(inp);
  lbl.appendChild(slider);
  row.appendChild(lbl);
  return row;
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
  const orderedIds = [
    "ggml-taraneh-wbase-q8_0.bin",
    "ggml-taraneh-wmedium-q5_0.bin",
    "ggml-taraneh-wlarge-q5_0.bin",
    "ggml-whisper-large-v3-turbo-persian-q5_0.bin",
    "fastconformer-fa-ctc-int8.onnx",
  ];
  const sortedCatalog = [
    ...orderedIds.map((id) => catalog.find((c) => c.id === id)).filter(Boolean),
    ...catalog.filter((c) => !orderedIds.includes(c.id)),
  ];

  sortedCatalog.forEach((item) => {
    const meta = modelDisplayMeta(item.id);
    const isInstalled = installedModels.includes(item.id);
    const isActive = config.model_name === item.id;
    const isRec = hwInfo?.recommended_model === item.id;

    const card = document.createElement("div");
    card.className = `model-col-card ${isActive ? "active" : ""}`;
    const barsHtml = [1, 2, 3, 4, 5]
      .map((n) => `<span class="strength-bar ${n <= meta.strength ? "on" : ""}"></span>`)
      .join("");

    card.innerHTML = `
      ${item.id.includes("taraneh") ? ICONS.modelEmblemWm : ""}
      <div>
        <div class="row-flex" style="justify-content:space-between; margin-bottom:2px;">
          <div class="model-card-title">${meta.family}</div>
          ${isRec ? `<span class="ver-tag" style="font-size:9.5px;">★</span>` : ""}
        </div>
        <div class="model-card-sub">${meta.variant}</div>
      </div>
      <div style="margin-top:auto;">
        <div class="strength-bars">${barsHtml}</div>
        <div class="setting-sub" style="margin-bottom:10px;">${meta.strengthLabel} · ${item.size_label}</div>
        <button class="glass-pill-btn ${isActive || !isInstalled ? "turquoise" : ""}" style="width:100%;">${isInstalled ? (isActive ? t("activeBtn") : t("selectBtn")) : t("downloadBtn")}</button>
      </div>
    `;

    const btn = card.querySelector("button");
    btn.onclick = async () => {
      if (isInstalled) {
        config.model_name = item.id;
        await persistConfig();
        openModelsModal();
        renderPage();
      } else {
        document.getElementById("mm-dl-box").style.display = "block";
        document.getElementById("mm-dl-bar").value = 0;
        document.getElementById("mm-dl-text").textContent = meta.variant || meta.family;
        btn.disabled = true;
        try {
          await GoftarAPI.downloadModel(item.id);
          installedModels = await GoftarAPI.listModels();
          config.model_name = item.id;
          await persistConfig();
          document.getElementById("mm-dl-box").style.display = "none";
          openModelsModal();
          renderPage();
        } catch (err) {
          showNotice(String(err));
          btn.disabled = false;
        }
      }
    };
    modelsStrip.appendChild(card);
  });

  modelsModal.classList.add("open");
}

function renderNav() {
  const items = [
    { id: "general", label: t("navGeneral"), icon: ICONS.general },
    { id: "output", label: t("navOutput"), icon: ICONS.output },
    { id: "history", label: t("navHistory"), icon: ICONS.history },
    { id: "tts", label: t("navTts"), icon: ICONS.tts },
    { id: "media", label: t("navMedia"), icon: ICONS.media },
    { id: "meetings", label: t("navMeetings"), icon: ICONS.meetings },
    { id: "labs", label: t("navLabs"), icon: ICONS.labs },
  ];
  navEl.innerHTML = "";
  items.forEach((it) => {
    const btn = document.createElement("button");
    btn.className = `nav-btn ${activeTab === it.id ? "active" : ""}`;
    btn.innerHTML = `${it.icon}<span>${it.label}</span>`;
    btn.onclick = () => {
      activeTab = it.id;
      renderNav();
      renderPage();
    };
    navEl.appendChild(btn);
  });
}

async function persistConfig() {
  try {
    config = await GoftarAPI.saveConfig(config);
    applyLocaleDirection();
    renderNav();
    return true;
  } catch (e) {
    showNotice(String(e));
    return false;
  }
}

function syncCustomFromConfig() {
  const parts = config.hotkey.split("+").map((p) => p.trim());
  customMods.ctrl = parts.includes("Ctrl") || parts.includes("ControlLeft") || parts.includes("ControlRight");
  customMods.alt = parts.includes("Alt") || parts.includes("AltLeft") || parts.includes("AltRight");
  customMods.shift = parts.includes("Shift") || parts.includes("ShiftLeft") || parts.includes("ShiftRight");
  customMainKey = parts.find((p) => !["Ctrl","Alt","Shift","Super","AltLeft","AltRight","ControlLeft","ControlRight","ShiftLeft","ShiftRight"].includes(p)) || "";
}

function openUpdateModal(info) {
  pendingUpdateInfo = info;
  document.getElementById("upd-body").textContent = `${info.current_version} → ${info.latest_version}\n\n${info.notes || info.release_name}`;
  document.getElementById("upd-prog-box").style.display = "none";
  document.getElementById("btn-upd-install").style.display = info.download_url ? "inline-flex" : "none";
  updateModal.classList.add("open");
}

function renderGeneral() {
  const wrap = document.createElement("div");

  // ۱) وضعیت
  wrap.appendChild(makeSectionBar(t("statusSection"), t("statusSideHint")));
  const statusPanel = document.createElement("div");
  statusPanel.className = "panel";

  const enabled = config.system_enabled ?? true;
  const masterRow = document.createElement("div");
  masterRow.className = "setting-row";
  masterRow.dataset.searchId = "row-status";
  const dotColor = enabled ? "var(--turquoise)" : "var(--danger)";
  const statusMainTxt = enabled ? t("statusEnabled") : t("statusDisabled");
  const statusSubTxt = enabled
    ? `${t("statusReadySub")} · ${config.hotkey}`
    : t("statusDisabledSub");
  masterRow.innerHTML = `
    <div class="setting-lead">
      <span style="width:8px; height:8px; border-radius:50%; background:${dotColor}; display:inline-block; flex-shrink:0;"></span>
      <div class="setting-meta">
        <span class="setting-label" style="font-weight:600;">${statusMainTxt}</span>
        <span class="setting-sub">${statusSubTxt}</span>
      </div>
    </div>
  `;
  const toggleSysBtn = document.createElement("button");
  toggleSysBtn.className = enabled ? "glass-pill-btn" : "glass-pill-btn turquoise";
  toggleSysBtn.textContent = enabled ? t("btnDisable") : t("btnEnable");
  toggleSysBtn.onclick = async () => {
    config.system_enabled = !enabled;
    await persistConfig();
    renderPage();
  };
  masterRow.appendChild(toggleSysBtn);
  statusPanel.appendChild(masterRow);

  const modeLabel = config.hotkey_mode === "hold" ? t("modeHold") : t("modeToggle");
  statusPanel.appendChild(
    makeModalRow(t("hotkeyMode"), t("hotkeyModeSub"), modeLabel, ICONS.rHand, "", () => {
      openPickerModal(
        t("hotkeyMode"),
        [
          { value: "hold", label: t("modeHold") },
          { value: "toggle", label: t("modeToggle") },
        ],
        config.hotkey_mode || "hold",
        async (val) => {
          config.hotkey_mode = val;
          await persistConfig();
          renderPage();
        }
      );
    }, "row-hk-mode")
  );

  const recentList = (config.recent_models && config.recent_models.length
    ? config.recent_models
    : [
        "ggml-taraneh-wbase-q8_0.bin",
        "ggml-taraneh-wmedium-q5_0.bin",
        "ggml-taraneh-wlarge-q5_0.bin",
      ]
  ).slice(0, 3);
  if (!recentList.includes(config.model_name)) {
    recentList.unshift(config.model_name);
    recentList.length = Math.min(3, recentList.length);
  }
  const modelOpts = recentList.map((id) => {
    const m = modelDisplayMeta(id);
    return { value: id, label: m.variant ? `${m.family} · ${m.variant}` : m.family };
  });
  statusPanel.appendChild(
    makePopoverRow(t("speechModel"), t("speechModelSub"), modelOpts, config.model_name, false, ICONS.rBrain, async (val) => {
      config.model_name = val;
      await persistConfig();
      renderPage();
    }, "row-model")
  );

  const presets = [
    { value: "AltRight|hold", label: "AltRight · Hold" },
    { value: "AltLeft|hold", label: "AltLeft · Hold" },
    { value: "Ctrl+Slash|toggle", label: "Ctrl + / · Toggle" },
    { value: "Ctrl+Alt+Space|toggle", label: "Ctrl + Alt + Space · Toggle" },
    { value: "Alt+Shift+Space|toggle", label: "Shift + Alt + Space · Toggle" },
    { value: "F9|toggle", label: "F9 · Toggle" },
  ];
  statusPanel.appendChild(
    makeModalRow(t("quickPresets"), t("quickPresetsSub"), config.hotkey, ICONS.rKeyboard, "", () => {
      openPickerModal(t("quickPresets"), presets, `${config.hotkey}|${config.hotkey_mode}`, async (val) => {
        const [hk, md] = val.split("|");
        config.hotkey = hk;
        config.hotkey_mode = md;
        syncCustomFromConfig();
        await persistConfig();
        renderPage();
      });
    }, "row-presets")
  );

  const customRow = document.createElement("div");
  customRow.className = "setting-row";
  customRow.dataset.searchId = "row-custom-hk";
  customRow.innerHTML = `<div class="setting-lead">${ICONS.rSliders}<div class="setting-meta"><span class="setting-label">${t("customCombo")}</span><span class="setting-sub">${t("customComboSub")}</span></div></div>`;
  const customControls = document.createElement("div");
  customControls.className = "row-flex";
  const dock = document.createElement("div");
  dock.className = "keycap-dock";
  [{ key: "ctrl", label: "Ctrl" }, { key: "alt", label: "Alt" }, { key: "shift", label: "Shift" }].forEach((m) => {
    const kbtn = document.createElement("button");
    kbtn.className = `keycap-btn ${customMods[m.key] ? "active" : ""}`;
    kbtn.textContent = m.label;
    kbtn.onclick = () => { customMods[m.key] = !customMods[m.key]; kbtn.classList.toggle("active", customMods[m.key]); };
    dock.appendChild(kbtn);
  });
  const mainKeyOptions = [
    { value: "", label: t("onlyMods") },
    { value: "Space", label: "Space" },
    { value: "Slash", label: "/" },
    { value: "Period", label: "." },
    { value: "Comma", label: "," },
    { value: "Semicolon", label: ";" },
    { value: "Backquote", label: "`" },
    { value: "CapsLock", label: "CapsLock" },
    { value: "F8", label: "F8" }, { value: "F9", label: "F9" }, { value: "F10", label: "F10" },
    { value: "KeyA", label: "A" }, { value: "KeyD", label: "D" }, { value: "KeyF", label: "F" },
    { value: "KeyG", label: "G" }, { value: "KeyQ", label: "Q" }, { value: "KeyR", label: "R" },
    { value: "KeyZ", label: "Z" },
    { value: "Digit1", label: "1" }, { value: "Digit2", label: "2" }, { value: "Digit3", label: "3" },
    { value: "Digit4", label: "4" }, { value: "Digit5", label: "5" },
  ];
  const activeKeyObj = mainKeyOptions.find((k) => k.value === customMainKey) || mainKeyOptions[0];
  const mainKeyTrigger = document.createElement("button");
  mainKeyTrigger.className = "picker-trigger";
  mainKeyTrigger.innerHTML = `<span>${activeKeyObj.label}</span>${sideChevron()}`;
  mainKeyTrigger.onclick = () => openPickerModal(t("pickKeyTitle"), mainKeyOptions, customMainKey, async (val) => { customMainKey = val; renderPage(); });
  const applyBtn = document.createElement("button");
  applyBtn.className = "glass-pill-btn";
  applyBtn.textContent = t("apply");
  applyBtn.onclick = async () => {
    const mods = [];
    if (customMods.ctrl) mods.push("Ctrl");
    if (customMods.alt) mods.push("Alt");
    if (customMods.shift) mods.push("Shift");
    if (!mods.length && !customMainKey) return;
    config.hotkey = customMainKey ? [...mods, customMainKey].join("+") : mods.join("+");
    await persistConfig();
    renderPage();
  };
  customControls.appendChild(dock);
  customControls.appendChild(mainKeyTrigger);
  customControls.appendChild(applyBtn);
  customRow.appendChild(customControls);
  statusPanel.appendChild(customRow);
  wrap.appendChild(statusPanel);

  // ۲) بخش Audio
  wrap.appendChild(makeSectionBar(t("audioSection"), t("audioOnlyHint")));
  const audioPanel = document.createElement("div");
  audioPanel.className = "panel";

  const micDisplay = config.input_device || t("sysDefault");
  audioPanel.appendChild(
    makeModalRow(t("micLabel"), t("micSub"), micDisplay, ICONS.rMic, ICONS.micSmall, () => {
      const opts = [{ value: "", label: t("sysDefault") }, ...mics.map((m) => ({ value: m, label: m }))];
      openPickerModal(t("micLabel"), opts, config.input_device || "", async (val) => {
        config.input_device = val || null;
        await persistConfig();
        renderPage();
      });
    }, "row-mic")
  );

  audioPanel.appendChild(
    makeToggleRow(t("micActiveLabel"), t("micActiveSub"), config.mic_enabled ?? true, ICONS.rMicOff, async (val) => {
      config.mic_enabled = val;
      await persistConfig();
    }, "row-mic-active")
  );

  audioPanel.appendChild(
    makePopoverRow(t("audioActionLabel"), t("audioActionSub"), [
      { value: "none", label: t("actNone") },
      { value: "mute", label: t("actMute") },
      { value: "pause", label: t("actPause") },
      { value: "duck", label: t("actDuck") },
    ], config.dictation_audio_action || "none", false, ICONS.rVolume, async (val) => {
      config.dictation_audio_action = val;
      await persistConfig();
      renderPage();
    }, "row-audio-act")
  );

  audioPanel.appendChild(
    makePopoverRow(t("soundPresetLabel"), t("soundPresetSub"), [
      { value: "soft_pop", label: t("sndSoftPop") },
      { value: "crystal", label: t("sndCrystal") },
      { value: "click", label: t("sndClick") },
      { value: "warm_synth", label: t("sndWarm") },
    ], config.sound_preset || "soft_pop", false, ICONS.rBell, async (val) => {
      config.sound_preset = val;
      await persistConfig();
      const vol = (config.sound_volume ?? 50) > 0 ? config.sound_volume : 50;
      GoftarAPI.previewSound(val, vol);
      renderPage();
    }, "row-cue-preset")
  );

  audioPanel.appendChild(
    makePopoverRow(t("soundVolLabel"), t("soundVolSub"), [
      { value: "0", label: t("volOff") },
      { value: "50", label: t("vol50") },
      { value: "100", label: t("vol100") },
    ], String(config.sound_volume ?? 50), false, ICONS.rGauge, async (val) => {
      const v = parseInt(val, 10) || 0;
      config.sound_volume = v;
      await persistConfig();
      if (v > 0) GoftarAPI.previewSound(config.sound_preset || "soft_pop", v);
      renderPage();
    }, "row-cue-vol")
  );
  wrap.appendChild(audioPanel);

  // ۳) مدیریت تاریخچه
  wrap.appendChild(makeSectionBar(t("histSection"), t("histSideHint")));
  const histPanel = document.createElement("div");
  histPanel.className = "panel";
  histPanel.appendChild(
    makePopoverRow(t("histRetentionLabel"), t("histRetentionSub"), [
      { value: "off", label: t("retOff") },
      { value: "24h", label: t("ret24h") },
      { value: "7d", label: t("ret7d") },
      { value: "30d", label: t("ret30d") },
      { value: "forever", label: t("retForever") },
    ], config.history_retention || "30d", false, ICONS.rClock, async (val) => {
      config.history_retention = val;
      await persistConfig();
      historyItems = await GoftarAPI.getHistory();
      renderPage();
    }, "row-hist-ret")
  );

  const clrRow = document.createElement("div");
  clrRow.className = "setting-row";
  clrRow.innerHTML = `<div class="setting-lead">${ICONS.trash}<div class="setting-meta"><span class="setting-label">${t("clearHistBtn")}</span></div></div>`;
  const clrBtn = document.createElement("button");
  clrBtn.className = "glass-pill-btn";
  clrBtn.textContent = t("clearAll");
  clrBtn.onclick = async () => {
    await GoftarAPI.clearHistory();
    historyItems = [];
    showNotice(t("histCleared"));
  };
  clrRow.appendChild(clrBtn);
  histPanel.appendChild(clrRow);
  wrap.appendChild(histPanel);

  // ۴) برنامه و سیستم
  wrap.appendChild(makeSectionBar(t("appSysSection"), t("audioSideHint")));
  const sysPanel = document.createElement("div");
  sysPanel.className = "panel";

  sysPanel.appendChild(
    makeToggleRow(t("autostart"), t("autostartSub"), autostartEnabled, ICONS.rPower, async (val, inp) => {
      autostartEnabled = await GoftarAPI.setAutostart(val);
      inp.checked = autostartEnabled;
    }, "row-autostart")
  );

  sysPanel.appendChild(
    makePopoverRow(t("uiLang"), t("langSub"), [
      { value: "system", label: t("langSystem") },
      { value: "fa", label: "فارسی" },
      { value: "en", label: "English" },
    ], config.ui_language || "system", false, ICONS.rGlobe, async (val) => {
      config.ui_language = val;
      await persistConfig();
      renderPage();
    }, "row-lang")
  );

  sysPanel.appendChild(
    makePopoverRow(t("uiTheme"), t("themeSub"), [
      { value: "dark", label: t("themeDark") },
      { value: "light", label: t("themeLight") },
    ], config.ui_theme || "dark", false, ICONS.rSun, async (val) => {
      config.ui_theme = val;
      await persistConfig();
      renderPage();
    }, "row-theme")
  );

  sysPanel.appendChild(
    makePopoverRow(t("hudPos"), t("hudPosSub"), [
      { value: "bottom", label: t("hudBottom") },
      { value: "top", label: t("hudTop") },
    ], config.hud_position || "bottom", false, ICONS.rDot, async (val) => {
      config.hud_position = val;
      await persistConfig();
      renderPage();
    }, "row-hud-pos")
  );

  const gpuOptions = (hwInfo?.gpus?.length ? hwInfo.gpus : [{ index: 0, name: "GPU 0", vram_mb: 0 }, { index: 1, name: "GPU 1", vram_mb: 0 }])
    .map((g) => ({ value: String(g.index), label: `${g.index} · ${g.name}`, sub: g.vram_mb ? `${g.vram_mb} MB` : "" }));
  const activeGpuObj = gpuOptions.find((g) => g.value === String(config.gpu_device ?? 0)) || gpuOptions[0];
  sysPanel.appendChild(
    makeModalRow(t("gpuDevice"), t("gpuSub"), activeGpuObj.label, ICONS.rCpu, "", () => {
      openPickerModal(t("gpuDevice"), gpuOptions, String(config.gpu_device ?? 0), async (val) => {
        config.gpu_device = parseInt(val, 10) || 0;
        await persistConfig();
        renderPage();
      });
    }, "row-gpu-dev")
  );

  sysPanel.appendChild(
    makeToggleRow(t("gpuEnable"), t("gpuEnableSub"), config.use_gpu, ICONS.rSparkles, async (val) => {
      config.use_gpu = val;
      await persistConfig();
    })
  );

  sysPanel.appendChild(
    makeToggleRow(t("autoUpdate"), t("autoUpdateSub"), config.auto_check_updates ?? true, ICONS.rCloud, async (val) => {
      config.auto_check_updates = val;
      await persistConfig();
    }, "row-auto-upd")
  );

  const checkUpdRow = document.createElement("div");
  checkUpdRow.className = "setting-row";
  checkUpdRow.innerHTML = `<div class="setting-lead">${ICONS.rCloud}<div class="setting-meta"><span class="setting-label">GitHub Releases</span><span class="setting-sub">${updateStatusText || "v0.5.0-beta"}</span></div></div>`;
  const checkUpdBtn = document.createElement("button");
  checkUpdBtn.className = "glass-pill-btn";
  checkUpdBtn.textContent = t("checkUpdateBtn");
  checkUpdBtn.onclick = async () => {
    updateStatusText = t("checkingUpdate");
    renderPage();
    try {
      const info = await GoftarAPI.checkForUpdates();
      if (info.has_update) { updateStatusText = info.latest_version; openUpdateModal(info); }
      else { updateStatusText = t("upToDate"); }
    } catch (e) { updateStatusText = String(e); }
    renderPage();
  };
  checkUpdRow.appendChild(checkUpdBtn);
  sysPanel.appendChild(checkUpdRow);

  wrap.appendChild(sysPanel);
  return wrap;
}

function renderOutput() {
  const wrap = document.createElement("div");
  wrap.innerHTML = `
    <div class="panel">
      <div class="panel-head">
        <span class="setting-lead">${ICONS.rMic}<span>${t("liveTestHead")} · <span style="color:var(--text-dim); font-size:11px;">${modelDisplayMeta(config.model_name).variant || config.model_name}</span></span></span>
        <div class="row-flex">
          <button class="glass-pill-btn ${isRecording ? "" : "turquoise"}" id="btn-live-mic">${isRecording ? t("stopMic") : t("startMic")}</button>
          ${isRecording ? `<button class="glass-pill-btn" id="btn-live-cancel">${t("cancelMic")}</button>` : ""}
          ${lastResult?.processed_text ? `<button class="icon-bare-btn copy-hover" id="btn-live-speak" title="${t("ttsPlayItem")}">${ICONS.speakerBtn}</button>` : ""}
        </div>
      </div>
      <div style="padding:12px 15px;">
        <textarea class="control-textarea" id="live-out" rows="3" readonly placeholder="...">${lastResult ? lastResult.processed_text : ""}</textarea>
        <div class="setting-sub" style="margin-top:6px;">${lastResult ? `${lastResult.duration_ms} ms · ${lastResult.raw_text}` : ""}</div>
      </div>
    </div>

    <div class="section-bar"><span>${t("smartRulesHead")}</span><span class="side-hint">${t("smartRulesSideHint")}</span></div>
    <div class="panel" id="rules-panel"></div>

    <div class="section-bar"><span>${t("dictHead")}</span><span class="side-hint">${t("dictSideHint")}</span></div>
    <div class="panel">
      <div class="setting-row" data-search-id="row-dict">
        <span class="setting-lead">${ICONS.rType}<span class="setting-sub">${t("dictHead")}</span></span>
        <button class="glass-pill-btn turquoise" id="btn-open-dict-modal">${t("addRule")}</button>
      </div>
      <div id="dict-rows"></div>
    </div>

    <div class="section-bar"><span>${t("sandboxHead")}</span><span class="side-hint">${t("sandboxSideHint")}</span></div>
    <div class="panel">
      <div class="setting-row" style="gap:10px;">
        <span class="setting-sub" style="flex-shrink:0;">${t("tryLabel")}</span>
        <input class="control-input" id="sandbox-in" style="flex:1;" value="سلام ویرگول ساعت ده نه اصلاً فراموشش کن ساعت یازده زابطه دو تا را روی ۹۰ دات جی اس ببین" />
        <button class="glass-pill-btn turquoise" id="btn-test-l4">${t("l4TestBtn")}</button>
      </div>
      <div class="setting-row">
        <p class="selectable" id="sandbox-out" style="margin:0; color:var(--turquoise); white-space:pre-wrap;"></p>
      </div>
    </div>
  `;

  wrap.querySelector("#btn-live-mic").onclick = async () => {
    if (!isRecording) {
      isRecording = true; renderPage();
      try { await GoftarAPI.startRecording(); }
      catch (e) { isRecording = false; showNotice(String(e)); renderPage(); }
    } else {
      isRecording = false; renderPage();
      await GoftarAPI.stopAndTranscribe().catch((e) => showNotice(String(e)));
    }
  };
  const liveSpeakBtn = wrap.querySelector("#btn-live-speak");
  if (liveSpeakBtn) liveSpeakBtn.onclick = () => GoftarAPI.speakText(lastResult.processed_text).catch((e) => showNotice(String(e)));
  const cancelBtn = wrap.querySelector("#btn-live-cancel");
  if (cancelBtn) cancelBtn.onclick = () => GoftarAPI.cancelRecording();

  const rules = wrap.querySelector("#rules-panel");
  rules.appendChild(makeToggleRow(t("ruleAutoPunct"), t("ruleAutoPunctSub"), config.auto_punctuate ?? true, ICONS.rType, async (v) => { config.auto_punctuate = v; await persistConfig(); updateSandbox(); }, "row-auto-punct"));
  rules.appendChild(makeToggleRow(t("ruleSpokenPunct"), t("ruleSpokenPunctSub"), config.spoken_punctuation ?? true, ICONS.rMic, async (v) => { config.spoken_punctuation = v; await persistConfig(); updateSandbox(); }));
  rules.appendChild(makeToggleRow(t("ruleSelfCorrect"), t("ruleSelfCorrectSub"), config.self_correction ?? true, ICONS.rScissors, async (v) => { config.self_correction = v; await persistConfig(); updateSandbox(); }));
  rules.appendChild(makeToggleRow(t("ruleSpell"), t("ruleSpellSub"), config.spell_check ?? true, ICONS.rSpell, async (v) => { config.spell_check = v; await persistConfig(); updateSandbox(); }, "row-spell"));
  rules.appendChild(makeToggleRow(t("ruleZwnj"), t("ruleZwnjSub"), config.normalize_half_space, ICONS.rSliders, async (v) => { config.normalize_half_space = v; await persistConfig(); updateSandbox(); }, "row-zwnj"));
  rules.appendChild(makeToggleRow(t("ruleNumbers"), t("ruleNumbersSub"), config.convert_numbers, ICONS.rHash, async (v) => { config.convert_numbers = v; await persistConfig(); updateSandbox(); }, "row-numbers"));
  rules.appendChild(makeToggleRow(t("ruleTech"), t("ruleTechSub"), config.english_tech_terms, ICONS.rCode, async (v) => { config.english_tech_terms = v; await persistConfig(); updateSandbox(); }, "row-tech"));

  const l4Modes = [
    { value: "off", label: t("l4Off") },
    { value: "cleanup", label: t("l4Cleanup") },
    { value: "formal", label: t("l4Formal") },
    { value: "pure_persian", label: t("l4PurePersian") },
    { value: "developer", label: t("l4Dev") },
    { value: "custom", label: t("l4Custom") },
  ];
  const curL4 = config.layer4_enabled ? (config.layer4_mode || "cleanup") : "off";
  rules.appendChild(
    makeModalRow(t("l4ModeLabel"), t("l4ModeSub"), (l4Modes.find((m) => m.value === curL4) || l4Modes[0]).label, ICONS.rSparkles, "", () => {
      openPickerModal(t("l4ModeLabel"), l4Modes, curL4, async (val) => {
        if (val === "off") config.layer4_enabled = false;
        else { config.layer4_enabled = true; config.layer4_mode = val; }
        await persistConfig();
        renderPage();
      });
    }, "row-l4-mode")
  );
  rules.appendChild(makeToggleRow(t("rulePaste"), t("rulePasteSub"), config.auto_paste, ICONS.rKeyboard, async (v) => { config.auto_paste = v; await persistConfig(); }));

  const dictRows = wrap.querySelector("#dict-rows");
  config.custom_terms.forEach((term, idx) => {
    const r = document.createElement("div");
    r.className = "setting-row";
    r.innerHTML = `<span>${term.from} ← <strong style="color:var(--ice); direction:ltr; display:inline-block;">${term.to}</strong></span>`;
    const del = document.createElement("button");
    del.className = "icon-bare-btn del-hover";
    del.innerHTML = ICONS.trash;
    del.onclick = async () => { config.custom_terms.splice(idx, 1); await persistConfig(); renderPage(); };
    r.appendChild(del);
    dictRows.appendChild(r);
  });

  wrap.querySelector("#btn-open-dict-modal").onclick = () => {
    document.getElementById("modal-from").value = "";
    document.getElementById("modal-to").value = "";
    dictModal.classList.add("open");
    document.getElementById("modal-from").focus();
  };

  const sbIn = wrap.querySelector("#sandbox-in");
  const sbOut = wrap.querySelector("#sandbox-out");
  async function updateSandbox() { sbOut.textContent = await GoftarAPI.previewPersian(sbIn.value); }
  sbIn.oninput = updateSandbox;
  wrap.querySelector("#btn-test-l4").onclick = async () => {
    sbOut.textContent = t("processing");
    try { sbOut.textContent = await GoftarAPI.previewLayer4(sbIn.value); }
    catch (e) { showNotice(String(e)); updateSandbox(); }
  };
  updateSandbox();

  return wrap;
}

function renderHistory() {
  const wrap = document.createElement("div");
  wrap.className = "history-layout";
  wrap.innerHTML = `
    <div class="history-col">
      <div class="history-toolbar">
        <div class="search-box">${ICONS.search}<input id="hist-search" type="text" placeholder="${t("searchHistory")}" value="${historySearch}" /></div>
        ${historyItems.length ? `<button class="icon-bare-btn del-hover" id="btn-clear-hist" title="${t("clearAll")}">${ICONS.trash}</button>` : ""}
      </div>
      <div id="hist-container"></div>
    </div>
    <div class="history-ornament-side" id="hist-detail-side"></div>
  `;

  const container = wrap.querySelector("#hist-container");
  const detailSide = wrap.querySelector("#hist-detail-side");
  const q = historySearch.trim().toLowerCase();
  const filtered = q ? historyItems.filter((i) => i.text.toLowerCase().includes(q)) : historyItems;

  if (selectedHistoryId && !filtered.some((i) => i.id === selectedHistoryId)) selectedHistoryId = filtered[0]?.id ?? null;
  else if (!selectedHistoryId && filtered.length) selectedHistoryId = filtered[0].id;

  if (!filtered.length) {
    container.innerHTML = `<div class="panel" style="padding:20px; text-align:center;"><div style="font-size:12.5px; font-weight:500; margin-bottom:4px;">${t("emptyHistoryTitle")}</div><div class="setting-sub">${t("emptyHistorySub")}</div></div>`;
    detailSide.innerHTML = ICONS.shamsehWatermark;
  } else {
    const panel = document.createElement("div");
    panel.className = "panel";
    filtered.forEach((item) => {
      const row = document.createElement("div");
      row.className = `hist-list-item ${item.id === selectedHistoryId ? "selected" : ""}`;
      row.onclick = () => { selectedHistoryId = item.id; showRawInDetail = false; renderPage(); };

      const txt = document.createElement("div");
      txt.className = "hist-snippet";
      txt.textContent = item.text;

      const foot = document.createElement("div");
      foot.className = "row-flex";
      foot.style.justifyContent = "space-between";
      const time = new Date(item.timestamp_ms).toLocaleTimeString(effectiveLang() === "en" ? "en-US" : "fa-IR", { hour: "2-digit", minute: "2-digit" });
      const meta = document.createElement("span");
      meta.className = "setting-sub";
      meta.textContent = `${time} · ${item.duration_ms} ms`;

      const btns = document.createElement("div");
      btns.className = "row-flex";
      btns.style.gap = "4px";
      const spk = document.createElement("button");
      spk.className = "icon-bare-btn copy-hover"; spk.title = t("ttsPlayItem"); spk.innerHTML = ICONS.speakerBtn;
      spk.onclick = (e) => { e.stopPropagation(); GoftarAPI.speakText(item.text).catch((err) => showNotice(String(err))); };
      const cp = document.createElement("button");
      cp.className = "icon-bare-btn copy-hover"; cp.title = t("copy"); cp.innerHTML = ICONS.clipboard;
      cp.onclick = async (e) => { e.stopPropagation(); await GoftarAPI.copyText(item.text); cp.classList.add("copy-done"); cp.innerHTML = ICONS.check; setTimeout(() => { cp.classList.remove("copy-done"); cp.innerHTML = ICONS.clipboard; }, 1200); };
      const dl = document.createElement("button");
      dl.className = "icon-bare-btn del-hover"; dl.title = t("del"); dl.innerHTML = ICONS.trash;
      dl.onclick = (e) => { e.stopPropagation(); GoftarAPI.deleteHistoryItem(item.id); };

      btns.appendChild(spk); btns.appendChild(cp); btns.appendChild(dl);
      foot.appendChild(meta); foot.appendChild(btns);
      row.appendChild(txt); row.appendChild(foot);
      panel.appendChild(row);
    });
    container.appendChild(panel);

    const sel = filtered.find((i) => i.id === selectedHistoryId);
    if (sel) {
      const locale = effectiveLang() === "en" ? "en-US" : "fa-IR";
      const fullDate = new Date(sel.timestamp_ms).toLocaleString(locale, { dateStyle: "medium", timeStyle: "short" });
      const audioSec = sel.audio_duration_ms ? `${(sel.audio_duration_ms / 1000).toFixed(1)} s` : "—";
      const words = sel.word_count || sel.text.split(/\s+/).filter(Boolean).length;
      const chars = sel.char_count || sel.text.length;
      const mInfo = modelDisplayMeta(sel.model_name || config.model_name);

      detailSide.innerHTML = `
        ${ICONS.shamsehWatermark}
        <div class="hist-detail-card">
          <div class="panel" style="padding:16px;">
            <div class="row-flex" style="justify-content:space-between; margin-bottom:12px;">
              <span class="setting-sub">${fullDate}</span>
              <div class="row-flex">
                <button class="icon-bare-btn copy-hover" id="btn-det-speak" title="${t("ttsPlayItem")}">${ICONS.speakerBtn}</button>
                <button class="glass-pill-btn turquoise" id="btn-det-copy">${t("copy")}</button>
              </div>
            </div>
            <div class="stat-grid">
              <div class="stat-box"><div class="stat-k">${t("histModel")}</div><div class="stat-v">${mInfo.variant || mInfo.family}</div></div>
              <div class="stat-box"><div class="stat-k">${t("histWords")}</div><div class="stat-v">${words} / ${chars}</div></div>
              <div class="stat-box"><div class="stat-k">${t("histAudioLen")}</div><div class="stat-v">${audioSec}</div></div>
              <div class="stat-box"><div class="stat-k">${t("histProcessTime")}</div><div class="stat-v">${sel.duration_ms} ms</div></div>
            </div>
            <div class="selectable" style="white-space:pre-wrap; line-height:1.8; font-size:12.5px; margin-bottom:12px;">${sel.text}</div>
            <button class="btn" id="btn-toggle-raw">${showRawInDetail ? t("histHideRaw") : t("histShowRaw")}</button>
            ${showRawInDetail ? `<div class="selectable setting-sub" style="margin-top:10px; padding:10px; background:var(--bg-obsidian); border-radius:8px; white-space:pre-wrap;">${sel.raw_text || "—"}</div>` : ""}
          </div>
        </div>
      `;
      detailSide.querySelector("#btn-det-speak").onclick = () => GoftarAPI.speakText(sel.text).catch((err) => showNotice(String(err)));
      const detCp = detailSide.querySelector("#btn-det-copy");
      detCp.onclick = async () => { await GoftarAPI.copyText(sel.text); detCp.textContent = t("copied"); setTimeout(() => (detCp.textContent = t("copy")), 1200); };
      detailSide.querySelector("#btn-toggle-raw").onclick = () => { showRawInDetail = !showRawInDetail; renderPage(); };
    } else {
      detailSide.innerHTML = `${ICONS.shamsehWatermark}<div class="setting-sub">${t("histSelectHint")}</div>`;
    }
  }

  const clearBtn = wrap.querySelector("#btn-clear-hist");
  if (clearBtn) clearBtn.onclick = () => GoftarAPI.clearHistory();
  const searchEl = wrap.querySelector("#hist-search");
  searchEl.oninput = () => {
    historySearch = searchEl.value;
    renderPage();
    const nextInput = document.getElementById("hist-search");
    if (nextInput) { nextInput.focus(); nextInput.setSelectionRange(historySearch.length, historySearch.length); }
  };
  return wrap;
}

function renderTts() {
  const wrap = document.createElement("div");
  wrap.appendChild(makeSectionBar(t("ttsSection"), t("ttsSideHint")));

  const inputPanel = document.createElement("div");
  inputPanel.className = "panel";
  const isPlaying = ttsState === "playing";
  const isSynth = ttsState === "synthesizing";
  inputPanel.innerHTML = `
    <div style="padding:14px 15px;">
      <textarea class="control-textarea" id="tts-textarea" rows="5" placeholder="${t("ttsPh")}">${ttsTextDraft}</textarea>
      <div class="row-flex" style="justify-content:space-between; margin-top:10px;">
        <div class="row-flex">
          <button class="glass-pill-btn ${isPlaying ? "" : "turquoise"}" id="btn-tts-play" ${isSynth ? "disabled" : ""}>${isSynth ? t("ttsSynth") : isPlaying ? t("ttsStop") : t("ttsSpeak")}</button>
          <button class="glass-pill-btn" id="btn-tts-save">${t("ttsSaveWav")}</button>
        </div>
        <span class="setting-sub" id="tts-char-count">${ttsTextDraft.length}</span>
      </div>
    </div>
  `;
  wrap.appendChild(inputPanel);

  const area = inputPanel.querySelector("#tts-textarea");
  area.oninput = () => { ttsTextDraft = area.value; inputPanel.querySelector("#tts-char-count").textContent = String(ttsTextDraft.length); };
  inputPanel.querySelector("#btn-tts-play").onclick = async () => {
    if (ttsState === "playing") { await GoftarAPI.stopTts(); return; }
    try { await GoftarAPI.speakText(area.value); } catch (e) { showNotice(String(e)); }
  };
  inputPanel.querySelector("#btn-tts-save").onclick = async () => {
    try { const p = await GoftarAPI.saveTtsWav(); showNotice(`${t("ttsSavedMsg")}\n${p}`); } catch (e) { showNotice(String(e)); }
  };

  const cfgPanel = document.createElement("div");
  cfgPanel.className = "panel";
  cfgPanel.dataset.searchId = "row-tts";
  const curEngine = config.tts_engine || "piper";
  cfgPanel.appendChild(
    makePopoverRow(t("ttsEngineLabel"), "", [{ value: "piper", label: t("ttsPiper") }, { value: "gemini", label: t("ttsGemini") }], curEngine, false, ICONS.rVolume, async (val) => {
      config.tts_engine = val; await persistConfig(); renderPage();
    })
  );

  if (curEngine === "piper") {
    const voices = ttsStatus?.voices || [
      { id: "fa_IR-amir-medium", label: "Amir", installed: false },
      { id: "fa_IR-ganji-medium", label: "Ganji", installed: false },
      { id: "fa_IR-gyro-medium", label: "Gyro", installed: false },
    ];
    const curVoiceId = config.tts_piper_voice || "fa_IR-amir-medium";
    const curVoiceObj = voices.find((v) => v.id === curVoiceId) || voices[0];
    cfgPanel.appendChild(
      makeModalRow(t("ttsVoiceLabel"), "", curVoiceObj.label, ICONS.rMic, "", () => {
        openPickerModal(t("ttsVoiceLabel"), voices.map((v) => ({ value: v.id, label: v.label, sub: v.installed && ttsStatus?.engine_installed ? t("activeBtn") : "" })), curVoiceId, async (val) => {
          config.tts_piper_voice = val; await persistConfig(); renderPage();
        });
      })
    );
    if (!ttsStatus?.engine_installed || !curVoiceObj.installed) {
      const dlRow = document.createElement("div");
      dlRow.className = "setting-row";
      dlRow.innerHTML = `<div class="setting-lead">${ICONS.rCloud}<div class="setting-meta"><span class="setting-label">${t("ttsPiper")}</span><span class="setting-sub" id="tts-dl-txt">${ttsDlText || curVoiceObj.label}</span></div></div>`;
      const dlBtn = document.createElement("button");
      dlBtn.className = "glass-pill-btn turquoise"; dlBtn.textContent = t("ttsInstallVoice");
      dlBtn.onclick = async () => {
        dlBtn.disabled = true;
        try { await GoftarAPI.installPiperVoice(curVoiceObj.id); ttsStatus = await GoftarAPI.getTtsStatus(); ttsDlText = ""; }
        catch (err) { showNotice(String(err)); ttsDlText = ""; }
        renderPage();
      };
      dlRow.appendChild(dlBtn); cfgPanel.appendChild(dlRow);
    }
  } else {
    cfgPanel.appendChild(
      makePopoverRow(t("ttsVoiceLabel"), "", [
        { value: "Kore", label: "Kore" }, { value: "Puck", label: "Puck" }, { value: "Charon", label: "Charon" },
        { value: "Zephyr", label: "Zephyr" }, { value: "Aoede", label: "Aoede" }, { value: "Fenrir", label: "Fenrir" },
      ], config.tts_gemini_voice || "Kore", false, ICONS.rMic, async (val) => { config.tts_gemini_voice = val; await persistConfig(); renderPage(); })
    );
    const keyRow = document.createElement("div");
    keyRow.className = "setting-row";
    keyRow.innerHTML = `<div class="setting-lead">${ICONS.rKey}<div class="setting-meta"><span class="setting-label">${t("l4ApiKey")}</span></div></div>`;
    const kIn = document.createElement("input");
    kIn.className = "control-input"; kIn.type = "password"; kIn.style.width = "240px"; kIn.style.direction = "ltr";
    kIn.value = config.layer4_api_key || "";
    kIn.onchange = async () => { config.layer4_api_key = kIn.value.trim(); await persistConfig(); };
    keyRow.appendChild(kIn); cfgPanel.appendChild(keyRow);
  }

  cfgPanel.appendChild(
    makePopoverRow(t("ttsSpeedLabel"), "", [
      { value: "0.85", label: "0.85x" }, { value: "1", label: "1.0x" }, { value: "1.15", label: "1.15x" }, { value: "1.3", label: "1.3x" },
    ], String(config.tts_speed || 1), false, ICONS.rGauge, async (val) => { config.tts_speed = parseFloat(val) || 1.0; await persistConfig(); renderPage(); })
  );
  wrap.appendChild(cfgPanel);
  return wrap;
}

function renderMedia() {
  const wrap = document.createElement("div");
  wrap.appendChild(makeSectionBar(t("mediaSection"), t("mediaSideHint")));

  const toolsOk = mediaTools && mediaTools.ffmpeg_ready && mediaTools.ytdlp_ready;
  if (!toolsOk) {
    const toolPanel = document.createElement("div");
    toolPanel.className = "panel";
    const row = document.createElement("div");
    row.className = "setting-row";
    row.innerHTML = `<div class="setting-lead">${ICONS.rCloud}<div class="setting-meta"><span class="setting-label">FFmpeg & yt-dlp</span><span class="setting-sub" id="media-tool-sub">${mediaProg.stage || t("mediaSideHint")}</span></div></div>`;
    const btn = document.createElement("button");
    btn.className = "glass-pill-btn turquoise"; btn.textContent = t("mediaInstallTools");
    btn.onclick = async () => {
      btn.disabled = true;
      try { await GoftarAPI.installMediaTools(); mediaTools = await GoftarAPI.getMediaToolsStatus(); mediaProg = { stage: "", percent: 0 }; }
      catch (e) { showNotice(String(e)); }
      renderPage();
    };
    row.appendChild(btn); toolPanel.appendChild(row); wrap.appendChild(toolPanel);
  }

  const srcPanel = document.createElement("div");
  srcPanel.className = "panel";
  srcPanel.dataset.searchId = "row-media";
  srcPanel.innerHTML = `
    <div style="padding:14px 15px;">
      <div class="row-flex" style="margin-bottom:10px;">
        <input class="control-input" id="media-src-input" style="flex:1; direction:ltr;" placeholder="${t("mediaSourcePh")}" value="${mediaSourceDraft}" />
        <button class="glass-pill-btn" id="btn-media-pick">${t("mediaPickFile")}</button>
      </div>
      <div class="row-flex" style="justify-content:space-between;">
        <div class="row-flex">
          <button class="glass-pill-btn turquoise" id="btn-media-run" ${mediaBusy ? "disabled" : ""}>${t("mediaStart")}</button>
          ${mediaBusy ? `<button class="glass-pill-btn" id="btn-media-cancel">${t("cancel")}</button>` : ""}
        </div>
        <span class="setting-sub">${toolsOk ? t("mediaToolsReady") : ""}</span>
      </div>
      <div id="media-prog-wrap" style="display:${mediaBusy || mediaProg.stage ? "block" : "none"}; margin-top:12px;">
        <div class="setting-sub" id="media-prog-txt" style="margin-bottom:5px;">${mediaProg.stage} · ${mediaProg.percent}%</div>
        <progress id="media-prog-bar" max="100" value="${mediaProg.percent}"></progress>
      </div>
    </div>
  `;
  wrap.appendChild(srcPanel);

  const srcIn = srcPanel.querySelector("#media-src-input");
  srcIn.oninput = () => { mediaSourceDraft = srcIn.value; };
  srcPanel.querySelector("#btn-media-pick").onclick = async () => {
    const picked = await GoftarAPI.pickMediaFile();
    if (picked) { mediaSourceDraft = picked; srcIn.value = picked; }
  };
  const cancelBtn = srcPanel.querySelector("#btn-media-cancel");
  if (cancelBtn) cancelBtn.onclick = () => GoftarAPI.cancelMediaTranscription();
  srcPanel.querySelector("#btn-media-run").onclick = async () => {
    mediaBusy = true; mediaProg = { stage: t("processing"), percent: 2 }; renderPage();
    try { mediaResult = await GoftarAPI.transcribeMediaSource(mediaSourceDraft); mediaProg = { stage: "", percent: 100 }; }
    catch (e) { showNotice(String(e)); mediaProg = { stage: "", percent: 0 }; }
    finally { mediaBusy = false; renderPage(); }
  };

  if (mediaResult) {
    const outPanel = document.createElement("div");
    outPanel.className = "panel";
    const shownText = mediaViewMode === "srt" ? mediaResult.srt_text : mediaResult.full_text;
    outPanel.innerHTML = `
      <div class="panel-head">
        <div class="row-flex">
          <button class="glass-pill-btn ${mediaViewMode === "text" ? "turquoise" : ""}" id="btn-mv-text">${t("mediaTabText")}</button>
          <button class="glass-pill-btn ${mediaViewMode === "srt" ? "turquoise" : ""}" id="btn-mv-srt">${t("mediaTabSrt")}</button>
        </div>
        <span class="setting-sub">${mediaResult.audio_sec.toFixed(1)} s · ${mediaResult.duration_ms} ms</span>
      </div>
      <div style="padding:12px 15px;">
        <textarea class="control-textarea" rows="8" readonly style="${mediaViewMode === "srt" ? "direction:ltr; text-align:left;" : ""}">${shownText}</textarea>
        <div class="row-flex" style="margin-top:10px;">
          <button class="glass-pill-btn turquoise" id="btn-m-copy">${t("copy")}</button>
          <button class="glass-pill-btn" id="btn-m-save-txt">${t("mediaSaveTxt")}</button>
          <button class="glass-pill-btn" id="btn-m-save-srt">${t("mediaSaveSrt")}</button>
          <button class="icon-bare-btn copy-hover" id="btn-m-speak" title="${t("ttsPlayItem")}">${ICONS.speakerBtn}</button>
        </div>
      </div>
    `;
    outPanel.querySelector("#btn-mv-text").onclick = () => { mediaViewMode = "text"; renderPage(); };
    outPanel.querySelector("#btn-mv-srt").onclick = () => { mediaViewMode = "srt"; renderPage(); };
    outPanel.querySelector("#btn-m-copy").onclick = () => GoftarAPI.copyText(shownText);
    outPanel.querySelector("#btn-m-speak").onclick = () => GoftarAPI.speakText(mediaResult.full_text).catch((e) => showNotice(String(e)));
    outPanel.querySelector("#btn-m-save-txt").onclick = async () => { try { const p = await GoftarAPI.saveMediaOutput("txt", mediaResult.full_text); showNotice(`${t("mediaSavedAt")}\n${p}`); } catch (e) { showNotice(String(e)); } };
    outPanel.querySelector("#btn-m-save-srt").onclick = async () => { try { const p = await GoftarAPI.saveMediaOutput("srt", mediaResult.srt_text); showNotice(`${t("mediaSavedAt")}\n${p}`); } catch (e) { showNotice(String(e)); } };
    wrap.appendChild(outPanel);
  }
  return wrap;
}

function fmtOffset(ms) {
  const s = Math.floor((ms || 0) / 1000);
  const m = String(Math.floor(s / 60)).padStart(2, "0");
  const r = String(s % 60).padStart(2, "0");
  return `${m}:${r}`;
}

function renderMeetings() {
  const wrap = document.createElement("div");
  wrap.className = "history-layout";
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

  wrap.querySelector("#meet-auto-panel").appendChild(
    makeToggleRow(t("meetAutoDetectLabel"), t("meetAutoDetectSub"), config.meeting_auto_detect ?? true, ICONS.rCall, async (val) => {
      config.meeting_auto_detect = val;
      await persistConfig();
    }, "row-meet-auto")
  );

  const srcRow = makePopoverRow("", "", [
    { value: "both", label: t("meetSrcBoth") },
    { value: "system", label: t("meetSrcSys") },
    { value: "mic", label: t("meetSrcMic") },
  ], meetingSource, meetingActive, ICONS.rVolume, async (val) => { meetingSource = val; renderPage(); });
  srcRow.style.padding = "2px 0";
  srcRow.style.borderBottom = "none";
  wrap.querySelector("#meet-src-slot").appendChild(srcRow);

  const titleIn = wrap.querySelector("#meet-title-in");
  titleIn.oninput = () => { meetingTitleDraft = titleIn.value; };
  wrap.querySelector("#btn-meet-toggle").onclick = async () => {
    if (!meetingActive) {
      try {
        liveSegments = [];
        await GoftarAPI.startMeeting(titleIn.value, meetingSource);
        meetingActive = true; meetingStartTime = Date.now();
        meetingTimerId = setInterval(() => {
          const clk = document.getElementById("meet-clock");
          if (clk && meetingActive) clk.textContent = fmtOffset(Date.now() - meetingStartTime);
        }, 1000);
        renderPage();
      } catch (e) { showNotice(String(e)); }
    } else {
      try {
        if (meetingTimerId) { clearInterval(meetingTimerId); meetingTimerId = null; }
        const saved = await GoftarAPI.stopMeeting();
        meetingActive = false; meetingTitleDraft = ""; selectedMeetingId = saved.id;
        meetingsList = await GoftarAPI.getMeetings();
        renderPage();
      } catch (e) { meetingActive = false; showNotice(String(e)); renderPage(); }
    }
  };

  const listBox = wrap.querySelector("#meet-list-box");
  const detailSide = wrap.querySelector("#meet-detail-side");
  if (!meetingsList.length && !meetingActive) {
    listBox.innerHTML = `<div class="panel" style="padding:18px; text-align:center;"><div style="font-size:12.5px; font-weight:500; margin-bottom:4px;">${t("meetEmpty")}</div><div class="setting-sub">${t("meetEmptySub")}</div></div>`;
  } else if (meetingsList.length) {
    const lp = document.createElement("div");
    lp.className = "panel";
    meetingsList.forEach((m) => {
      const row = document.createElement("div");
      row.className = `hist-list-item ${!meetingActive && m.id === selectedMeetingId ? "selected" : ""}`;
      row.onclick = () => { selectedMeetingId = m.id; renderPage(); };
      row.innerHTML = `<div class="hist-snippet">${m.title}</div><div class="row-flex" style="justify-content:space-between;"><span class="setting-sub">${fmtOffset(m.duration_ms)} · ${m.segments.length}</span><button class="icon-bare-btn del-hover" title="${t("del")}">${ICONS.trash}</button></div>`;
      row.querySelector("button").onclick = (e) => { e.stopPropagation(); GoftarAPI.deleteMeeting(m.id); };
      lp.appendChild(row);
    });
    listBox.appendChild(lp);
  }

  if (meetingActive) {
    const segsHtml = liveSegments.length
      ? liveSegments.map((s) => `<div style="margin-bottom:8px;"><span class="ver-tag" style="margin-inline-end:6px;">${fmtOffset(s.offset_ms)}</span>${s.speaker ? `<strong style="color:var(--ice); margin-inline-end:6px;">${s.speaker}:</strong>` : ""}<span class="selectable">${s.text}</span></div>`).join("")
      : `<div class="setting-sub">${t("listening")}</div>`;
    detailSide.innerHTML = `<div class="hist-detail-card" style="max-width:100%;"><div class="panel" style="padding:16px;"><div style="font-weight:600; margin-bottom:12px;">${meetingTitleDraft || t("navMeetings")}</div><div id="live-meet-segs">${segsHtml}</div></div></div>`;
  } else {
    if (!selectedMeetingId && meetingsList.length) selectedMeetingId = meetingsList[0].id;
    const sel = meetingsList.find((m) => m.id === selectedMeetingId);
    if (sel) {
      const segsHtml = sel.segments.map((s) => `<div style="margin-bottom:8px;"><span class="ver-tag" style="margin-inline-end:6px;">${fmtOffset(s.offset_ms)}</span>${s.speaker ? `<strong style="color:var(--ice); margin-inline-end:6px;">${s.speaker}:</strong>` : ""}<span class="selectable">${s.text}</span></div>`).join("");
      detailSide.innerHTML = `
        <div class="hist-detail-card" style="max-width:100%;">
          <div class="panel" style="padding:16px;">
            <div class="row-flex" style="justify-content:space-between; margin-bottom:12px;">
              <strong>${sel.title}</strong>
              <div class="row-flex">
                <button class="glass-pill-btn turquoise" id="btn-meet-sum" ${meetingSummarizing ? "disabled" : ""}>${meetingSummarizing ? t("meetSummarizing") : t("meetSummarize")}</button>
                <button class="glass-pill-btn" id="btn-meet-md">${t("meetExportMd")}</button>
              </div>
            </div>
            ${sel.summary ? `<div style="padding:12px; border-radius:10px; background:var(--turquoise-soft); margin-bottom:14px;"><div class="row-flex" style="justify-content:space-between; margin-bottom:6px;"><strong style="color:var(--turquoise); font-size:12px;">${t("meetSummaryHead")}</strong><button class="icon-bare-btn copy-hover" id="btn-meet-speak" title="${t("ttsPlayItem")}">${ICONS.speakerBtn}</button></div><div class="selectable" style="white-space:pre-wrap; line-height:1.7;">${sel.summary}</div></div>` : ""}
            <div style="max-height:360px; overflow-y:auto;">${segsHtml}</div>
          </div>
        </div>
      `;
      detailSide.querySelector("#btn-meet-sum").onclick = async () => {
        meetingSummarizing = true; renderPage();
        try { await GoftarAPI.summarizeMeeting(sel.id); meetingsList = await GoftarAPI.getMeetings(); }
        catch (e) { showNotice(String(e)); }
        finally { meetingSummarizing = false; renderPage(); }
      };
      detailSide.querySelector("#btn-meet-md").onclick = async () => {
        try { const p = await GoftarAPI.exportMeetingMd(sel.id); showNotice(`${t("mediaSavedAt")}\n${p}`); } catch (e) { showNotice(String(e)); }
      };
      const spk = detailSide.querySelector("#btn-meet-speak");
      if (spk) spk.onclick = () => GoftarAPI.speakText(sel.summary).catch((e) => showNotice(String(e)));
    } else {
      detailSide.innerHTML = ICONS.shamsehWatermark;
    }
  }
  return wrap;
}

function renderLabs() {
  const wrap = document.createElement("div");

  // کارت ساده وضعیت سیستم
  const tierKey = hwInfo?.recommendation_reason === "strong" ? "tierStrong"
    : hwInfo?.recommendation_reason === "balanced" ? "tierBalanced" : "tierLight";
  const recMeta = modelDisplayMeta(hwInfo?.recommended_model || "");
  const curMeta = modelDisplayMeta(config.model_name);

  wrap.appendChild(makeSectionBar(t("hwHead"), ""));
  const hwPanel = document.createElement("div");
  hwPanel.className = "panel";
  hwPanel.innerHTML = `
    <div class="setting-row">
      <div class="setting-lead">
        ${ICONS.rCpu}
        <div class="setting-meta">
          <span class="setting-label">${t(tierKey)}</span>
          <span class="setting-sub">${t("tierRecPrefix")} ${recMeta.family} ${recMeta.variant}</span>
        </div>
      </div>
    </div>
  `;
  hwPanel.appendChild(
    makeModalRow(t("modelsHead"), "", `${curMeta.family} · ${curMeta.variant}`, ICONS.rBrain, "", openModelsModal, "row-labs-models")
  );
  wrap.appendChild(hwPanel);

  // پنل لایه ۴
  wrap.appendChild(makeSectionBar(t("layer4Head"), ""));
  const l4Panel = document.createElement("div");
  l4Panel.className = "panel";
  l4Panel.dataset.searchId = "row-l4-cfg";
  l4Panel.appendChild(
    makeToggleRow(t("l4ModeLabel"), t("l4LocalSub"), config.layer4_enabled ?? false, ICONS.rSparkles, async (val) => {
      config.layer4_enabled = val;
      await persistConfig();
    })
  );

  const providers = [
    { value: "builtin_llama", label: t("l4Builtin"), endpoint: "http://127.0.0.1:18432/v1/chat/completions", model: "qwen2.5-1.5b-instruct-q4_k_m.gguf" },
    { value: "ollama", label: t("l4Ollama"), endpoint: "http://127.0.0.1:11434/v1/chat/completions", model: "qwen2.5:1.5b" },
    { value: "gemini", label: t("l4Gemini"), endpoint: "", model: "gemini-2.5-flash" },
    { value: "openai_compat", label: t("l4OpenAiCompat"), endpoint: "https://api.x.ai/v1/chat/completions", model: "grok-3-mini" },
  ];
  const curProv = providers.find((p) => p.value === (config.layer4_provider || "ollama")) || providers[0];
  l4Panel.appendChild(
    makeModalRow(t("l4Provider"), "", curProv.label, ICONS.rCloud, "", () => {
      openPickerModal(t("l4Provider"), providers, curProv.value, async (val) => {
        const picked = providers.find((p) => p.value === val);
        config.layer4_provider = val;
        if (picked) { config.layer4_endpoint = picked.endpoint; config.layer4_model = picked.model; }
        l4StatusBadge = ""; l4StatusOk = null;
        await persistConfig(); renderPage();
      });
    })
  );

  if (config.layer4_provider === "builtin_llama") {
    const bRow = document.createElement("div");
    bRow.className = "setting-row";
    const ready = llamaStatus && llamaStatus.engine_installed && llamaStatus.model_installed;
    const bSub = llamaProgText || (ready ? t("l4BuiltinReady") : "Qwen2.5-1.5B");
    bRow.innerHTML = `<div class="setting-lead">${ICONS.rCpu}<div class="setting-meta"><span class="setting-label">${t("l4Builtin")}</span><span class="setting-sub" id="llama-sub-txt">${bSub}</span></div></div>`;
    if (!ready) {
      const dlB = document.createElement("button");
      dlB.className = "glass-pill-btn turquoise"; dlB.textContent = t("l4SetupBuiltin");
      dlB.onclick = async () => {
        dlB.disabled = true;
        try { await GoftarAPI.setupBuiltinLlama(); llamaStatus = await GoftarAPI.getBuiltinLlamaStatus(); llamaProgText = ""; }
        catch (err) { showNotice(String(err)); llamaProgText = ""; }
        renderPage();
      };
      bRow.appendChild(dlB);
    }
    l4Panel.appendChild(bRow);
  }

  const modelRow = document.createElement("div");
  modelRow.className = "setting-row";
  modelRow.innerHTML = `<div class="setting-lead">${ICONS.rBrain}<div class="setting-meta"><span class="setting-label">${t("l4Model")}</span></div></div>`;
  const mControls = document.createElement("div");
  mControls.className = "row-flex";
  const mInput = document.createElement("input");
  mInput.className = "control-input"; mInput.style.direction = "ltr"; mInput.value = config.layer4_model || "qwen2.5:1.5b";
  mInput.onchange = async () => { config.layer4_model = mInput.value.trim(); if (await persistConfig()) l4StatusBadge = t("l4Saved"); renderPage(); };
  mControls.appendChild(mInput);
  if ((config.layer4_provider || "ollama") === "ollama") {
    const scanBtn = document.createElement("button");
    scanBtn.className = "glass-pill-btn"; scanBtn.textContent = t("l4DetectOllama");
    scanBtn.onclick = async () => {
      try {
        const found = await GoftarAPI.detectOllamaModels();
        if (!found.length) { showNotice("Ollama model not found"); return; }
        openPickerModal(t("l4Model"), found.map((n) => ({ value: n, label: n })), config.layer4_model, async (v) => {
          config.layer4_model = v; await persistConfig(); renderPage();
        });
      } catch (err) { showNotice(String(err)); }
    };
    mControls.appendChild(scanBtn);
  }
  modelRow.appendChild(mControls);
  l4Panel.appendChild(modelRow);

  let epIn = null;
  if ((config.layer4_provider || "ollama") !== "gemini" && config.layer4_provider !== "builtin_llama") {
    const epRow = document.createElement("div");
    epRow.className = "setting-row";
    epRow.innerHTML = `<div class="setting-lead">${ICONS.rGlobe}<div class="setting-meta"><span class="setting-label">${t("l4Endpoint")}</span></div></div>`;
    epIn = document.createElement("input");
    epIn.className = "control-input"; epIn.style.width = "240px"; epIn.style.direction = "ltr"; epIn.value = config.layer4_endpoint || "";
    epIn.onchange = async () => { config.layer4_endpoint = epIn.value.trim(); if (await persistConfig()) l4StatusBadge = t("l4Saved"); renderPage(); };
    epRow.appendChild(epIn); l4Panel.appendChild(epRow);
  }

  let keyIn = null;
  if ((config.layer4_provider || "ollama") !== "ollama" && config.layer4_provider !== "builtin_llama") {
    const keyRow = document.createElement("div");
    keyRow.className = "setting-row";
    keyRow.innerHTML = `<div class="setting-lead">${ICONS.rKey}<div class="setting-meta"><span class="setting-label">${t("l4ApiKey")}</span></div></div>`;
    keyIn = document.createElement("input");
    keyIn.className = "control-input"; keyIn.type = "password"; keyIn.style.width = "240px"; keyIn.style.direction = "ltr"; keyIn.value = config.layer4_api_key || "";
    keyIn.onchange = async () => { config.layer4_api_key = keyIn.value.trim(); if (await persistConfig()) l4StatusBadge = t("l4Saved"); renderPage(); };
    keyRow.appendChild(keyIn); l4Panel.appendChild(keyRow);
  }

  const cpRow = document.createElement("div");
  cpRow.className = "setting-row";
  cpRow.style.flexDirection = "column"; cpRow.style.alignItems = "stretch";
  cpRow.innerHTML = `<span class="setting-lead" style="margin-bottom:6px;">${ICONS.rType}<span class="setting-label">${t("l4CustomPrompt")}</span></span>`;
  const cpArea = document.createElement("textarea");
  cpArea.className = "control-textarea"; cpArea.rows = 2; cpArea.placeholder = t("l4CustomPromptPh"); cpArea.value = config.layer4_custom_prompt || "";
  cpArea.onchange = async () => { config.layer4_custom_prompt = cpArea.value; if (await persistConfig()) l4StatusBadge = t("l4Saved"); renderPage(); };
  cpRow.appendChild(cpArea); l4Panel.appendChild(cpRow);

  const testRow = document.createElement("div");
  testRow.className = "setting-row";
  const statusColor = l4StatusOk === true ? "var(--turquoise)" : l4StatusOk === false ? "var(--danger)" : "var(--text-dim)";
  const statusText = l4StatusBadge || (config.layer4_api_key ? t("l4Saved") : "");
  testRow.innerHTML = `<span class="setting-sub" style="color:${statusColor};">${statusText}</span>`;
  const testBtn = document.createElement("button");
  testBtn.className = "glass-pill-btn turquoise"; testBtn.textContent = t("l4SaveAndTest");
  testBtn.onclick = async () => {
    config.layer4_model = mInput.value.trim();
    config.layer4_custom_prompt = cpArea.value;
    if (epIn) config.layer4_endpoint = epIn.value.trim();
    if (keyIn) config.layer4_api_key = keyIn.value.trim();
    await persistConfig();
    l4StatusOk = null; l4StatusBadge = t("l4Testing"); renderPage();
    try {
      const res = await GoftarAPI.testLayer4Connection();
      l4StatusOk = res.ok; l4StatusBadge = res.ok ? `${t("l4Connected")} · ${res.latency_ms} ms` : res.message;
      if (!res.ok) showNotice(res.message);
    } catch (err) { l4StatusOk = false; l4StatusBadge = String(err); showNotice(String(err)); }
    renderPage();
  };
  testRow.appendChild(testBtn); l4Panel.appendChild(testRow);
  wrap.appendChild(l4Panel);
  return wrap;
}

function openWhatsNewModal() {
  const isEn = effectiveLang() === "en";
  const releases = [
    {
      ver: "v0.5.0-beta",
      date: isEn ? "Dec 24, 2026" : "۳ دی ۱۴۰۵",
      features: [
        { text: isEn ? "Auto-detect calls in Chrome, Discord & Telegram with live floating prompt" : "تشخیص خودکار میکروفون در Chrome و Discord برای ضبط فوری جلسه", tab: "meetings", cta: isEn ? "Open Meetings" : "باز کردن جلسات" },
        { text: isEn ? "Meetings workspace with Mic + System Loopback and AI summary" : "بخش جلسات با ضبط همزمان میکروفون و صدای سیستم + خلاصه‌سازی", tab: "meetings", cta: isEn ? "Meetings" : "جلسات" },
        { text: isEn ? "Collapsible sidebar, global settings search & horizontal model cards" : "سایدبار جمع‌شو، جستجوی تنظیمات و کارت‌های افقی انتخاب مدل", tab: "labs", cta: isEn ? "Browse Models" : "انتخاب مدل" },
      ],
    },
    {
      ver: "v0.4.5-beta",
      date: isEn ? "Dec 24, 2026" : "۳ دی ۱۴۰۵",
      features: [
        { text: isEn ? "Audio, Video & YouTube transcription with SRT export" : "تبدیل فایل صوتی، ویدیویی و یوتیوب به متن و زیرنویس SRT", tab: "media", cta: isEn ? "Open Media" : "باز کردن رسانه" },
      ],
    },
    {
      ver: "v0.4.0-beta",
      date: isEn ? "Dec 21, 2026" : "۱ دی ۱۴۰۵",
      features: [
        { text: isEn ? "Persian Text-to-Speech via Offline Piper & Gemini TTS" : "تبدیل متن به صدا با موتور آفلاین Piper و Gemini TTS", tab: "tts", cta: isEn ? "Open Voice" : "باز کردن گوینده" },
      ],
    },
  ];

  whatsNewList.innerHTML = "";
  releases.forEach((rel) => {
    const box = document.createElement("div");
    box.className = "wn-release";
    box.innerHTML = `<div class="row-flex" style="justify-content:space-between; margin-bottom:6px;"><span class="ver-tag">${rel.ver}</span><span class="setting-sub">${rel.date}</span></div>`;
    rel.features.forEach((f) => {
      const row = document.createElement("div");
      row.className = "wn-feature-row";
      row.innerHTML = `<span>• ${f.text}</span>`;
      if (f.tab) {
        const jump = document.createElement("button");
        jump.className = "glass-pill-btn turquoise"; jump.style.padding = "3px 9px"; jump.style.fontSize = "10.5px";
        jump.textContent = f.cta;
        jump.onclick = () => { whatsNewModal.classList.remove("open"); activeTab = f.tab; renderNav(); renderPage(); };
        row.appendChild(jump);
      }
      box.appendChild(row);
    });
    whatsNewList.appendChild(box);
  });
  whatsNewModal.classList.add("open");
}

function updateStageTitle() {
  const titleMap = {
    general: t("navGeneral"), output: t("navOutput"), history: t("navHistory"),
    tts: t("navTts"), media: t("navMedia"), meetings: t("navMeetings"), labs: t("navLabs"),
  };
  document.getElementById("stage-page-title").textContent = titleMap[activeTab] || "";
}

function renderPage() {
  updateStageTitle();
  viewport.classList.toggle("no-pad", activeTab === "history" || activeTab === "meetings");
  pageRoot.innerHTML = "";
  let node;
  if (activeTab === "general") node = renderGeneral();
  else if (activeTab === "output") node = renderOutput();
  else if (activeTab === "history") node = renderHistory();
  else if (activeTab === "tts") node = renderTts();
  else if (activeTab === "media") node = renderMedia();
  else if (activeTab === "meetings") node = renderMeetings();
  else node = renderLabs();
  pageRoot.appendChild(node);

  if (pendingHighlightId) {
    const id = pendingHighlightId;
    pendingHighlightId = null;
    requestAnimationFrame(() => {
      const target = pageRoot.querySelector(`[data-search-id="${id}"]`);
      if (target) {
        target.scrollIntoView({ behavior: "smooth", block: "center" });
        target.classList.add("search-glow");
        setTimeout(() => target.classList.remove("search-glow"), 350);
      }
    });
  }
  requestAnimationFrame(updateScrollFade);
}

document.getElementById("btn-toggle-sidebar").onclick = () => {
  appShell.classList.toggle("sidebar-collapsed");
};
document.getElementById("btn-mm-close").onclick = () => modelsModal.classList.remove("open");
document.getElementById("btn-mm-open-dir").onclick = () => GoftarAPI.openModelsFolder();
document.getElementById("btn-mm-dl-cancel").onclick = () => { GoftarAPI.cancelDownload(); document.getElementById("mm-dl-box").style.display = "none"; };
modelsModal.onclick = (e) => { if (e.target === modelsModal) modelsModal.classList.remove("open"); };

document.getElementById("btn-whats-new").onclick = openWhatsNewModal;
document.getElementById("btn-wn-close").onclick = () => whatsNewModal.classList.remove("open");
document.getElementById("btn-wn-github").onclick = () => GoftarAPI.openReleases();
whatsNewModal.onclick = (e) => { if (e.target === whatsNewModal) whatsNewModal.classList.remove("open"); };

document.getElementById("btn-upd-close").onclick = () => updateModal.classList.remove("open");
document.getElementById("btn-upd-gh").onclick = () => {
  if (pendingUpdateInfo?.release_url) GoftarAPI.openExternal(pendingUpdateInfo.release_url);
  else GoftarAPI.openReleases();
};
document.getElementById("btn-upd-install").onclick = async () => {
  if (!pendingUpdateInfo?.download_url) return;
  document.getElementById("upd-prog-box").style.display = "block";
  document.getElementById("btn-upd-install").disabled = true;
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
  const from = document.getElementById("modal-from").value.trim();
  const to = document.getElementById("modal-to").value.trim();
  if (!from || !to) return;
  config.custom_terms.push({ from, to });
  dictModal.classList.remove("open");
  await persistConfig();
  renderPage();
};
dictModal.onclick = (e) => { if (e.target === dictModal) dictModal.classList.remove("open"); };

document.getElementById("btn-picker-close").onclick = () => pickerModal.classList.remove("open");
pickerModal.onclick = (e) => { if (e.target === pickerModal) pickerModal.classList.remove("open"); };
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    dictModal.classList.remove("open");
    pickerModal.classList.remove("open");
    modelsModal.classList.remove("open");
    whatsNewModal.classList.remove("open");
    updateModal.classList.remove("open");
    noticeModal.classList.remove("open");
    searchResEl.classList.remove("open");
    closeAllPopovers();
  }
});

GoftarAPI.onLastTranscription((res) => { lastResult = res; isRecording = false; if (activeTab === "output") renderPage(); });
GoftarAPI.onDictationCancelled(() => { isRecording = false; if (activeTab === "output") renderPage(); });
GoftarAPI.onHistoryUpdated((items) => { historyItems = items; if (activeTab === "history") renderPage(); });
GoftarAPI.onUpdateAvailable((info) => { updateStatusText = info.latest_version; openUpdateModal(info); });
GoftarAPI.onUpdateProgress((p) => {
  const bar = document.getElementById("upd-prog-bar"); const txt = document.getElementById("upd-prog-txt");
  if (bar && txt) { bar.value = p.percent; txt.textContent = `${(p.downloaded_bytes / (1024 * 1024)).toFixed(1)} MB · ${p.percent}%`; }
});
GoftarAPI.onMeetingAutoStarted(async () => {
  meetingActive = true;
  meetingStartTime = Date.now();
  liveSegments = [];
  activeTab = "meetings";
  renderNav();
  renderPage();
});
GoftarAPI.onMeetingSegment((seg) => {
  liveSegments.push(seg);
  if (activeTab === "meetings" && meetingActive) {
    const box = document.getElementById("live-meet-segs");
    if (box) {
      const div = document.createElement("div");
      div.style.marginBottom = "8px";
      div.innerHTML = `<span class="ver-tag" style="margin-inline-end:6px;">${fmtOffset(seg.offset_ms)}</span>${seg.speaker ? `<strong style="color:var(--ice); margin-inline-end:6px;">${seg.speaker}:</strong>` : ""}<span class="selectable">${seg.text}</span>`;
      box.appendChild(div);
    }
  }
});
GoftarAPI.onMeetingsUpdated((items) => { meetingsList = items; if (activeTab === "meetings") renderPage(); });
GoftarAPI.onMediaProgress((p) => {
  mediaProg = { stage: p.stage, percent: p.percent };
  const bar = document.getElementById("media-prog-bar"); const txt = document.getElementById("media-prog-txt"); const sub = document.getElementById("media-tool-sub");
  if (bar) bar.value = p.percent; if (txt) txt.textContent = `${p.stage} · ${p.percent}%`; if (sub) sub.textContent = `${p.stage} · ${p.percent}%`;
});
GoftarAPI.onTtsState((st) => { ttsState = st; if (activeTab === "tts") renderPage(); });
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
  renderPage();
}

init();