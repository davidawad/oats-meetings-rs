//! Recolour the bundled Oats mark with the active theme and publish platform icon assets.

#[cfg(target_os = "linux")]
use std::path::Path;
use std::sync::Arc;

use oats_core::theme::Theme;

use crate::icon_render::png_for;
pub use crate::icon_render::themed_png;
thread_local! {
    static ACTIVE: std::cell::RefCell<Option<(u64, Arc<[u8]>)>> = const { std::cell::RefCell::new(None) };
}

/// Publish icon bytes for the host tick, which applies them to a live tray item.
pub fn publish(png: Vec<u8>) {
    ACTIVE.with(|active| {
        let revision = active
            .borrow()
            .as_ref()
            .map_or(0, |(revision, _)| revision.saturating_add(1));
        *active.borrow_mut() = Some((revision, Arc::from(png)));
    });
}

/// Read the current icon and revision without copying its PNG bytes.
pub fn active() -> Option<(u64, Arc<[u8]>)> {
    ACTIVE.with(|active| active.borrow().clone())
}

/// Render and install the configured icon on the current platform window and desktop theme.
pub fn apply(setting: &str, theme: Theme, window: &gpui::Window) {
    #[cfg(target_os = "windows")]
    let _ = window;
    let png = match png_for(setting, theme) {
        Ok(png) => png,
        Err(error) => {
            oats_core::elog!("oats-meetings-rs: icon: {error}");
            return;
        }
    };
    #[cfg(target_os = "linux")]
    {
        if let Err(error) = install_linux_icon(&png) {
            oats_core::elog!("oats-meetings-rs: desktop icon: {error}");
        }
        use raw_window_handle::RawWindowHandle;
        if let Ok(handle) = raw_window_handle::HasWindowHandle::window_handle(window) {
            let id = match handle.as_raw() {
                RawWindowHandle::Xlib(handle) => Some(handle.window as u32),
                RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
                _ => None,
            };
            if let Some(id) = id {
                if let Err(error) = set_x11_window_icon(id, &png) {
                    oats_core::elog!("oats-meetings-rs: X11 window icon: {error}");
                }
            }
        }
    }
    #[cfg(target_os = "macos")]
    if let Err(error) = set_macos_application_icon(&png) {
        oats_core::elog!("oats-meetings-rs: macOS application icon: {error}");
    }
    publish(png);
}

#[cfg(target_os = "macos")]
fn set_macos_application_icon(png: &[u8]) -> Result<(), String> {
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;

    let marker =
        MainThreadMarker::new().ok_or_else(|| "icon update is off the main thread".to_string())?;
    let data = NSData::with_bytes(png);
    let image = NSImage::initWithData(NSImage::alloc(), &data)
        .ok_or_else(|| "macOS could not decode the application icon".to_string())?;
    // SAFETY: GPUI calls apply while rendering on the AppKit main thread; marker verifies this.
    unsafe { NSApplication::sharedApplication(marker).setApplicationIconImage(Some(&image)) };
    Ok(())
}

/// Store the icon named by the Linux desktop entry in the user's hicolor theme.
#[cfg(target_os = "linux")]
pub fn install_linux_icon(png: &[u8]) -> Result<(), String> {
    use std::io::Cursor;

    use image::ImageFormat;

    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| Path::new(&home).join(".local/share")))
        .ok_or_else(|| "neither XDG_DATA_HOME nor HOME is set".to_string())?;
    let path = data_home.join("icons/hicolor/256x256/apps/oats-meetings-rs.png");
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let image = image::load_from_memory(png)
        .map_err(|error| error.to_string())?
        .resize_exact(256, 256, image::imageops::FilterType::Lanczos3);
    let mut encoded = Cursor::new(Vec::new());
    image
        .write_to(&mut encoded, ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    std::fs::write(path, encoded.into_inner()).map_err(|error| error.to_string())
}

/// Apply an icon to a raw X11 window using EWMH's `_NET_WM_ICON` property.
#[cfg(target_os = "linux")]
pub fn set_x11_window_icon(window: u32, png: &[u8]) -> Result<(), String> {
    use image::GenericImageView;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode};
    use x11rb::wrapper::ConnectionExt as _;

    let decoded = image::load_from_memory(png).map_err(|error| error.to_string())?;
    let (width, height) = decoded.dimensions();
    let rgba = decoded.to_rgba8();
    let mut values = Vec::with_capacity(rgba.width() as usize * rgba.height() as usize + 2);
    values.push(width);
    values.push(height);
    values.extend(rgba.pixels().map(|pixel| {
        (u32::from(pixel[3]) << 24)
            | (u32::from(pixel[0]) << 16)
            | (u32::from(pixel[1]) << 8)
            | u32::from(pixel[2])
    }));
    let (connection, _) = x11rb::connect(None).map_err(|error| error.to_string())?;
    let atom = connection
        .intern_atom(false, b"_NET_WM_ICON")
        .map_err(|error| error.to_string())?
        .reply()
        .map_err(|error| error.to_string())?
        .atom;
    connection
        .change_property32(PropMode::REPLACE, window, atom, AtomEnum::CARDINAL, &values)
        .map_err(|error| error.to_string())?
        .check()
        .map_err(|error| error.to_string())?;
    connection.flush().map_err(|error| error.to_string())
}
