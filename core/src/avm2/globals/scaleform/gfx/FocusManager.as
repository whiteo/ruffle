package scaleform.gfx {
    import flash.display.DisplayObjectContainer;
    import flash.display.InteractiveObject;
    import flash.display.Sprite;

    // One focus group: modal clips and controller groups are kept but do not restrict Tab (GFx does).
    [Ruffle(Abstract)]
    public final class FocusManager {
        private static var _alwaysEnableArrowKeys:Boolean = false;
        private static var _disableFocusKeys:Boolean = false;
        private static var _modalClip:Sprite = null;

        public static function get alwaysEnableArrowKeys():Boolean { return _alwaysEnableArrowKeys; }
        public static function set alwaysEnableArrowKeys(value:Boolean):void { _alwaysEnableArrowKeys = value; }
        public static function get disableFocusKeys():Boolean { return _disableFocusKeys; }
        public static function set disableFocusKeys(value:Boolean):void { _disableFocusKeys = value; }
        public static function get numFocusGroups():uint { return 1; }
        public static function getControllerFocusGroup(controller:uint):uint { return 0; }
        public static function setControllerFocusGroup(controller:uint, group:uint):Boolean { return group == 0; }
        public static function getFocusGroupMask(obj:InteractiveObject):uint { return 1; }
        public static function setFocusGroupMask(obj:InteractiveObject, mask:uint):void {}
        public static function getModalClip(controller:uint = 0):Sprite { return _modalClip; }
        public static function setModalClip(clip:Sprite, controller:uint = 0):void { _modalClip = clip; }
        public static native function getFocus(controller:uint = 0):InteractiveObject;
        public static native function setFocus(obj:InteractiveObject, controller:uint = 0):void;
        public static function findFocus(direction:String, scope:DisplayObjectContainer = null, loop:Boolean = false,
                start:InteractiveObject = null, includeFocusEnabled:Boolean = false, controller:uint = 0):InteractiveObject {
            return null;
        }
        public static function moveFocus(direction:String, start:InteractiveObject = null,
                includeFocusEnabled:Boolean = false, controller:uint = 0):InteractiveObject {
            return null;
        }
    }
}
