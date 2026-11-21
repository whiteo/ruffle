//! `scaleform.gfx.TextFieldEx` natives.

use crate::avm2::Error;
use crate::avm2::activation::Activation;
use crate::avm2::function::FunctionArgs;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::value::Value;
use crate::display_object::{EditText, GfxVAlign};
use crate::gfx_compat;
use crate::string::AvmString;

fn edit_text<'gc>(args: &FunctionArgs<'_, 'gc>) -> Option<EditText<'gc>> {
    args.try_get_object(0)?.as_display_object()?.as_edit_text()
}

/// NWindow `sub_101F30F0`: a no-op unless `Extensions.enabled`; an unknown name keeps the
/// current alignment.
pub fn set_vertical_align<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if !gfx_compat::extensions_active(&activation.avm2().gfx) {
        return Ok(Value::Undefined);
    }
    let Some(text) = edit_text(&args) else {
        return Ok(Value::Undefined);
    };
    let align = args.get_string(activation, 1);
    let align = match align.to_utf8_lossy().as_ref() {
        "none" => GfxVAlign::None,
        "top" => GfxVAlign::Top,
        "center" => GfxVAlign::Center,
        "bottom" => GfxVAlign::Bottom,
        _ => return Ok(Value::Undefined),
    };
    text.set_gfx_valign(align);
    Ok(Value::Undefined)
}

pub fn get_vertical_align<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let align = edit_text(&args).map_or(GfxVAlign::None, |t| t.gfx_valign());
    let name = match align {
        GfxVAlign::None => "none",
        GfxVAlign::Top => "top",
        GfxVAlign::Center => "center",
        GfxVAlign::Bottom => "bottom",
    };
    Ok(AvmString::new_utf8(activation.gc(), name).into())
}
