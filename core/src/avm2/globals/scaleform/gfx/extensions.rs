//! `scaleform.gfx.Extensions` natives.

use crate::avm2::Error;
use crate::avm2::activation::Activation;
use crate::avm2::function::FunctionArgs;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::value::Value;
use crate::display_object::{Avm2MousePick, TDisplayObject, TInteractiveObject};
use crate::gfx_compat;
use swf::{Point, Twips};

pub fn get_enabled<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(gfx_compat::extensions_active(&activation.avm2().gfx).into())
}

pub fn set_enabled<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if gfx_compat::enabled() {
        activation.context.avm2.gfx.extensions = args.get_bool(0);
    }
    Ok(Value::Undefined)
}

pub fn get_no_invisible_advance<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let gfx = activation.avm2().gfx;
    Ok((gfx_compat::extensions_active(&gfx) && gfx.no_invisible_advance).into())
}

pub fn set_no_invisible_advance<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if gfx_compat::enabled() {
        activation.context.avm2.gfx.no_invisible_advance = args.get_bool(0);
    }
    Ok(Value::Undefined)
}

pub fn get_top_most_entity<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if !gfx_compat::extensions_active(&activation.avm2().gfx) {
        return Ok(Value::Null);
    }
    let point = Point::new(Twips::from_pixels(args.get_f64(0)), Twips::from_pixels(args.get_f64(1)));
    let stage = activation.context.stage;
    let hit = match stage.mouse_pick_avm2(activation.context, point, false) {
        Avm2MousePick::Hit(obj) => obj.as_displayobject().object2_or_null(),
        _ => Value::Null,
    };
    Ok(hit)
}

pub fn get_mouse_top_most_entity<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if !gfx_compat::extensions_active(&activation.avm2().gfx) {
        return Ok(Value::Null);
    }
    Ok(activation
        .context
        .mouse_data
        .hovered
        .map(|o| o.as_displayobject().object2_or_null())
        .unwrap_or(Value::Null))
}
