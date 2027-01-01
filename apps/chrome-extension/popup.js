const BRIDGE = "http://127.0.0.1:18433";
const pill = document.getElementById("conn-pill");
const txtIn = document.getElementById("txt-in");
const revBox = document.getElementById("review-box");
let currentTabUrl = "";

async function checkBridge() {
  try {
    const r = await fetch(`${BRIDGE}/health`);
    if (r.ok) {
      pill.textContent = "متصل به گفتار ✓";
      pill.classList.remove("off");
      return true;
    }
  } catch {}
  pill.textContent = "گفتار باز نیست";
  pill.classList.add("off");
  return false;
}

chrome.tabs.query({ active: true, currentWindow: true }, (tabs) => {
  const url = tabs?.[0]?.url || "";
  currentTabUrl = url;
  if (url.includes("youtube.com/watch")) {
    document.getElementById("yt-card").style.display = "block";
  }
});

document.getElementById("btn-yt").onclick = async () => {
  const btn = document.getElementById("btn-yt");
  btn.textContent = "ارسال شد به گفتار ✓";
  chrome.runtime.sendMessage({ type: "TRANSCRIBE_URL", url: currentTabUrl }, () => {});
};

document.getElementById("btn-fix").onclick = async () => {
  const r = await fetch(`${BRIDGE}/api/persian/process`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ text: txtIn.value })
  });
  const d = await r.json();
  if (d.processed !== undefined) {
    txtIn.value = d.processed;
    revBox.style.display = "none";
  }
};

document.getElementById("btn-pure").onclick = async () => {
  const r = await fetch(`${BRIDGE}/api/persian/analyze`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ text: txtIn.value })
  });
  const d = await r.json();
  const spans = d.spans || [];
  revBox.innerHTML = "";
  spans.forEach((sp, idx) => {
    if (sp.suggestions && sp.suggestions.length) {
      const el = document.createElement("span");
      el.className = "ew";
      el.title = sp.suggestions.join(" / ");
      el.textContent = sp.text;
      el.onclick = () => {
        spans[idx].text = sp.suggestions[0];
        spans[idx].suggestions = [];
        txtIn.value = spans.map((x) => x.text).join("");
        el.replaceWith(document.createTextNode(spans[idx].text));
      };
      revBox.appendChild(el);
    } else {
      revBox.appendChild(document.createTextNode(sp.text));
    }
  });
  revBox.style.display = "block";
};

document.getElementById("btn-speak").onclick = async () => {
  await fetch(`${BRIDGE}/api/tts/speak`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ text: txtIn.value })
  }).catch(() => {});
};

document.getElementById("btn-copy").onclick = async () => {
  await navigator.clipboard.writeText(txtIn.value);
  const b = document.getElementById("btn-copy");
  b.textContent = "کپی شد ✓";
  setTimeout(() => (b.textContent = "کپی"), 1200);
};

checkBridge();