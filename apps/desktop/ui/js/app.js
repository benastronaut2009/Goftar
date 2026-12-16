import { GoftarAPI } from "./api.js";
import { ICONS, TEXT } from "./i18n.js";

let activeTab = "general";
let config = null;
let hwInfo = null;
let installedModels = [];
let catalog = [];
let mics = [];
let historyItems = [];
let autostartEnabled = false;
let isRecording = false;
let lastResult = null;
let historySearch = "";
let dlProgressState = null;

// وضعیت انتخابگر کلید ترکیبی
let customMods = { ctrl: false, alt: false, shift: false };
let customMainKey = "";

const viewport = document.getElementById("scroll-viewport");
const pageRoot = document.getElementById("page-root");
const navEl = document.getElementById("sidebar-nav");
const dictModal = document.getElementById("dict-modal");
const pickerModal = document.getElementById("picker-modal");
const pickerTitle = document.getElementById("picker-modal-title");
const pickerList = document.getElementById("picker-modal-list");

const achaemenidSvg = encodeURIComponent(
  `<svg xmlns="http://www.w3.org/2000/svg" width="56" height="44" viewBox="0 0 56 44" fill="none" stroke="#ffffff" stroke-width="0.9"><path d="M0 22L14 8L28 22L14 36Z M28 22L42 8L56 22L42 36Z"/><path d="M14 14L22 22L14 30L6 22Z M42 14L50 22L42 30L34 22Z"/><circle cx="28" cy="22" r="2"/></svg>`
);
document.getElementById("stage-frieze").style.backgroundImage = `url("data:image/svg+xml,${achaemenidSvg}")`;

function t(key) {
  const lang = config?.ui_language === "en" ? "en" : "fa";
  return TEXT[lang][key] || TEXT.fa[key] || key;
}

function sideChevron() {
  return config?.ui_language === "en" ? ICONS.chevronSideEn : ICONS.chevronSideFa;
}

function applyLocaleDirection() {
  const lang = config?.ui_language === "en" ? "en" : "fa";
  document.documentElement.lang = lang;
  document.documentElement.dir = lang === "en" ? "ltr" : "rtl";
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
  if (!e.target.closest(".inline-picker-wrap")) {
    closeAllPopovers();
  }
});

// باز کردن پنجره Liquid Glass برای انتخاب موارد مهم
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

// ساخت دکمه بدون کادر که با کلیک پنجره Liquid Glass باز می‌کند
function makeModalRow(label, sub, displayVal, iconHtml, onClick) {
  const row = document.createElement("div");
  row.className = "setting-row";
  row.innerHTML = `<div class="setting-meta"><span class="setting-label">${label}</span>${sub ? `<span class="setting-sub">${sub}</span>` : ""}</div>`;

  const btn = document.createElement("button");
  btn.className = "picker-trigger";
  btn.innerHTML = `${iconHtml || ""}<span>${displayVal}</span>${sideChevron()}`;
  btn.onclick = onClick;
  row.appendChild(btn);
  return row;
}

