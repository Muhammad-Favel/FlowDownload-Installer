"use strict";
const $ = id => document.getElementById(id);
const invoke = window.__TAURI__?.core?.invoke;
const listen = window.__TAURI__?.event?.listen;
const issues = {
  ACCOUNT_LOCKED: ["Apple Account locked", "Reset your password at iforgot.apple.com before trying again. Your downloaded IPA can be reused.", "-20209"],
  APPLE_ENVIRONMENT: ["Apple rejected this session", "Check the date and time on your computer and phone. Verify your account at account.apple.com before trying again.", "-29004"],
  CREDENTIALS: ["Check your Apple Account", "Verify your email and password at account.apple.com before another attempt."],
  BAD_CODE: ["Verification code rejected", "Use a new six-digit code from your trusted Apple device."],
  CODE_CANCELLED: ["Verification stopped", "The code request was cancelled or expired. Sign in again when ready."],
  CERT_CANCELLED: ["Certificate change cancelled", "No certificate was revoked by this request. Review your development certificates before trying again."],
  SERVICE_UNAVAILABLE: ["Service temporarily unavailable", "Wait a few minutes, then try again. A password change is unnecessary for a service outage."],
  RATE_LIMIT: ["Too many requests", "Wait before trying again. No automatic sign-in retries will be made."],
  ANISETTE: ["Sign-in service unavailable", "Check your connection and try again later. The installer could not prepare the Apple sign-in session."],
  NETWORK: ["Connection interrupted", "Check your internet connection before trying again."],
  SIGN_IN: ["Apple sign-in failed", "Check your account at account.apple.com and look for any alerts before trying again."],
  DEVELOPER: ["Developer session unavailable", "Sign in at developer.apple.com and check for pending agreements or account notices."],
  APP_LIMIT: ["App ID limit reached", "Choose a profile with fewer extensions if you have room, or wait for an App ID to become available."],
  CERT_LIMIT: ["Certificate limit reached", "Review existing development certificates in your Apple developer account before trying again."],
  NO_DEVICE: ["Device disconnected", "Reconnect your phone, unlock it and tap Trust if prompted."],
  MULTIPLE_USB: ["Multiple devices connected", "Leave only the device you want to install on connected."],
  TRUST: ["Trust this computer", "Unlock the phone, reconnect the cable and accept the Trust prompt."],
  USB_SERVICE: ["USB service unavailable", "Reconnect the cable. On Windows, confirm that Apple Devices can see your phone."],
  USB_TIMEOUT: ["USB scan timed out", "Unlock the phone and check the Trust prompt. Reconnect the cable if the problem continues."],
  DEVELOPER_MODE: ["Developer Mode required", "On your iPhone, open Settings → Privacy & Security → Developer Mode."],
  RELEASE: ["Release check failed", "Check your connection and refresh the release at the top of this window."],
  DOWNLOAD: ["Download interrupted", "Check your connection and try again. Verified downloads are reused."],
  CHECKSUM: ["IPA verification failed", "Installation stopped because the package could not be verified. Refresh the release before retrying."],
  BUNDLE: ["Could not prepare the IPA", "Check available disk space and refresh the release."],
  STORAGE: ["Storage unavailable", "Check free space on your phone and computer and make sure the installer can write to its cache."],
  TRANSFER: ["Installation interrupted", "Unlock your phone, check available storage and reconnect the USB cable."],
  SIGN: ["Could not sign the app", "Check your developer account, available App IDs and signing certificates."],
  BUSY: ["Installation in progress", "Wait for the current installation to finish."],
  UNKNOWN: ["Installation stopped", "Check the current step and the installation log before trying again."]
};
const stages = [...document.querySelectorAll("#progress li")];
const profiles = [...document.querySelectorAll("#profiles input")];
const profile = () => profiles.find(input => input.checked).value;
let busy = false, scanning = false, connected = false, releaseReady = false, eventsReady = false;
let refreshing = false, selectedManually = false, saved = null, release = null, prompt = null;
let step = -1, failed = false, complete = false;

