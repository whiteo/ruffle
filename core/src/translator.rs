//! Host text translation, the hook Scaleform calls a `Translator`: a GFx host maps
//! placeholder text (e.g. Lineage II's `$152`) to localized strings when it is set.

use crate::string::{WStr, WString};
use std::sync::OnceLock;

type Hook = Box<dyn Fn(&WStr) -> Option<WString> + Send + Sync>;

static HOOK: OnceLock<Hook> = OnceLock::new();

pub fn set_translator(f: impl Fn(&WStr) -> Option<WString> + Send + Sync + 'static) {
    let _ = HOOK.set(Box::new(f));
}

pub fn translate(text: &WStr) -> Option<WString> {
    HOOK.get().and_then(|f| f(text))
}
