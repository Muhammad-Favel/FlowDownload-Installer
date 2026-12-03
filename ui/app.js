const invoke = window.__TAURI__?.core?.invoke;
const listen = window.__TAURI__?.event?.listen;

const TRADEOFFS = {
  full: "Uses all 3 App IDs (FlowDownload + Safari + Share extensions). Cannot coexist with other sideloaded apps on a free Apple ID.",
  "share-only": "Uses 2 App IDs. Keeps Share Sheet handoff from Safari/Files; drops the Safari toolbar popup.",
  core: "Uses 1 App ID. Keeps Boost, libtorrent, built-in AdGuard browser, USB export, and SHA-256. Drops Safari & Share extensions."
};

const PROFILE_IDS = { full: 3, "share-only": 2, core: 1 };

let selectedProfile = "full";

function selectProfile(profile) {
  selectedProfile = profile;
  const count = PROFILE_IDS[profile] || 3;
  document.querySelectorAll(".profile-row").forEach((btn) => {
    const selected = btn.dataset.profile === profile;
    btn.classList.toggle("is-selected", selected);
    btn.setAttribute("aria-checked", String(selected));
    btn.setAttribute("tabindex", selected ? "0" : "-1");
  });
  document.getElementById("budgetCount").textContent = `${count} / 3 IDs`;
  [1, 2, 3].forEach((idx) => {
    document.getElementById(`slot${idx}`).classList.toggle("is-filled", idx <= count);
  });
  document.getElementById("tradeoffBox").textContent = TRADEOFFS[profile];
}

const profileRows = Array.from(document.querySelectorAll(".profile-row"));
profileRows.forEach((btn) => {
  btn.addEventListener("click", () => selectProfile(btn.dataset.profile));
});
const profileGrid = document.getElementById("profileGrid");
if (profileGrid && profileRows.length) {
  profileGrid.addEventListener("keydown", (event) => {
    const idx = profileRows.indexOf(document.activeElement);
    if (idx === -1) return;
    let nextIdx = null;
    if (event.key === "ArrowDown" || event.key === "ArrowRight") {
      nextIdx = (idx + 1) % profileRows.length;
    } else if (event.key === "ArrowUp" || event.key === "ArrowLeft") {
      nextIdx = (idx - 1 + profileRows.length) % profileRows.length;
    } else if (event.key === "Home") {
      nextIdx = 0;
    } else if (event.key === "End") {
      nextIdx = profileRows.length - 1;
    }
    if (nextIdx === null) return;
    event.preventDefault();
    profileRows[nextIdx].focus();
    selectProfile(profileRows[nextIdx].dataset.profile);
  });
}
selectProfile("full");

async function refreshRelease() {
  const badge = document.getElementById("releaseBadge");
  if (!invoke) {
    badge.textContent = "Preview mode";
    return;
  }
  try {
    const info = await invoke("get_latest_release");
    badge.textContent = `v${info.version} · ${(info.size / 1_000_000).toFixed(1)} MB`;
  } catch (err) {
    badge.textContent = "Offline";
  }
}

async function refreshDevices() {
  const dot = document.getElementById("deviceDot");
  const title = document.getElementById("deviceTitle");
  const sub = document.getElementById("deviceSub");
  if (!invoke) return;

  try {
    const devices = await invoke("list_usb_devices");
    if (devices.length > 0) {
      dot.classList.add("online");
      title.textContent = `${devices[0].name} connected`;
      sub.textContent = `UDID: ${devices[0].udid}`;
    } else {
      dot.classList.remove("online");
      title.textContent = "No iPhone detected";
      sub.textContent = "Connect your iPhone via USB and tap Trust This Computer";
    }
  } catch (err) {
    dot.classList.remove("online");
    title.textContent = "USB service unavailable";
    sub.textContent = String(err);
  }
}

document.getElementById("refreshDevicesBtn").addEventListener("click", refreshDevices);

function appendLog(line) {
  const body = document.getElementById("logsBody");
  if (!body) return;
  if (body.textContent === "Ready.") body.textContent = "";
  body.textContent += (body.textContent ? "\n" : "") + line;
  body.scrollTop = body.scrollHeight;
}

const logsToggle = document.getElementById("logsToggle");
const logsBodyEl = document.getElementById("logsBody");
function setLogsOpen(open) {
  if (!logsToggle || !logsBodyEl) return;
  logsBodyEl.hidden = !open;
  logsToggle.setAttribute("aria-expanded", String(open));
}
if (logsToggle) {
  logsToggle.addEventListener("click", () => {
    setLogsOpen(logsBodyEl?.hidden ?? true);
  });
}

document.getElementById("copyLogsBtn").addEventListener("click", async (e) => {
  e.preventDefault();
  e.stopPropagation();
  const body = document.getElementById("logsBody");
  if (!body) return;
  try {
    await navigator.clipboard.writeText(body.textContent);
    e.target.textContent = "Copied";
    setTimeout(() => { e.target.textContent = "Copy"; }, 1400);
  } catch {}
});

function renderAppIdLimitError(errorBox, rawMessage) {
  errorBox.textContent = "";
  const heading = document.createElement("strong");
  heading.textContent = "3-App-ID Limit Reached: ";
  const detail = document.createTextNode(`${rawMessage.replace("APP_ID_LIMIT:", "")} `);
  const br = document.createElement("br");
  const hintPrefix = document.createTextNode("Switch to ");
  const shareStrong = document.createElement("strong");
  shareStrong.textContent = "Share Only (2 IDs)";
  const orText = document.createTextNode(" or ");
  const coreStrong = document.createElement("strong");
  coreStrong.textContent = "Core (1 ID)";
  const hintSuffix = document.createTextNode(" above and retry.");
  errorBox.append(heading, detail, br, hintPrefix, shareStrong, orText, coreStrong, hintSuffix);
}

