# FlowDownload Installer 0.2.3

The Windows x64 portable build runs from a folder with WebView2Loader.dll beside the EXE. Leave the installed installer closed while using this copy. Both use the original application identifier, cached downloads and installation history.

The four steps show the current operation. Signing progress comes from the signing library, which does not report a continuous USB transfer percentage. The installer checks the release at launch and again on submission. Connect one USB device and keep it unlocked. Use the release badge to retry a failed update check.

The installer asks before revoking a development certificate. Decline if you do not recognize the certificate. Account lockouts must be resolved with Apple. The recovery button opens https://iforgot.apple.com/ in your default browser. It never resubmits credentials.

New desktop installation logs contain stage names and diagnostic codes. Existing logs from earlier versions may contain identifiers. Use **Copy log** to share the current on-screen log only.

## Verification

Run these commands from the repo root.

- `cargo test --locked --lib` checks the shared feed.
- `cargo test --locked --manifest-path src-tauri/Cargo.toml` checks desktop error mapping with the native Tauri dependencies installed.
- `node tests/installer.cjs` runs the UI against simulated Tauri commands with Microsoft Edge and playwright-core available. Set SCREENSHOTS=1 for local screenshots.
- `cargo build --locked --release --manifest-path src-tauri/Cargo.toml --features custom-protocol` builds the desktop application with embedded UI assets. Use the Windows x64 target for Windows.
