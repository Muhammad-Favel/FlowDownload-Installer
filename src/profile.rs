use clap::ValueEnum;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize)]
pub enum InstallProfile {
    /// Main app with every extension included in the IPA
    Full,
    /// Main app + Share Sheet + FlowLive, without Safari
    #[value(name = "3id")]
    #[serde(rename = "3id")]
    ThreeId,
    /// Main app + Share Extension only (2 App IDs)
    ShareOnly,
    /// Main app only, no extensions (1 App ID)
    Core,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProfileReport {
    pub profile: InstallProfile,
    pub app_ids_required: usize,
    pub included_extensions: Vec<&'static str>,
    pub dropped_extensions: Vec<&'static str>,
    pub kept_features: Vec<&'static str>,
    pub trade_offs: Vec<&'static str>,
}

impl InstallProfile {
    pub fn excluded_appex_dirs(self) -> &'static [&'static str] {
        match self {
            InstallProfile::Full => &[],
            InstallProfile::ThreeId => &["FlowSafariExtension.appex"],
            InstallProfile::ShareOnly => &["FlowSafariExtension.appex", "FlowLive.appex"],
            InstallProfile::Core => &[
                "FlowSafariExtension.appex",
                "FlowShareExtension.appex",
                "FlowLive.appex",
            ],
        }
    }

    pub fn report(self) -> ProfileReport {
        match self {
            InstallProfile::Full => ProfileReport {
                profile: self,
                app_ids_required: 4,
                included_extensions: vec!["FlowSafariExtension", "FlowShareExtension", "FlowLive"],
                dropped_extensions: vec![],
                kept_features: vec![
                    "Wi-Fi + Cellular Boost (HTTP Range + libtorrent)",
                    "Native C++ libtorrent engine",
                    "Built-in AdGuard content-blocking browser",
                    "External USB drive staging & export",
                    "Automatic SHA-256 verification",
                    "FlowLive widgets and custom Live Activities",
                    "Safari toolbar extension & Share Sheet handoff",
                ],
                trade_offs: vec![
                    "The full profile needs one ID for the app and one for each included extension.",
                ],
            },
            InstallProfile::ThreeId => ProfileReport {
                profile: self,
                app_ids_required: 3,
                included_extensions: vec!["FlowShareExtension", "FlowLive"],
                dropped_extensions: vec!["FlowSafariExtension"],
                kept_features: vec!["Core features, Share Sheet, widgets and custom Live Activities"],
                trade_offs: vec!["Omits the Safari toolbar extension."],
            },
            InstallProfile::ShareOnly => ProfileReport {
                profile: self,
                app_ids_required: 2,
                included_extensions: vec!["FlowShareExtension"],
                dropped_extensions: vec!["FlowSafariExtension", "FlowLive"],
                kept_features: vec![
                    "All core FlowDownload features (Boost, libtorrent, AdGuard browser, USB export, SHA-256)",
                    "System-wide Share Sheet handoff (Safari / Files -> Share -> FlowDownload)",
                ],
                trade_offs: vec![
                    "Omits Safari, widgets and custom Live Activities.",
                    "Requires two App IDs.",
                ],
            },
            InstallProfile::Core => ProfileReport {
                profile: self,
                app_ids_required: 1,
                included_extensions: vec![],
                dropped_extensions: vec!["FlowSafariExtension", "FlowShareExtension", "FlowLive"],
                kept_features: vec![
                    "Wi-Fi + Cellular Boost (HTTP Range + libtorrent)",
                    "Native C++ libtorrent engine (magnet & .torrent files)",
                    "Built-in AdGuard content-blocking browser",
                    "External USB drive staging & export",
                    "Automatic SHA-256 verification",
                ],
                trade_offs: vec![
                    "Omits Safari, widgets and custom Live Activities.",
                    "Loses Share Sheet handoff from other apps (paste links in FlowDownload, open .torrent from Files, or use the built-in browser instead).",
                ],
            },
        }
    }

    pub fn print_all_trade_offs() {
        println!("\n=== FlowDownload App ID Budget & Trade-Offs ===");
        println!("Each app and extension uses one App ID. Counts below apply to FlowDownload 3.2.0.\n");
        for profile in [InstallProfile::Full, InstallProfile::ThreeId, InstallProfile::ShareOnly, InstallProfile::Core] {
            let r = profile.report();
            println!("[{}] — {} App ID(s)", profile.to_possible_value().unwrap().get_name(), r.app_ids_required);
            if !r.dropped_extensions.is_empty() {
                println!("  Dropped: {}", r.dropped_extensions.join(", "));
            }
            for t in r.trade_offs {
                println!("  Trade-off: {t}");
            }
            println!();
        }
    }
}