function log(message) {
  const lines = $("log");
  if (lines.textContent === "Ready.") lines.textContent = "";
  lines.textContent += (lines.textContent ? "\n" : "") + message;
  lines.scrollTop = lines.scrollHeight;
}
function render() {
  $("install").disabled = busy || !connected || !releaseReady || !eventsReady;
  $("refreshUSB").disabled = busy || scanning;
  $("release").disabled = busy || refreshing;
  $("profiles").disabled = $("appleId").disabled = $("password").disabled = $("reveal").disabled = busy;
  const [major, minor] = (release?.version ?? "").replace(/^v/i, "").split(".").map(Number);
  const includesLiveActivity = major > 3 || (major === 3 && minor >= 2);
  const threeId = profiles.find(input => input.value === "3id");
  threeId.closest("label").hidden = !includesLiveActivity;
  if (release && !includesLiveActivity && threeId.checked) {
    profiles.find(input => input.value === "full").checked = true;
  }
  const full = profiles.find(input => input.value === "full").closest("label");
  full.querySelector("small").textContent = includesLiveActivity
    ? "App, Share Sheet, Safari and FlowLive"
    : "App, Share Sheet and Safari extension";
  const fullCount = includesLiveActivity ? 4 : 3;
  full.querySelector("b").textContent = fullCount + " IDs";
  const count = {full:fullCount,"3id":3,"share-only":2,core:1}[profile()];
  $("budget").textContent = count + (count === 1 ? " App ID" : " App IDs");
  const same = saved && saved.version === release?.version && saved.profile === profile() && saved.appleId === $("appleId").value.trim();
  $("action").textContent = busy ? "Installing…" : same ? "Renew signature" : "Install FlowDownload";
  if (!busy && !failed && !complete) {
    $("status").textContent = !invoke ? "Preview only" : !eventsReady ? "Preparing installer…" :
      !connected ? "Waiting for one trusted USB device" :
      !releaseReady ? (refreshing ? "Checking release…" : "Refresh the release to continue") :
      "Ready to install. Keep your phone connected.";
  }
  stages.forEach((item,index) => {
    item.className = complete || index < step ? "done" : index === step ? (failed ? "failed" : "current") : "";
    if (index === step && !complete) item.setAttribute("aria-current","step");
    else item.removeAttribute("aria-current");
  });
}
function stage(n, message) {
  if (!busy || n < step) return;
  if (step !== n) log(stages[n].textContent);
  step = n;
  $("status").textContent = message;
  render();
}
function notice(key) {
  const success = key === "SUCCESS";
  const [title, message, code] = success ?
    ["FlowDownload installed", "Open FlowDownload on your phone. If prompted, enable Developer Mode and trust your developer profile in Settings."] : issues[key];
  $("title").textContent = title;
  $("detail").textContent = message;
  $("code").textContent = code || "";
  $("recover").hidden = key !== "ACCOUNT_LOCKED";
  $("useCore").hidden = key !== "APP_LIMIT" || profile() === "core";
  $("notice").classList.toggle("success",success);
  $("notice").hidden = false;
  $("notice").focus({preventScroll:true});
  $("notice").scrollIntoView({block:"nearest"});
  log(success ? title : title + " [" + key + "]");
}
$("recover").onclick = async () => {
  try { await invoke("open_recovery"); }
  catch { $("detail").textContent = "Open https://iforgot.apple.com/ in your browser to reset your password."; }
};
$("useCore").onclick = () => {
  const core = profiles.find(input => input.value === "core");
  core.checked = true;
  core.dispatchEvent(new Event("change",{bubbles:true}));
  $("password").focus();
};
$("profiles").onchange = () => {
  selectedManually = true;
  $("useCore").hidden = profile() === "core" || $("title").textContent !== issues.APP_LIMIT[0];
  render();
};
$("appleId").oninput = render;
function reveal(show) {
  $("password").type = show ? "text" : "password";
  $("reveal").textContent = show ? "Hide" : "Show";
  $("reveal").setAttribute("aria-pressed",String(show));
}
$("reveal").onclick = () => reveal($("password").type === "password");

async function refreshRelease() {
  if (!invoke || busy || refreshing) return;
  refreshing = true;
  releaseReady = false;
  $("version").textContent = "Checking release…";
  $("release").classList.remove("online");
  render();
  try {
    release = await invoke("get_latest_release");
    $("version").textContent = "v" + release.version + " · " + (release.size/1e6).toFixed(1) + " MB";
    $("release").classList.add("online");
    releaseReady = true;
  } catch {
    $("version").textContent = "Release unavailable · Retry";
  } finally { refreshing = false; render(); }
}
async function scan() {
  if (!invoke || busy || scanning) return;
  scanning = true;
  render();
  let title, note;
  try {
    const devices = await invoke("list_usb_devices");
    connected = devices.length === 1;
    [title,note] = connected ? [devices[0].name,"Connected via USB"] :
      devices.length ? issues.MULTIPLE_USB : ["No device detected","Connect with a USB cable, unlock the device and tap Trust."];
  } catch (err) {
    connected = false;
    [title,note] = err === "USB_TIMEOUT" ? issues.USB_TIMEOUT : issues.USB_SERVICE;
  } finally {
    scanning = false;
    if (!busy) {
      if ($("deviceTitle").textContent !== title) $("deviceTitle").textContent = title;
      if ($("deviceNote").textContent !== note) $("deviceNote").textContent = note;
      $("device").classList.toggle("online",connected);
      render();
    }
  }
}
$("refreshUSB").onclick = scan;
$("release").onclick = refreshRelease;
async function historyState() {
  try {
    saved = await invoke("get_install_state");
    if (!saved) return;
    if (!busy && !selectedManually && !$("appleId").value) {
      $("appleId").value = saved.appleId;
      for (const item of profiles) if (item.value === saved.profile) item.checked = true;
    }
    const date = new Date(saved.expiresAt * 1000);
    const remaining = Math.ceil((date.getTime()-Date.now()) / 86400000);
    $("expiry").textContent = remaining > 0 ? "Estimated expiry · " + date.toLocaleDateString() : "Signature may have expired";
    $("expiryNote").textContent = "Last install on this computer · v" + saved.version + " (" + saved.profile + "). Renew using the same account and profile.";
    render();
  } catch { log("Installation history unavailable."); }
}
$("toggle").onclick = () => {
  $("log").hidden = !$("log").hidden;
  $("toggle").setAttribute("aria-expanded", String(!$("log").hidden));
};
$("copy").onclick = async () => {
  try { await navigator.clipboard.writeText($("log").textContent); $("copy").textContent = "Copied"; }
  catch {
    if ($("log").hidden) $("toggle").click();
    getSelection().selectAllChildren($("log"));
    $("copy").textContent = "Use Ctrl+C or ⌘C";
  }
  setTimeout(() => $("copy").textContent = "Copy log",2000);
};

