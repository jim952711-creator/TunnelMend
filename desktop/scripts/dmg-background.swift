import AppKit

let width = 660, height = 390
func color(_ value: Int) -> NSColor {
    NSColor(srgbRed: CGFloat(value >> 16)/255, green: CGFloat((value >> 8) & 255)/255, blue: CGFloat(value & 255)/255, alpha: 1)
}
func label(_ text: String, _ top: CGFloat, _ size: CGFloat, _ weight: NSFont.Weight, _ rgb: Int) {
    let s = NSAttributedString(string: text, attributes: [.font: NSFont.systemFont(ofSize: size, weight: weight), .foregroundColor: color(rgb)])
    s.draw(at: CGPoint(x: (CGFloat(width)-s.size().width)/2, y: CGFloat(height)-top-s.size().height))
}
for scale in [1,2] {
    let bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: width*scale, pixelsHigh: height*scale, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
    bitmap.size = NSSize(width: width, height: height)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    color(0xf1f7f8).setFill()
    NSRect(x:0,y:0,width:width,height:height).fill()
    NSGradient(starting:color(0x0e2941), ending:color(0x116463))!.draw(in:NSRect(x:0,y:284,width:width,height:106), angle:0)
    label("安装 TunnelMend", 19, 26, .semibold, 0xffffff)
    label("将左侧的应用图标拖到右侧的“应用程序”文件夹", 60, 15, .regular, 0xccf5ed)
    let arrow = NSBezierPath()
    arrow.move(to: CGPoint(x:293,y:195)); arrow.line(to: CGPoint(x:367,y:195))
    arrow.move(to: CGPoint(x:348,y:214)); arrow.line(to: CGPoint(x:367,y:195)); arrow.line(to: CGPoint(x:348,y:176))
    arrow.lineJoinStyle = .round; arrow.lineCapStyle = .round; arrow.lineWidth = 6
    color(0x008877).setStroke(); arrow.stroke()
    color(0xd6e5e7).setFill()
    NSRect(x:42,y:94,width:576,height:1).fill()
    label("此版本未经 Apple 公证。请核对下载来源和 SHA-256，再按设备管理要求安装。", 310, 13, .regular, 0x345364)
    label("连接使用 openfortivpn。已安装 Homebrew 的 Mac 可在应用中点“安装组件”。", 338, 13, .medium, 0x146c64)
    NSGraphicsContext.restoreGraphicsState()
    let suffix = scale == 2 ? "@2x" : ""
    try bitmap.representation(using: .png, properties: [:])!.write(to:URL(fileURLWithPath:".build/install"+suffix+".png"))
}
