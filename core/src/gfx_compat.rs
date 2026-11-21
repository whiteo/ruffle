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

/// GFx `getproperty` (`sub_10247F40`) leaves undefined when an object has no such property and
/// throws ReferenceError 1069 only for primitive receivers; Flash Player throws for sealed objects.
pub fn lenient_sealed_read() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// The FileURL GFx gives a movie loaded by `Loader.load(url)` (its `loaderInfo.url`): the default
/// URLBuilder (`sub_10011BD0`) puts a relative url under the main movie's directory
/// (ExtractFilePath `sub_10011C60`, empty without a slash), else keeps it verbatim. Flash Player
/// reports the resolved absolute URL.
pub fn build_url(main_movie_url: &str, url: &str) -> String {
    let b = url.as_bytes();
    let absolute = b.first().is_some_and(|c| matches!(c, b'/' | b'\\'))
        || url.contains("://")
        || (b.len() > 1 && b[1] == b':');
    let dir = main_movie_url
        .rfind(['/', '\\'])
        .map_or("", |i| &main_movie_url[..=i]);
    if absolute || dir.is_empty() {
        url.to_owned()
    } else {
        format!("{dir}{url}")
    }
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

/// Filters as GFx applies them to text (TextField::SetFilters `sub_10068890` never builds a filter
/// render target; `sub_100DA6A0` loads them into the glyph path): Blur blurs the glyphs; of
/// DropShadow/Glow one shadow is kept, a later one replacing an earlier with colour 0 or distance
/// 0; inner is dropped (drawn outer), BlurY is BlurX (`sub_100E8480`), quality is ignored. The
/// glyph blur is a Gaussian with sigma = blur/2 (`sub_100C0E90`), which three box passes of width
/// `blur` match; other filter types are ignored.
pub fn text_filters(filters: &[ruffle_render::filters::Filter]) -> Box<[ruffle_render::filters::Filter]> {
    use ruffle_render::filters::Filter;
    use swf::{DropShadowFilter, DropShadowFilterFlags, Fixed16, GlowFilterFlags};
    let mut out = Vec::with_capacity(2);
    let mut shadow: Option<DropShadowFilter> = None;
    for f in filters {
        let candidate = match f {
            Filter::BlurFilter(b) => {
                out.push(Filter::BlurFilter(b.clone()));
                continue;
            }
            Filter::DropShadowFilter(d) => {
                let keep = d.flags & (DropShadowFilterFlags::KNOCKOUT | DropShadowFilterFlags::COMPOSITE_SOURCE);
                DropShadowFilter { blur_y: d.blur_x, flags: keep, ..d.clone() }
            }
            Filter::GlowFilter(g) => {
                let mut flags = DropShadowFilterFlags::empty();
                flags.set(DropShadowFilterFlags::KNOCKOUT, g.flags.contains(GlowFilterFlags::KNOCKOUT));
                flags.set(DropShadowFilterFlags::COMPOSITE_SOURCE, g.flags.contains(GlowFilterFlags::COMPOSITE_SOURCE));
                DropShadowFilter {
                    color: g.color,
                    blur_x: g.blur_x,
                    blur_y: g.blur_x,
                    angle: Fixed16::from_f64(std::f64::consts::FRAC_PI_4),
                    distance: Fixed16::ZERO,
                    strength: g.strength,
                    flags,
                }
            }
            _ => continue,
        };
        let replace = match &shadow {
            None => true,
            Some(s) => s.color == swf::Color::from_rgba(0) || s.distance == Fixed16::ZERO,
        };
        if replace {
            shadow = Some(candidate);
        }
    }
    if let Some(mut s) = shadow {
        s.flags |= DropShadowFilterFlags::from_bits_retain(3);
        out.push(Filter::DropShadowFilter(s));
    }
    out.into_boxed_slice()
}
