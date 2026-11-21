package scaleform.gfx {
    import flash.events.KeyboardEvent;

    public final class KeyboardEventEx extends KeyboardEvent {
        public var controllerIdx:uint = 0;

        public function KeyboardEventEx(type:String, bubbles:Boolean = true, cancelable:Boolean = false,
                charCode:uint = 0, keyCode:uint = 0, keyLocation:uint = 0, ctrlKey:Boolean = false,
                altKey:Boolean = false, shiftKey:Boolean = false) {
            super(type, bubbles, cancelable, charCode, keyCode, keyLocation, ctrlKey, altKey, shiftKey);
        }
    }
}
