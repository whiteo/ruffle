package scaleform.gfx {
    import flash.display.Sprite;
    import flash.events.EventDispatcher;

    public final class IMEEx extends EventDispatcher {
        private static var _style:IMECandidateListStyle = new IMECandidateListStyle();

        public static function getIMECandidateListStyle():IMECandidateListStyle { return _style; }
        public static function setIMECandidateListStyle(style:IMECandidateListStyle):void { _style = style; }
        public static function SendLangBarMessage(target:Sprite, name:String, value:String):void {}
        public static function GetOSVersion():String { return ""; }
    }
}
