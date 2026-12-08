use std::{
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use discord_rich_presence::{
    activity::{Activity, ActivityType, Assets, Timestamps},
    DiscordIpc, DiscordIpcClient,
};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

const YOUTUBE_MUSIC_URL: &str = "https://music.youtube.com";
const DISCORD_APP_ID: &str = "1579601450835775580";
const ADBLOCK_SCRIPT: &str = include_str!("../scripts/adblock.js");
const DISCORD_RPC_SCRIPT: &str = include_str!("../scripts/discord_rpc.js");

const TRAY_ID_TOGGLE: &str = "tray_toggle";
const TRAY_ID_PLAY_PAUSE: &str = "tray_play_pause";
const TRAY_ID_NEXT: &str = "tray_next";
const TRAY_ID_PREVIOUS: &str = "tray_previous";
const TRAY_ID_QUIT: &str = "tray_quit";

#[derive(Clone, Copy)]
enum MediaAction {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
}

fn try_connect_discord() -> Option<DiscordIpcClient> {
    let mut client = DiscordIpcClient::new(DISCORD_APP_ID);
    match client.connect() {
        Ok(()) => Some(client),
        Err(_) => None,
    }
}

/// Discord RPC requires text fields like `details` and `state` to be at least 2 characters long.
fn normalize_discord_field(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.chars().count() == 1 {
        Some(format!("{trimmed}\u{200B}"))
    } else {
        Some(trimmed.to_string())
    }
}

fn clear_discord_presence(state: &Mutex<Option<DiscordIpcClient>>) {
    let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(client) = guard.as_mut() {
        if client.clear_activity().is_err() {
            *guard = None;
        }
    }
}

fn update_system_media_controls(
    media_state: &Mutex<Option<MediaControls>>,
    title: &str,
    artist: &str,
    cover_url: &str,
    duration_secs: Option<i64>,
    elapsed_secs: Option<i64>,
    is_playing: bool,
) {
    let mut guard = media_state.lock().unwrap_or_else(|e| e.into_inner());
    let Some(controls) = guard.as_mut() else {
        return;
    };

    let trimmed_title = title.trim();
    let trimmed_artist = artist.trim();
    let trimmed_cover = cover_url.trim();
    let duration = duration_secs
        .filter(|&d| d > 0)
        .map(|d| Duration::from_secs(d as u64));

    let metadata = MediaMetadata {
        title: (!trimmed_title.is_empty()).then_some(trimmed_title),
        artist: (!trimmed_artist.is_empty()).then_some(trimmed_artist),
        cover_url: (!trimmed_cover.is_empty()).then_some(trimmed_cover),
        duration,
        ..Default::default()
    };
    let _ = controls.set_metadata(metadata);

    let progress = elapsed_secs
        .filter(|&e| e >= 0)
        .map(|e| MediaPosition(Duration::from_secs(e as u64)));
    let playback = if is_playing {
        MediaPlayback::Playing { progress }
    } else {
        MediaPlayback::Paused { progress }
    };
    let _ = controls.set_playback(playback);
}

fn send_media_action(app: &AppHandle, action: MediaAction) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };

    let script = match action {
        MediaAction::Toggle => {
            "document.querySelector('.play-pause-button')?.click();"
        }
        MediaAction::Play => {
            "(function(){var v=document.querySelector('video.html5-main-video')||document.querySelector('video');if(!v||v.paused){document.querySelector('.play-pause-button')?.click();}})();"
        }
        MediaAction::Pause => {
            "(function(){var v=document.querySelector('video.html5-main-video')||document.querySelector('video');if(!v||!v.paused){document.querySelector('.play-pause-button')?.click();}})();"
        }
        MediaAction::Next => {
            "document.querySelector('.next-button')?.click();"
        }
        MediaAction::Previous => {
            "document.querySelector('.previous-button')?.click();"
        }
    };

    let _ = window.eval(script);
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn toggle_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
        } else {
            show_main_window(app);
        }
    }
}

fn quit_app(app: &AppHandle) {
    if let Some(discord_state) = app.try_state::<Mutex<Option<DiscordIpcClient>>>() {
        clear_discord_presence(&discord_state);
    }
    if let Some(media_state) = app.try_state::<Mutex<Option<MediaControls>>>() {
        let mut guard = media_state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(controls) = guard.as_mut() {
            let _ = controls.set_playback(MediaPlayback::Stopped);
            let _ = controls.detach();
        }
    }
    app.exit(0);
}

