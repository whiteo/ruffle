package scaleform.gfx {
    import flash.display.DisplayObject;
    import flash.text.TextField;

    // Scaleform GFx built-in: a playerglobal definition wins over the stub a movie ships.
    [Ruffle(Abstract)]
    public final class Extensions {
        public static const EDGEAA_INHERIT:uint = 0;
        public static const EDGEAA_ON:uint = 1;
        public static const EDGEAA_OFF:uint = 2;
        public static const EDGEAA_DISABLE:uint = 3;

        public static var CLIK_addedToStageCallback:Function;

        public static native function get enabled():Boolean;
        public static native function set enabled(value:Boolean):void;
        public static native function get noInvisibleAdvance():Boolean;
        public static native function set noInvisibleAdvance(value:Boolean):void;
        public static function get numControllers():uint { return 1; }
        public static native function getTopMostEntity(x:Number, y:Number, testAll:Boolean = true):DisplayObject;
        public static native function getMouseTopMostEntity(testAll:Boolean = true, mouseIndex:uint = 0):DisplayObject;
        public static function setMouseCursorType(cursor:String, mouseIndex:uint = 0):void {}
        public static function getMouseCursorType(mouseIndex:uint = 0):String { return "auto"; }
        public static function setEdgeAAMode(dobj:DisplayObject, mode:uint):void {}
        public static function getEdgeAAMode(dobj:DisplayObject):uint { return EDGEAA_INHERIT; }
        public static function setIMEEnabled(textField:TextField, enabled:Boolean):void {}
    }
}
