//! Behaviour switches for hosting Scaleform GFx content where it differs from Flash Player.
//! All are off unless a host turns GFx mode on.

use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// GFx loads a SWF given no `LoaderContext` into the loader's own ApplicationDomain, so
/// sibling movies share class statics; Flash Player gives each a child domain instead.
pub fn shared_loader_domain() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// GFx ignores surplus arguments to a typed method (e.g. a zero-parameter method used as an
/// event listener); Flash Player throws ArgumentError #1063.
pub fn lenient_extra_arguments() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// Per-player state of the Scaleform built-ins (`scaleform.gfx.Extensions` and friends).
#[derive(Clone, Copy, Debug, Default)]
pub struct GfxState {
    /// `Extensions.enabled` (GFx MovieImpl+444): switches events to the `*Ex` classes and
    /// enables the TextFieldEx natives.
    pub extensions: bool,
    pub no_invisible_advance: bool,
}

/// Scaleform built-ins act only in GFx mode with `Extensions.enabled`; otherwise they keep the
/// stub behaviour the movie was compiled against.
pub fn extensions_active(state: &GfxState) -> bool {
    ENABLED.load(Ordering::Relaxed) && state.extensions
}