// ساخت دکمه بدون کادر که زیر خودش پاپ‌آپ کوچک Liquid Glass باز می‌کند
function makePopoverRow(label, sub, options, currentVal, disabled, onSelect) {
  const row = document.createElement("div");
  row.className = "setting-row";
  row.innerHTML = `<div class="setting-meta"><span class="setting-label">${label}</span>${sub ? `<span class="setting-sub">${sub}</span>` : ""}</div>`;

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

function renderNav() {
  const items = [
    { id: "general", label: t("navGeneral"), icon: ICONS.general },
    { id: "output", label: t("navOutput"), icon: ICONS.output },
    { id: "history", label: t("navHistory"), icon: ICONS.history },
    { id: "meetings", label: t("navMeetings"), icon: ICONS.meetings, soon: true },
    { id: "labs", label: t("navLabs"), icon: ICONS.labs },
  ];
  navEl.innerHTML = "";
  items.forEach((it) => {
    const btn = document.createElement("button");
    btn.className = `nav-btn ${activeTab === it.id ? "active" : ""}`;
    btn.innerHTML = `${it.icon}<span>${it.label}</span>${it.soon ? `<span class="pill-soon">${t("soon")}</span>` : ""}`;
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
    alert(String(e));
    return false;
  }
}

function makeToggleRow(label, sub, checked, onChange) {
  const row = document.createElement("div");
  row.className = "setting-row";
  row.innerHTML = `<div class="setting-meta"><span class="setting-label">${label}</span>${sub ? `<span class="setting-sub">${sub}</span>` : ""}</div>`;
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

function syncCustomFromConfig() {
  const parts = config.hotkey.split("+").map((p) => p.trim());
  customMods.ctrl = parts.includes("Ctrl") || parts.includes("ControlLeft") || parts.includes("ControlRight");
  customMods.alt = parts.includes("Alt") || parts.includes("AltLeft") || parts.includes("AltRight");
  customMods.shift = parts.includes("Shift") || parts.includes("ShiftLeft") || parts.includes("ShiftRight");
  customMainKey = parts.find((p) => !["Ctrl","Alt","Shift","Super","AltLeft","AltRight","ControlLeft","ControlRight","ShiftLeft","ShiftRight"].includes(p)) || "";
}

function makeSectionBar(title, hint) {
  const bar = document.createElement("div");
  bar.className = "section-bar";
  bar.innerHTML = `<span>${title}</span><span class="side-hint">${hint || ""}</span>`;
  return bar;
}

function renderGeneral() {
  const wrap = document.createElement("div");

  wrap.appendChild(makeSectionBar(t("shortcutSection"), t("shortcutSideHint")));
  const hkPanel = document.createElement("div");
  hkPanel.className = "panel";

  const modeLabel = config.hotkey_mode === "hold" ? t("modeHold") : t("modeToggle");
  hkPanel.appendChild(
    makeModalRow(t("hotkeyMode"), t("hotkeyModeSub"), modeLabel, "", () => {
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
    })
  );

  const presets = [
    { value: "AltRight|hold", label: "AltRight (Hold)" },
    { value: "AltLeft|hold", label: "AltLeft (Hold)" },
    { value: "Ctrl+Slash|toggle", label: "Ctrl + / (Toggle)" },
    { value: "Ctrl+Alt+Space|toggle", label: "Ctrl + Alt + Space (Toggle)" },
    { value: "Alt+Shift+Space|toggle", label: "Shift + Alt + Space (Toggle)" },
    { value: "F9|toggle", label: "F9 (Toggle)" },
  ];
  hkPanel.appendChild(
    makeModalRow(t("quickPresets"), t("quickPresetsSub"), config.hotkey, "", () => {
      openPickerModal(
        t("quickPresets"),
        presets,
        `${config.hotkey}|${config.hotkey_mode}`,
        async (val) => {
          const [hk, md] = val.split("|");
          config.hotkey = hk;
          config.hotkey_mode = md;
          syncCustomFromConfig();
          await persistConfig();
          renderPage();
        }
      );
    })
  );

  // ردیف ساخت ترکیب دلخواه با کلیدهای مکانیکی Liquid Glass (مثل عکس ۱ و ۲)
  const customRow = document.createElement("div");
  customRow.className = "setting-row";
  customRow.innerHTML = `<div class="setting-meta"><span class="setting-label">${t("customCombo")}</span><span class="setting-sub">${t("customComboSub")}</span></div>`;

  const customControls = document.createElement("div");
  customControls.className = "row-flex";

  const dock = document.createElement("div");
  dock.className = "keycap-dock";
  [
    { key: "ctrl", label: "Ctrl" },
    { key: "alt", label: "Alt" },
    { key: "shift", label: "Shift" },
  ].forEach((m) => {
    const kbtn = document.createElement("button");
    kbtn.className = `keycap-btn ${customMods[m.key] ? "active" : ""}`;
    kbtn.textContent = m.label;
    kbtn.onclick = () => {
      customMods[m.key] = !customMods[m.key];
      kbtn.classList.toggle("active", customMods[m.key]);
    };
    dock.appendChild(kbtn);
  });

  const mainKeyOptions = [
    { value: "", label: t("onlyMods") },
    { value: "Space", label: "Space" },
    { value: "Slash", label: "/ (Slash)" },
    { value: "Period", label: ". (Period)" },
    { value: "Comma", label: ", (Comma)" },
    { value: "Semicolon", label: "; (Semicolon)" },
    { value: "Backquote", label: "` (Backquote)" },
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
  mainKeyTrigger.onclick = () => {
    openPickerModal(t("pickKeyTitle"), mainKeyOptions, customMainKey, async (val) => {
      customMainKey = val;
      renderPage();
    });
  };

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
  hkPanel.appendChild(customRow);

  // --- پنل صدا، سیستم و ظاهر ---
  const sysPanel = document.createElement("div");
  sysPanel.className = "panel";

  const micDisplay = config.input_device || t("sysDefault");
  sysPanel.appendChild(
    makeModalRow(t("micLabel"), t("micSub"), micDisplay, ICONS.micSmall, () => {
      const opts = [
        { value: "", label: t("sysDefault") },
        ...mics.map((m) => ({ value: m, label: m })),
      ];
      openPickerModal(t("micLabel"), opts, config.input_device || "", async (val) => {
        config.input_device = val || null;
        await persistConfig();
        renderPage();
      });
    })
  );

  const gpuOptions = (hwInfo?.gpus?.length ? hwInfo.gpus : [{ index: 0, name: "Default GPU 0", vram_mb: 0 }, { index: 1, name: "Secondary GPU 1", vram_mb: 0 }])
    .map((g) => ({
      value: String(g.index),
      label: `${g.index} — ${g.name}`,
      sub: g.vram_mb ? `${g.vram_mb} MB VRAM` : "",
    }));
  const activeGpuObj = gpuOptions.find((g) => g.value === String(config.gpu_device ?? 0)) || gpuOptions[0];
  sysPanel.appendChild(
    makeModalRow(t("gpuDevice"), t("gpuSub"), activeGpuObj.label, "", () => {
      openPickerModal(t("gpuDevice"), gpuOptions, String(config.gpu_device ?? 0), async (val) => {
        config.gpu_device = parseInt(val, 10) || 0;
        await persistConfig();
        renderPage();
      });
    })
  );

  sysPanel.appendChild(
    makePopoverRow(
      t("hudPos"),
      "",
      [
        { value: "bottom", label: t("hudBottom") },
        { value: "top", label: t("hudTop") },
      ],
      config.hud_position || "bottom",
      false,
      async (val) => {
        config.hud_position = val;
        await persistConfig();
        renderPage();
      }
    )
  );

  sysPanel.appendChild(
    makePopoverRow(
      t("uiLang"),
      "",
      [
        { value: "fa", label: "فارسی (RTL)" },
        { value: "en", label: "English (LTR)" },
      ],
      config.ui_language || "fa",
      false,
      async (val) => {
        config.ui_language = val;
        await persistConfig();
        renderPage();
      }
    )
  );

  sysPanel.appendChild(
    makePopoverRow(
      t("uiTheme"),
      "",
      [
        { value: "dark", label: t("themeDark") },
        { value: "light", label: t("themeLightSoon") },
      ],
      "dark",
      true,
      async () => {}
    )
  );

  sysPanel.appendChild(
    makeToggleRow(t("gpuEnable"), t("gpuEnableSub"), config.use_gpu, async (val) => {
      config.use_gpu = val;
      await persistConfig();
    })
  );

  sysPanel.appendChild(
    makeToggleRow(t("autostart"), t("autostartSub"), autostartEnabled, async (val, inp) => {
      autostartEnabled = await GoftarAPI.setAutostart(val);
      inp.checked = autostartEnabled;
    })
  );

  wrap.appendChild(hkPanel);
  wrap.appendChild(sysPanel);
  return wrap;
}

function renderOutput() {
  const wrap = document.createElement("div");
  wrap.innerHTML = `
    <div class="panel">
      <div class="panel-head">
        <span>${t("liveTestHead")} · <span style="color:var(--text-dim); font-size:11px;">${config.model_name}</span></span>
        <div class="row-flex">
          <button class="glass-pill-btn ${isRecording ? "" : "turquoise"}" id="btn-live-mic">${isRecording ? t("stopMic") : t("startMic")}</button>
          ${isRecording ? `<button class="glass-pill-btn" id="btn-live-cancel">${t("cancelMic")}</button>` : ""}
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
      <div class="setting-row">
        <span class="setting-sub">${t("dictHead")}</span>
        <button class="glass-pill-btn turquoise" id="btn-open-dict-modal">${t("addRule")}</button>
      </div>
      <div id="dict-rows"></div>
    </div>

    <div class="section-bar"><span>${t("sandboxHead")}</span><span class="side-hint">${t("sandboxSideHint")}</span></div>
    <div class="panel">
      <div class="setting-row" style="gap:10px;">
        <span class="setting-sub" style="flex-shrink:0;">${t("tryLabel")}</span>
        <input class="control-input" id="sandbox-in" style="flex:1;" value="سلام ویرگول صفر ممیز یک ممیز شش و میخواستم برم ولی" />
      </div>
      <div class="setting-row">
        <p class="selectable" id="sandbox-out" style="margin:0; color:var(--turquoise); white-space:pre-wrap;"></p>
      </div>
    </div>
  `;

  wrap.querySelector("#btn-live-mic").onclick = async () => {
    if (!isRecording) {
      isRecording = true;
      renderPage();
      try {
        await GoftarAPI.startRecording();
      } catch (e) {
        isRecording = false;
        alert(String(e));
        renderPage();
      }
    } else {
      isRecording = false;
      renderPage();
      await GoftarAPI.stopAndTranscribe().catch((e) => alert(String(e)));
    }
  };
  const cancelBtn = wrap.querySelector("#btn-live-cancel");
  if (cancelBtn) cancelBtn.onclick = () => GoftarAPI.cancelRecording();

  const rules = wrap.querySelector("#rules-panel");
  rules.appendChild(makeToggleRow(t("ruleAutoPunct"), t("ruleAutoPunctSub"), config.auto_punctuate ?? true, async (v) => { config.auto_punctuate = v; await persistConfig(); updateSandbox(); }));
  rules.appendChild(makeToggleRow(t("ruleSpokenPunct"), t("ruleSpokenPunctSub"), config.spoken_punctuation ?? true, async (v) => { config.spoken_punctuation = v; await persistConfig(); updateSandbox(); }));
  rules.appendChild(makeToggleRow(t("ruleZwnj"), t("ruleZwnjSub"), config.normalize_half_space, async (v) => { config.normalize_half_space = v; await persistConfig(); updateSandbox(); }));
  rules.appendChild(makeToggleRow(t("ruleNumbers"), t("ruleNumbersSub"), config.convert_numbers, async (v) => { config.convert_numbers = v; await persistConfig(); updateSandbox(); }));
  rules.appendChild(makeToggleRow(t("ruleTech"), t("ruleTechSub"), config.english_tech_terms, async (v) => { config.english_tech_terms = v; await persistConfig(); updateSandbox(); }));
  rules.appendChild(makeToggleRow(t("rulePaste"), t("rulePasteSub"), config.auto_paste, async (v) => { config.auto_paste = v; await persistConfig(); }));

  const dictRows = wrap.querySelector("#dict-rows");
  config.custom_terms.forEach((term, idx) => {
    const r = document.createElement("div");
    r.className = "setting-row";
    r.innerHTML = `<span>${term.from} ← <strong style="color:var(--ice); direction:ltr; display:inline-block;">${term.to}</strong></span>`;
    const del = document.createElement("button");
    del.className = "icon-bare-btn del-hover";
    del.innerHTML = ICONS.trash;
    del.onclick = async () => {
      config.custom_terms.splice(idx, 1);
      await persistConfig();
      renderPage();
    };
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
  async function updateSandbox() {
    sbOut.textContent = await GoftarAPI.previewPersian(sbIn.value);
  }
  sbIn.oninput = updateSandbox;
  updateSandbox();

  return wrap;
}

function renderHistory() {
  const wrap = document.createElement("div");
  wrap.className = "history-layout";
  wrap.innerHTML = `
    <div class="history-col">
      <div class="history-toolbar">
        <div class="search-box">
          ${ICONS.search}
          <input id="hist-search" type="text" placeholder="${t("searchHistory")}" value="${historySearch}" />
        </div>
        ${historyItems.length ? `<button class="icon-bare-btn del-hover" id="btn-clear-hist" title="${t("clearAll")}">${ICONS.trash}</button>` : ""}
      </div>
      <div id="hist-container"></div>
    </div>
    <div class="history-ornament-side">
      ${ICONS.shamsehWatermark}
    </div>
  `;

  const container = wrap.querySelector("#hist-container");
  const q = historySearch.trim().toLowerCase();
  const filtered = q ? historyItems.filter((i) => i.text.toLowerCase().includes(q)) : historyItems;

  if (!filtered.length) {
    container.innerHTML = `
      <div class="panel" style="padding:20px; text-align:center;">
        <div style="font-size:12.5px; font-weight:500; margin-bottom:4px;">${t("emptyHistoryTitle")}</div>
        <div class="setting-sub">${t("emptyHistorySub")}</div>
      </div>
    `;
  } else {
    const panel = document.createElement("div");
    panel.className = "panel";
    filtered.forEach((item) => {
      const row = document.createElement("div");
      row.className = "setting-row";
      row.style.flexDirection = "column";
      row.style.alignItems = "stretch";
      row.style.gap = "6px";

      const txt = document.createElement("div");
      txt.className = "selectable";
      txt.style.whiteSpace = "pre-wrap";
      txt.style.fontSize = "12px";
      txt.textContent = item.text;

      const foot = document.createElement("div");
      foot.className = "row-flex";
      foot.style.justifyContent = "space-between";
      const time = new Date(item.timestamp_ms).toLocaleTimeString(config?.ui_language === "en" ? "en-US" : "fa-IR", {
        hour: "2-digit",
        minute: "2-digit",
      });
      const meta = document.createElement("span");
      meta.className = "setting-sub";
      meta.textContent = `${time} · ${item.duration_ms} ms`;

      const btns = document.createElement("div");
      btns.className = "row-flex";
      btns.style.gap = "4px";

      const cp = document.createElement("button");
      cp.className = "icon-bare-btn copy-hover";
      cp.title = t("copy");
      cp.innerHTML = ICONS.clipboard;
      cp.onclick = async () => {
        await GoftarAPI.copyText(item.text);
        cp.classList.add("copy-done");
        cp.innerHTML = ICONS.check;
        setTimeout(() => {
          cp.classList.remove("copy-done");
          cp.innerHTML = ICONS.clipboard;
        }, 1200);
      };

      const dl = document.createElement("button");
      dl.className = "icon-bare-btn del-hover";
      dl.title = t("del");
      dl.innerHTML = ICONS.trash;
      dl.onclick = () => GoftarAPI.deleteHistoryItem(item.id);

      btns.appendChild(cp);
      btns.appendChild(dl);
      foot.appendChild(meta);
      foot.appendChild(btns);
      row.appendChild(txt);
      row.appendChild(foot);
      panel.appendChild(row);
    });
    container.appendChild(panel);
  }

  const clearBtn = wrap.querySelector("#btn-clear-hist");
  if (clearBtn) clearBtn.onclick = () => GoftarAPI.clearHistory();

  const searchEl = wrap.querySelector("#hist-search");
  searchEl.oninput = () => {
    historySearch = searchEl.value;
    renderPage();
    const nextInput = document.getElementById("hist-search");
    if (nextInput) {
      nextInput.focus();
      nextInput.setSelectionRange(historySearch.length, historySearch.length);
    }
  };

  return wrap;
}

function renderMeetings() {
  const wrap = document.createElement("div");
  wrap.innerHTML = `
    <div class="empty-ornament-box">
      ${ICONS.shamsehWatermark}
      <div class="empty-card-glass">
        <div style="margin-bottom:10px;">${ICONS.windcatcherHero}</div>
        <div style="font-size:14px; font-weight:600; margin-bottom:6px;">${t("meetingsCardTitle")}</div>
        <div class="setting-sub" style="margin-bottom:14px; line-height:1.7;">${t("meetingsCardSub")}</div>
        <span class="ver-tag">${t("soon")}</span>
      </div>
    </div>
  `;
  return wrap;
}

function renderLabs() {
  const wrap = document.createElement("div");
  const gpuSummary = hwInfo?.gpus?.map((g) => `${g.name} (${g.vram_mb} MB)`).join(" | ") || "CPU";
  wrap.innerHTML = `
    <div class="panel">
      <div class="panel-head"><span>${t("hwHead")}</span></div>
      <div class="setting-row">
        <div class="setting-meta">
          <span class="setting-label">${hwInfo?.recommendation_reason || ""}</span>
          <span class="setting-sub">${gpuSummary}</span>
        </div>
      </div>
    </div>
    <div class="panel">
      <div class="panel-head">
        <span>${t("modelsHead")}</span>
        <div class="row-flex">
          <button class="glass-pill-btn" id="btn-ref-mod">${t("refresh")}</button>
          <button class="glass-pill-btn" id="btn-open-mod">${t("openFolder")}</button>
        </div>
      </div>
      <div id="labs-catalog"></div>
      <div id="labs-dl-box" style="display:${dlProgressState ? "block" : "none"}; padding:12px 15px; border-top:1px solid var(--border-hairline);">
        <div class="row-flex" style="justify-content:space-between; margin-bottom:6px;">
          <span class="setting-sub" id="labs-dl-text">${dlProgressState ? dlProgressState.label : ""}</span>
          <button class="glass-pill-btn" id="btn-labs-dl-cancel">${t("cancel")}</button>
        </div>
        <progress id="labs-dl-bar" max="100" value="${dlProgressState ? dlProgressState.percent : 0}"></progress>
      </div>
    </div>
    <div class="panel">
      <div class="panel-head"><span>${t("layer4Head")}</span></div>
      <div class="setting-row">
        <div class="setting-meta">
          <span class="setting-label">${t("layer4Local")}</span>
          <span class="setting-sub">${t("layer4LocalSub")}</span>
        </div>
        <span class="pill-soon">${t("soon")}</span>
      </div>
      <div class="setting-row">
        <div class="setting-meta">
          <span class="setting-label">${t("layer4Agents")}</span>
          <span class="setting-sub">${t("layer4AgentsSub")}</span>
        </div>
        <span class="pill-soon">${t("soon")}</span>
      </div>
    </div>
  `;

  const catEl = wrap.querySelector("#labs-catalog");
  catalog.forEach((item) => {
    const isInstalled = installedModels.includes(item.id);
    const isRec = hwInfo?.recommended_model === item.id;
    const row = document.createElement("div");
    row.className = "setting-row";
    row.innerHTML = `
      <div class="setting-meta">
        <span class="setting-label">${item.title} ${isRec ? `<span class="ver-tag" style="margin-inline-start:6px;">${t("recommended")}</span>` : ""}</span>
        <span class="setting-sub">${item.size_label} · ${item.wer_label}</span>
      </div>
    `;
    const btn = document.createElement("button");
    if (isInstalled) {
      btn.className = config.model_name === item.id ? "glass-pill-btn turquoise" : "glass-pill-btn";
      btn.textContent = config.model_name === item.id ? t("activeBtn") : t("selectBtn");
      btn.onclick = async () => {
        config.model_name = item.id;
        await persistConfig();
        renderPage();
      };
    } else {
      btn.className = "glass-pill-btn turquoise";
      btn.textContent = t("downloadBtn");
      btn.onclick = async () => {
        dlProgressState = { percent: 0, label: item.title };
        renderPage();
        try {
          await GoftarAPI.downloadModel(item.id);
          installedModels = await GoftarAPI.listModels();
          config.model_name = item.id;
          dlProgressState = null;
          await persistConfig();
          renderPage();
        } catch (e) {
          dlProgressState = { percent: 0, label: String(e) };
          renderPage();
        }
      };
    }
    row.appendChild(btn);
    catEl.appendChild(row);
  });

  wrap.querySelector("#btn-open-mod").onclick = () => GoftarAPI.openModelsFolder();
  wrap.querySelector("#btn-ref-mod").onclick = async () => {
    installedModels = await GoftarAPI.listModels();
    renderPage();
  };
  wrap.querySelector("#btn-labs-dl-cancel").onclick = () => {
    GoftarAPI.cancelDownload();
    dlProgressState = null;
    renderPage();
  };

  return wrap;
}

function updateStageTitle() {
  const titleMap = {
    general: t("navGeneral"),
    output: t("navOutput"),
    history: t("navHistory"),
    meetings: t("navMeetings"),
    labs: t("navLabs"),
  };
  document.getElementById("stage-page-title").textContent = titleMap[activeTab] || "";
}

function renderPage() {
  updateStageTitle();
  viewport.classList.toggle("no-pad", activeTab === "history");
  pageRoot.innerHTML = "";
  let node;
  if (activeTab === "general") node = renderGeneral();
  else if (activeTab === "output") node = renderOutput();
  else if (activeTab === "history") node = renderHistory();
  else if (activeTab === "meetings") node = renderMeetings();
  else node = renderLabs();
  pageRoot.appendChild(node);
  requestAnimationFrame(updateScrollFade);
}

document.getElementById("btn-whats-new").onclick = () => GoftarAPI.openReleases();
document.getElementById("link-author").onclick = () => GoftarAPI.openExternal("https://github.com/benastronaut2009");
document.getElementById("link-gemini").onclick = () => GoftarAPI.openExternal("https://gemini.google.com/");
document.getElementById("btn-restart").onclick = () => GoftarAPI.restartApp();
document.getElementById("btn-quit").onclick = () => GoftarAPI.quitApp();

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
dictModal.onclick = (e) => {
  if (e.target === dictModal) dictModal.classList.remove("open");
};

document.getElementById("btn-picker-close").onclick = () => pickerModal.classList.remove("open");
pickerModal.onclick = (e) => {
  if (e.target === pickerModal) pickerModal.classList.remove("open");
};
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") {
    dictModal.classList.remove("open");
    pickerModal.classList.remove("open");
    closeAllPopovers();
  }
});

GoftarAPI.onLastTranscription((res) => {
  lastResult = res;
  isRecording = false;
  if (activeTab === "output") renderPage();
});

GoftarAPI.onDictationCancelled(() => {
  isRecording = false;
  if (activeTab === "output") renderPage();
});

GoftarAPI.onHistoryUpdated((items) => {
  historyItems = items;
  if (activeTab === "history") renderPage();
});

GoftarAPI.onDownloadProgress((p) => {
  const mbDone = (p.downloaded_bytes / (1024 * 1024)).toFixed(1);
  const mbTotal = p.total_bytes ? (p.total_bytes / (1024 * 1024)).toFixed(1) : "?";
  dlProgressState = { percent: p.percent, label: `${p.model_name}: ${mbDone} / ${mbTotal} MB (${p.percent}%)` };
  const bar = document.getElementById("labs-dl-bar");
  const txt = document.getElementById("labs-dl-text");
  const box = document.getElementById("labs-dl-box");
  if (box && bar && txt) {
    box.style.display = "block";
    bar.value = p.percent;
    txt.textContent = dlProgressState.label;
  }
});

async function init() {
  const [models, micList, cfg, hw, cat, auto, hist] = await Promise.all([
    GoftarAPI.listModels(),
    GoftarAPI.listMicrophones(),
    GoftarAPI.getConfig(),
    GoftarAPI.getHardware(),
    GoftarAPI.getModelCatalog(),
    GoftarAPI.getAutostart(),
    GoftarAPI.getHistory(),
  ]);
  installedModels = models;
  mics = micList;
  config = cfg;
  hwInfo = hw;
  catalog = cat;
  autostartEnabled = auto;
  historyItems = hist;

  syncCustomFromConfig();
  applyLocaleDirection();
  renderNav();
  renderPage();
}

init();