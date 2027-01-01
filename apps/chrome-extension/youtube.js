(() => {
  const BTN_ID = "goftar-yt-btn";

  function injectButton() {
    if (!location.pathname.startsWith("/watch")) return;
    if (document.getElementById(BTN_ID)) return;

    const actions =
      document.querySelector("#above-the-fold #actions #top-level-buttons-computed") ||
      document.querySelector("#top-level-buttons-computed") ||
      document.querySelector("#actions-inner");
    if (!actions) return;

    const btn = document.createElement("button");
    btn.id = BTN_ID;
    btn.textContent = "Goftar · SRT";
    Object.assign(btn.style, {
      height: "36px",
      padding: "0 14px",
      marginInlineStart: "8px",
      borderRadius: "999px",
      border: "1px solid rgba(112, 195, 184, 0.45)",
      background: "rgba(53, 55, 60, 0.92)",
      color: "#5ad6c6",
      fontFamily: "Segoe UI, Tahoma, sans-serif",
      fontSize: "12.5px",
      fontWeight: "600",
      cursor: "pointer",
      display: "inline-flex",
      alignItems: "center",
      gap: "6px"
    });

    btn.onclick = () => {
      const orig = btn.textContent;
      btn.textContent = "ارسال به گفتار...";
      chrome.runtime.sendMessage({ type: "TRANSCRIBE_URL", url: location.href }, (res) => {
        if (res && res.ok) {
          btn.textContent = "ارسال شد ✓";
        } else {
          btn.textContent = "گفتار باز نیست!";
        }
        setTimeout(() => { btn.textContent = orig; }, 2200);
      });
    };

    actions.appendChild(btn);
  }

  window.addEventListener("yt-navigate-finish", () => setTimeout(injectButton, 700));
  const obs = new MutationObserver(() => injectButton());
  obs.observe(document.body, { childList: true, subtree: true });
  setTimeout(injectButton, 900);
})();