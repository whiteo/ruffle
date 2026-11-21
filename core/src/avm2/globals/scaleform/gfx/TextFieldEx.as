package scaleform.gfx {
    import flash.text.TextField;

    [Ruffle(Abstract)]
    public final class TextFieldEx {
        public static const VALIGN_NONE:String = "none";
        public static const VALIGN_TOP:String = "top";
        public static const VALIGN_CENTER:String = "center";
        public static const VALIGN_BOTTOM:String = "bottom";
        public static const TEXTAUTOSZ_NONE:String = "none";
        public static const TEXTAUTOSZ_SHRINK:String = "shrink";
        public static const TEXTAUTOSZ_FIT:String = "fit";

        public static function appendHtml(textField:TextField, html:String):void {
            textField.htmlText = textField.htmlText + html;
        }
        public static native function setVerticalAlign(textField:TextField, align:String):void;
        public static native function getVerticalAlign(textField:TextField):String;
        public static function setTextAutoSize(textField:TextField, mode:String):void {}
        public static function getTextAutoSize(textField:TextField):String { return TEXTAUTOSZ_NONE; }
        public static function setIMEEnabled(textField:TextField, enabled:Boolean):void {}
    }
}
