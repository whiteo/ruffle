package scaleform.gfx {
    import flash.display.InteractiveObject;
    import flash.events.MouseEvent;

    public final class MouseEventEx extends MouseEvent {
        public static const LEFT_BUTTON:uint = 0;
        public static const RIGHT_BUTTON:uint = 1;
        public static const MIDDLE_BUTTON:uint = 2;

        public var mouseIdx:uint = 0;
        public var nestingIdx:uint = 0;
        public var buttonIdx:uint = 0;

        public function MouseEventEx(type:String, bubbles:Boolean = true, cancelable:Boolean = false,
                localX:Number = 0/0, localY:Number = 0/0, relatedObject:InteractiveObject = null,
                ctrlKey:Boolean = false, altKey:Boolean = false, shiftKey:Boolean = false,
                buttonDown:Boolean = false, delta:int = 0) {
            super(type, bubbles, cancelable, localX, localY, relatedObject, ctrlKey, altKey, shiftKey, buttonDown, delta);
        }
    }
}
