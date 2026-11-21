//! `scaleform.gfx.InteractiveObjectEx` natives.

use crate::avm2::Error;
use crate::avm2::activation::Activation;
use crate::avm2::function::FunctionArgs;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::value::Value;
use crate::display_object::{InteractiveObject, TInteractiveObject};
use crate::gfx_compat;

fn interactive<'gc>(args: &FunctionArgs<'_, 'gc>) -> Option<InteractiveObject<'gc>> {
    args.try_get_object(0)?.as_display_object()?.as_interactive()
}

/// NWindow `sub_101F2FD0`: DisplayObject flag 0x800; hit testing skips the whole subtree.
pub fn set_hit_test_disable<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if gfx_compat::enabled()
        && let Some(obj) = interactive(&args)
    {
        obj.set_hit_test_disabled(args.get_bool(1));
    }
    Ok(Value::Undefined)
}

pub fn get_hit_test_disable<'gc>(
    _activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(interactive(&args).is_some_and(|o| o.hit_test_disabled()).into())
}
