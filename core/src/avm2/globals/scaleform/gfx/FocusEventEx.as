package scaleform.gfx {
    import flash.display.InteractiveObject;
    import flash.events.FocusEvent;

    public final class FocusEventEx extends FocusEvent {
        public var controllerIdx:uint = 0;

        public function FocusEventEx(type:String, bubbles:Boolean = true, cancelable:Boolean = false,
                relatedObject:InteractiveObject = null, shiftKey:Boolean = false, keyCode:uint = 0) {
            super(type, bubbles, cancelable, relatedObject, shiftKey, keyCode);
        }
    }
}
