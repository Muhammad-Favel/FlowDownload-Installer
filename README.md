# FlowDownload Installer (Phase 1 CLI Spike)

Cross-platform **Windows + macOS** CLI that fetches the latest `FlowDownload.ipa` from `source.json`, verifies SHA-256, inspects embedded `.appex` extensions, and prepares/sideloads over USB.

## FlowDownload 3.2.0 profiles

| Profile | App IDs | Included extensions |
| --- | ---: | --- |
| Full | 4 | Share Sheet, FlowLive and Safari |
| 3ID | 3 | Share Sheet and FlowLive |
| Share Only | 2 | Share Sheet |
| Core | 1 | None |

Choose **3ID** for widgets and custom Live Activities without the Safari extension. Use the same profile and account when renewing. All profiles retain the built-in browser, Boost and torrents.

## Commands

```bash
# Check latest release from source.json
cargo run -- check

# View 4-App-ID / 3-App-ID / 2-App-ID / 1-App-ID trade-offs
cargo run -- trade-offs

# Download, verify SHA-256, and prepare IPA for a profile (full | 3id | share-only | core)
cargo run -- install --profile 3id

# List connected USB devices (requires --features sideload)
cargo run --features sideload -- devices
```