function closeDialog() {
  prompt = null;
  $("otp").value = "";
  $("promptBox").close();
}
function ask(data) {
  if (!busy) return;
  prompt = data;
  const cert = Boolean(data.certificate);
  $("promptTitle").textContent = cert ? "Replace a certificate?" : "Verify your Apple Account";
  $("promptHelp").textContent = cert ?
    "You have reached the certificate limit. Revoking the " + data.certificate + " may stop other apps signed with it from opening." :
    "Enter the six-digit code from your trusted Apple device. This request expires in three minutes.";
  $("otp").hidden = $("otp").disabled = cert;
  $("otp").value = "";
  $("confirmPrompt").textContent = cert ? "Revoke certificate" : "Verify";
  $("confirmPrompt").disabled = !cert;
  $("promptBox").showModal();
  $(cert ? "cancelPrompt" : "otp").focus();
}
$("otp").oninput = () => {
  $("otp").value = $("otp").value.replace(/\D/g,"").slice(0,6);
  $("confirmPrompt").disabled = $("otp").value.length !== 6;
};
async function reply(accept) {
  if (!prompt) return;
  const {id, certificate} = prompt;
  const value = !accept ? "" : certificate ? "REVOKE" : $("otp").value;
  if (accept && !certificate && !/^\d{6}$/.test(value)) return;
  closeDialog();
  try { await invoke("answer_prompt",{id,value}); }
  catch { if (busy) $("status").textContent = "The request expired. Waiting for Apple sign-in to close."; }
}
$("promptForm").onsubmit = e => { e.preventDefault(); reply(true); };
$("cancelPrompt").onclick = () => reply(false);
$("promptBox").oncancel = e => { e.preventDefault(); reply(false); };

$("installForm").onsubmit = async e => {
  e.preventDefault();
  if ($("install").disabled || busy) return;
  const args = {appleId:$("appleId").value.trim(),password:$("password").value,profile:profile()};
  $("password").value = "";
  reveal(false);
  busy = true;
  failed = complete = false;
  step = -1;
  $("notice").hidden = true;
  $("log").textContent = "Installer 0.2.4 · " + args.profile;
  stage(0,"Checking the latest release…");
  try {
    await invoke("start_install",args);
    complete = true;
    $("status").textContent = "Installation complete";
    notice("SUCCESS");
    historyState();
  } catch (err) {
    failed = true;
    const key = typeof err === "string" && Object.hasOwn(issues,err) ? err : "UNKNOWN";
    $("status").textContent = ["Download stopped","Sign-in stopped","Signing stopped","Installation stopped"][step];
    notice(key);
  } finally {
    args.password = "";
    busy = false;
    closeDialog();
    render();
    scan();
  }
};
async function init() {
  if (!listen || !invoke) {
    $("version").textContent = "Preview";
    $("deviceTitle").textContent = "USB unavailable in preview";
    render();
    return;
  }
  try {
    await Promise.all([
      listen("sideload-progress", ({payload}) => {
        const pct = payload.percent;
        stage(pct < 30 ? 0 : pct < 85 ? 2 : 3, payload.stage);
      }),
      listen("sideload-log", ({payload}) => {
        if (!busy) return;
        if (payload === "IPA ready") log("IPA checksum verified");
        if (payload === "Device connected") log(payload);
        if (payload === "Connecting to usbmuxd...") stage(1,"Connecting to your device…");
        if (payload === "Preparing Apple sign-in") stage(1,payload);
        if (payload === "Signing in to Apple ID...") stage(1,"Signing in to Apple…");
        if (payload === "Creating Apple Developer session...") stage(2,"Checking developer account…");
        if (payload === "Preparing signing certificate") stage(2,payload);
      }),
      listen("prompt-expired", ({payload}) => { if (prompt?.id === payload) closeDialog(); }),
      listen("install-prompt", ({payload}) => ask(payload))
    ]);
    eventsReady = true;
  } catch {
    $("status").textContent = "Restart the installer to reconnect to the signing service.";
    return;
  }
  historyState();
  refreshRelease();
  scan();
  setInterval(scan,4000);
}
init();