function setProgress(label, pct) {
  const clamped = Math.max(0, Math.min(100, Math.round(pct)));
  document.getElementById("progressLabel").textContent = label;
  document.getElementById("progressPct").textContent = `${clamped}%`;
  document.getElementById("progressFill").style.width = `${clamped}%`;
  const track = document.getElementById("progressTrack");
  if (track) track.setAttribute("aria-valuenow", String(clamped));
}

document.getElementById("installForm").addEventListener("submit", async (e) => {
  e.preventDefault();
  if (!invoke) return;

  const appleId = document.getElementById("appleIdInput").value.trim();
  const password = document.getElementById("passwordInput").value;
  const installBtn = document.getElementById("installBtn");
  const progressWrap = document.getElementById("progressWrap");
  const errorBox = document.getElementById("errorBox");
  const successBox = document.getElementById("successBox");
  const logsBody = document.getElementById("logsBody");

  errorBox.hidden = true;
  successBox.hidden = true;
  progressWrap.hidden = false;
  if (logsBody) logsBody.textContent = "";
  setLogsOpen(true);
  setProgress("Starting...", 0);
  installBtn.disabled = true;

  try {
    await invoke("start_install", {
      appleId,
      password,
      profile: selectedProfile
    });
    setProgress("Complete", 100);
    successBox.hidden = false;
    refreshInstallState();
  } catch (err) {
    const msg = String(err);
    appendLog(`ERROR: ${msg}`);
    if (msg.startsWith("APP_ID_LIMIT:")) {
      renderAppIdLimitError(errorBox, msg);
    } else {
      errorBox.textContent = msg;
    }
    errorBox.hidden = false;
  } finally {
    installBtn.disabled = false;
  }
});

let lastFocusedBeforeTwoFa = null;

if (listen) {
  listen("sideload-progress", (event) => {
    setProgress(event.payload.stage || "Installing...", event.payload.percent || 0);
  });

  listen("sideload-log", (event) => {
    appendLog(String(event.payload || ""));
  });

  listen("two-factor-required", () => {
    appendLog("Waiting for 6-digit 2FA code...");
    lastFocusedBeforeTwoFa = document.activeElement;
    const modal = document.getElementById("twoFaModal");
    const input = document.getElementById("twoFaInput");
    input.value = "";
    modal.hidden = false;
    input.focus();
  });
}

async function closeTwoFaModal(code) {
  const modal = document.getElementById("twoFaModal");
  if (modal.hidden) return;
  modal.hidden = true;
  if (lastFocusedBeforeTwoFa && typeof lastFocusedBeforeTwoFa.focus === "function") {
    lastFocusedBeforeTwoFa.focus();
  }
  lastFocusedBeforeTwoFa = null;
  if (invoke) await invoke("submit_two_factor_code", { code });
}

document.getElementById("twoFaSubmit").addEventListener("click", () => {
  const code = document.getElementById("twoFaInput").value.trim();
  closeTwoFaModal(code);
});

document.getElementById("twoFaCancel").addEventListener("click", () => {
  closeTwoFaModal("");
});

document.getElementById("twoFaInput").addEventListener("keydown", (event) => {
  if (event.key === "Enter") {
    event.preventDefault();
    const code = event.currentTarget.value.trim();
    closeTwoFaModal(code);
  }
});

document.addEventListener("keydown", (event) => {
  const modal = document.getElementById("twoFaModal");
  if (event.key === "Escape" && modal && !modal.hidden) {
    event.preventDefault();
    closeTwoFaModal("");
  }
});

async function refreshInstallState() {
  const badge = document.getElementById("expiryBadge");
  const fill = document.getElementById("expiryFill");
  const note = document.getElementById("expiryNote");
  const btn = document.getElementById("installBtn");
  const appleInput = document.getElementById("appleIdInput");
  if (!invoke) return;

  try {
    const state = await invoke("get_install_state");
    if (!state) {
      badge.textContent = "Not installed";
      fill.style.width = "0%";
      return;
    }

    if (state.appleId && !appleInput.value) {
      appleInput.value = state.appleId;
    }
    if (state.profile && PROFILE_IDS[state.profile]) {
      selectProfile(state.profile);
    }

    const nowSec = Math.floor(Date.now() / 1000);
    const totalSec = 7 * 86400;
    const remSec = state.expiresAt - nowSec;
    const pct = Math.max(0, Math.min(100, (remSec / totalSec) * 100));

    fill.classList.remove("is-warning", "is-expired");
    if (remSec <= 0) {
      badge.textContent = "Expired · Refresh needed";
      fill.style.width = "100%";
      fill.classList.add("is-expired");
    } else {
      const days = Math.floor(remSec / 86400);
      const hours = Math.floor((remSec % 86400) / 3600);
      badge.textContent = `${days}d ${hours}h left`;
      fill.style.width = `${pct.toFixed(1)}%`;
      if (days < 2) fill.classList.add("is-warning");
    }

    const expDate = new Date(state.expiresAt * 1000).toLocaleDateString();
    note.textContent = `Signed with ${state.appleId} (${state.profile}) · Expires ${expDate}. Keep FlowDownload on your iPhone and refresh below to keep all app data.`;
    btn.textContent = "Refresh 7-day signature";
  } catch {}
}

refreshRelease();
refreshInstallState();
refreshDevices();
setInterval(refreshDevices, 3000);
