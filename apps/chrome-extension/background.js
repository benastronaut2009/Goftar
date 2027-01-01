const BRIDGE = "http://127.0.0.1:18433";

function toNetscapeCookies(cookies) {
  const lines = ["# Netscape HTTP Cookie File"];
  for (const c of cookies) {
    const domain = c.domain.startsWith(".") ? c.domain : `.${c.domain}`;
    const flag = domain.startsWith(".") ? "TRUE" : "FALSE";
    const secure = c.secure ? "TRUE" : "FALSE";
    const exp = c.expirationDate ? Math.floor(c.expirationDate) : 0;
    lines.push(`${domain}\t${flag}\t${c.path || "/"}\t${secure}\t${exp}\t${c.name}\t${c.value}`);
  }
  return lines.join("\n") + "\n";
}

async function getYoutubeCookiesIfNeeded(url) {
  if (!url || (!url.includes("youtube.com") && !url.includes("youtu.be"))) {
    return null;
  }
  try {
    const cookies = await chrome.cookies.getAll({ domain: "youtube.com" });
    return cookies.length ? toNetscapeCookies(cookies) : null;
  } catch {
    return null;
  }
}

async function sendUrlToGoftar(url) {
  const cookies_txt = await getYoutubeCookiesIfNeeded(url);
  const r = await fetch(`${BRIDGE}/api/media/transcribe-url`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ url, cookies_txt })
  });
  return r.json();
}

chrome.runtime.onInstalled.addListener(() => {
  chrome.contextMenus.create({
    id: "goftar-tts-speak",
    title: "گفتار: خوانش صوتی متن انتخاب‌شده",
    contexts: ["selection"]
  });
  chrome.contextMenus.create({
    id: "goftar-yt-transcribe",
    title: "گفتار: تبدیل این صفحه به متن و زیرنویس SRT",
    contexts: ["page", "link"]
  });
});

chrome.contextMenus.onClicked.addListener(async (info, tab) => {
  if (info.menuItemId === "goftar-tts-speak" && info.selectionText) {
    await fetch(`${BRIDGE}/api/tts/speak`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ text: info.selectionText })
    }).catch(() => {});
  } else if (info.menuItemId === "goftar-yt-transcribe") {
    const url = info.linkUrl || tab?.url || "";
    if (url) {
      await sendUrlToGoftar(url).catch(() => {});
    }
  }
});

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  if (msg?.type === "TRANSCRIBE_URL") {
    sendUrlToGoftar(msg.url)
      .then((data) => sendResponse({ ok: true, data }))
      .catch((err) => sendResponse({ ok: false, error: String(err) }));
    return true;
  }
});