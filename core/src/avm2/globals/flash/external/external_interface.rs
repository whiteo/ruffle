use crate::avm2::error::make_error_2067;
use crate::avm2::function::FunctionArgs;
use crate::avm2::parameters::ParametersExt;
use crate::avm2::{Activation, Error, Value};
use crate::external::{Callback, ExternalInterface, Value as ExternalValue};
use crate::string::AvmString;

pub fn call<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let name = args.get_string(activation, 0);
    check_available(activation)?;

    let mut external_args = Vec::new();
    for arg in args.iter().skip(1) {
        let mut v = ExternalValue::from_avm2(activation, arg.to_owned())?;
        if let Value::Object(obj) = arg.to_owned()
            && obj.as_array_storage().is_none()
        {
            let handle = activation.context.external_interface.hold(obj);
            let mut map = match v {
                ExternalValue::Object(m) => m,
                _ => Default::default(),
            };
            map.insert("__handle".to_owned(), ExternalValue::Number(handle as f64));
            v = ExternalValue::Object(map);
        }
        external_args.push(v);
    }

    let result =
        ExternalInterface::call_method(activation.context, &name.to_utf8_lossy(), &external_args);

    Ok(result.into_avm2(activation.context))
}

fn check_available<'gc>(activation: &mut Activation<'_, 'gc>) -> Result<(), Error<'gc>> {
    if !activation.context.external_interface.available() {
        return Err(make_error_2067(activation));
    }
    Ok(())
}

pub fn get_available<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    Ok(activation.context.external_interface.available().into())
}

pub fn add_callback<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    let name = args.get_string(activation, 0);
    let callback = args.try_get_function(1);

    check_available(activation)?;

    if let Some(method) = callback {
        activation
            .context
            .external_interface
            .add_callback(name.to_string(), Callback::Avm2 { method });
    } else {
        activation
            .context
            .external_interface
            .remove_callback(name.to_string());
    }

    Ok(Value::Undefined)
}

pub fn get_object_id<'gc>(
    activation: &mut Activation<'_, 'gc>,
    _this: Value<'gc>,
    _args: FunctionArgs<'_, 'gc>,
) -> Result<Value<'gc>, Error<'gc>> {
    if let Some(id) = activation.context.external_interface.get_id() {
        Ok(AvmString::new_utf8(activation.gc(), id).into())
    } else {
        Ok(Value::Null)
    }
}
