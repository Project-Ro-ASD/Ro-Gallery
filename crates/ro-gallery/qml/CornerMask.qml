import QtQuick
import QtQuick.Shapes
import org.ro.theme as RoTheme

// Düz bir resmin köşelerini yuvarlatır: dikdörtgenle yuvarlak dikdörtgen arasındaki farkı zemin
// renginde boyar. Ara katman (layer/maske) kullanmadığı için ekran belleği ve GPU yükü artmaz.
Shape {
    id: mask

    property real radius: RoTheme.RoTokens.radiusSm
    property color maskColor

    preferredRendererType: Shape.CurveRenderer

    ShapePath {
        fillColor: mask.maskColor
        strokeColor: "transparent"
        strokeWidth: -1
        fillRule: ShapePath.OddEvenFill
        PathSvg {
            path: {
                const w = mask.width, h = mask.height, r = Math.min(mask.radius, w / 2, h / 2)
                return "M0,0 H" + w + " V" + h + " H0 Z "
                    + "M" + r + ",0 H" + (w - r) + " A" + r + "," + r + " 0 0 1 " + w + "," + r
                    + " V" + (h - r) + " A" + r + "," + r + " 0 0 1 " + (w - r) + "," + h
                    + " H" + r + " A" + r + "," + r + " 0 0 1 0," + (h - r)
                    + " V" + r + " A" + r + "," + r + " 0 0 1 " + r + ",0 Z"
            }
        }
    }
}