fn init_media_controls(app: &AppHandle, main_window: &WebviewWindow) -> Option<MediaControls> {
    #[cfg(target_os = "windows")]
    let hwnd = main_window.hwnd().ok().map(|h| h.0 as *mut std::ffi::c_void);
    #[cfg(not(target_os = "windows"))]
    let hwnd = {
        let _ = main_window;
        None
    };

    let config = PlatformConfig {
        dbus_name: "ytmusic_desktop",
        display_name: "YouTube Music",
        hwnd,
    };

    let mut controls = MediaControls::new(config).ok()?;
    let handle = app.clone();

    controls
        .attach(move |event: MediaControlEvent| match event {
            MediaControlEvent::Play => send_media_action(&handle, MediaAction::Play),
            MediaControlEvent::Pause => send_media_action(&handle, MediaAction::Pause),
            MediaControlEvent::Toggle => send_media_action(&handle, MediaAction::Toggle),
            MediaControlEvent::Next => send_media_action(&handle, MediaAction::Next),
            MediaControlEvent::Previous => send_media_action(&handle, MediaAction::Previous),
            MediaControlEvent::Stop => send_media_action(&handle, MediaAction::Pause),
            MediaControlEvent::Raise => show_main_window(&handle),
            MediaControlEvent::Quit => quit_app(&handle),
            _ => {}
        })
        .ok()?;

    Some(controls)
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let toggle_item =
        MenuItem::with_id(app, TRAY_ID_TOGGLE, "Mostrar / Ocultar", true, None::<&str>)?;
    let play_pause_item = MenuItem::with_id(
        app,
        TRAY_ID_PLAY_PAUSE,
        "Reproducir / Pausar",
        true,
        None::<&str>,
    )?;
    let next_item = MenuItem::with_id(app, TRAY_ID_NEXT, "Siguiente", true, None::<&str>)?;
    let prev_item = MenuItem::with_id(app, TRAY_ID_PREVIOUS, "Anterior", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, TRAY_ID_QUIT, "Salir", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &toggle_item,
            &play_pause_item,
            &next_item,
            &prev_item,
            &quit_item,
        ],
    )?;

    let mut tray_builder = TrayIconBuilder::new()
        .menu(&menu)
        .tooltip("YouTube Music")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            TRAY_ID_TOGGLE => toggle_main_window(app),
            TRAY_ID_PLAY_PAUSE => send_media_action(app, MediaAction::Toggle),
            TRAY_ID_NEXT => send_media_action(app, MediaAction::Next),
            TRAY_ID_PREVIOUS => send_media_action(app, MediaAction::Previous),
            TRAY_ID_QUIT => quit_app(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        tray_builder = tray_builder.icon(icon);
    }

    tray_builder.build(app)?;
    Ok(())
}

#[tauri::command]
fn update_presence(
    title: String,
    artist: String,
    cover_url: String,
    duration_secs: Option<i64>,
    elapsed_secs: Option<i64>,
    is_playing: bool,
    discord_state: State<'_, Mutex<Option<DiscordIpcClient>>>,
    media_state: State<'_, Mutex<Option<MediaControls>>>,
) {
    update_system_media_controls(
        &media_state,
        &title,
        &artist,
        &cover_url,
        duration_secs,
        elapsed_secs,
        is_playing,
    );

    let mut guard = discord_state.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = try_connect_discord();
    }

    let Some(client) = guard.as_mut() else {
        return;
    };

    let details_text = normalize_discord_field(&title);
    let state_text = normalize_discord_field(&artist);
    let trimmed_cover = cover_url.trim();
    let large_image = if trimmed_cover.is_empty() {
        "ytm_logo"
    } else {
        trimmed_cover
    };

    let mut activity = Activity::new()
        .activity_type(ActivityType::Listening)
        .assets(Assets::new().large_image(large_image));

    if let Some(ref details) = details_text {
        activity = activity.details(details.as_str());
    }
    if let Some(ref artist_state) = state_text {
        activity = activity.state(artist_state.as_str());
    }

    if is_playing {
        if let Some(elapsed) = elapsed_secs.filter(|&e| e >= 0) {
            if let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) {
                let now_ms = now.as_millis() as i64;
                let start_ms = now_ms - (elapsed * 1000);
                let mut timestamps = Timestamps::new().start(start_ms);
                if let Some(duration) = duration_secs.filter(|&d| d > 0) {
                    timestamps = timestamps.end(start_ms + (duration * 1000));
                }
                activity = activity.timestamps(timestamps);
            }
        }
    }

    if client.set_activity(activity.clone()).is_err() {
        if client.reconnect().is_err() || client.set_activity(activity).is_err() {
            *guard = None;
        }
    }
}

#[tauri::command]
fn clear_presence(
    discord_state: State<'_, Mutex<Option<DiscordIpcClient>>>,
    media_state: State<'_, Mutex<Option<MediaControls>>>,
) {
    clear_discord_presence(&discord_state);

    let mut guard = media_state.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(controls) = guard.as_mut() {
        let _ = controls.set_playback(MediaPlayback::Stopped);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Mutex::new(try_connect_discord()))
        .invoke_handler(tauri::generate_handler![update_presence, clear_presence])
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .setup(|app| {
            let data_dir = app.path().app_local_data_dir()?.join("webview");
            std::fs::create_dir_all(&data_dir)?;

            let url = YOUTUBE_MUSIC_URL
                .parse()
                .expect("valid YouTube Music URL");

            let main_window = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
                .title("YouTube Music")
                .inner_size(1280.0, 800.0)
                .incognito(false)
                .data_directory(data_dir)
                .initialization_script(ADBLOCK_SCRIPT)
                .initialization_script(DISCORD_RPC_SCRIPT)
                .build()?;

            let media_controls = init_media_controls(app.handle(), &main_window);
            app.manage(Mutex::new(media_controls));

            setup_tray(app)?;

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
