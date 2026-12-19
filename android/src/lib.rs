//! SlimeWar for Android: the desktop game window (../gui) with Claude's AI
//! built in, so the app is one library that Android's NativeActivity loads
//! (see AndroidManifest.xml and build.sh). There is no Java code.
#![cfg(target_os = "android")]

use slimewar::app::App;
use slimewar::engine::{BUILT_IN, BUILT_IN_MIKE};
use slimewar::logs;
use std::path::PathBuf;
use winit::platform::android::activity::AndroidApp;

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    // messages and panics show up in `adb logcat -s slimewar`
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("slimewar"),
    );
    std::panic::set_hook(Box::new(|info| log::error!("{info}")));

    // the app's own storage: settings, game logs and wonlog.txt
    let data = app.internal_data_path();
    if let Some(d) = &data {
        logs::set_state_dir(d.join("logs"));
    }
    // both AIs are built in: Mike 2007 (the 2007 AI, where the desktop runs
    // slimewar-engine) and Claude's
    let (mike, claude) = (PathBuf::from(BUILT_IN_MIKE), PathBuf::from(BUILT_IN));
    let engines = [[mike.clone(), claude.clone()], [mike, claude]];
    // the part of the window not under the status and navigation bars
    let a = app.clone();
    let last = std::cell::Cell::new([0; 4]);
    let insets = move || {
        let Some(w) = a.native_window() else { return [0; 4] };
        let r = a.content_rect();
        let v = [r.left, r.top, w.width() - r.right, w.height() - r.bottom];
        if v != last.replace(v) {
            log::info!("window {}x{}, content {r:?}, insets {v:?}", w.width(), w.height());
        }
        v
    };
    let options = eframe::NativeOptions {
        android_app: Some(app),
        persistence_path: data.map(|d| d.join("settings.ron")),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native(
        "slimewar",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc, engines, None).with_insets(insets)))),
    ) {
        log::error!("{e}");
    }
}
