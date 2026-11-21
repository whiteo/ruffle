package scaleform.gfx {
    import flash.display.InteractiveObject;

    [Ruffle(Abstract)]
    public final class InteractiveObjectEx {
        public static native function setHitTestDisable(obj:InteractiveObject, disable:Boolean):void;
        public static native function getHitTestDisable(obj:InteractiveObject):Boolean;
        public static function setTopmostLevel(obj:InteractiveObject, topmost:Boolean):void {}
        public static function getTopmostLevel(obj:InteractiveObject):Boolean { return false; }
    }
}
