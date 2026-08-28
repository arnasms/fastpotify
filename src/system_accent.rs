//! The accent colour the person chose in System Settings.
//!
//! macOS lets everyone pick the colour their controls are tinted with, and a
//! native application is expected to honour it rather than insist on a brand
//! of its own. `NSColor.controlAccentColor` is the only honest source: it
//! covers the eight named accents, the "multicolour" default, and whatever
//! Apple adds later, which reading `AppleAccentColor` out of the defaults
//! database does not.
//!
//! Every other platform has no such preference, so this reports `None` and
//! the palette keeps its built-in accent.

/// The system accent as sRGB, or `None` where the platform has no such idea.
#[cfg(not(target_os = "macos"))]
pub fn accent() -> Option<[u8; 3]> {
    None
}

#[cfg(target_os = "macos")]
pub fn accent() -> Option<[u8; 3]> {
    use objc2_app_kit::{NSColor, NSColorSpace};

    // The accent is a dynamic colour with no promised colour space, so it has
    // to be resolved into one before its components mean anything. A colour
    // that cannot be expressed in sRGB is not something the picker can
    // produce, but the conversion is fallible all the same.
    let accent = NSColor::controlAccentColor();
    let srgb = accent.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    let channel = |value: f64| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some([
        channel(srgb.redComponent() as f64),
        channel(srgb.greenComponent() as f64),
        channel(srgb.blueComponent() as f64),
    ])
}
