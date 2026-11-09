// WKWebView 测量：加载 <dir>/page.html，打印页面脚本 window.measure() 的结果。用法：measure <dir>
import Cocoa
import WebKit
let dir = URL(fileURLWithPath: CommandLine.arguments[1])
let app = NSApplication.shared
class D: NSObject, WKNavigationDelegate {
  func webView(_ w: WKWebView, didFinish n: WKNavigation!) {
    w.callAsyncJavaScript("return await window.measure()", arguments: [:], in: nil, in: .page) { r in
      switch r { case .success(let v): print(v); case .failure(let e): print("ERR", e) }
      exit(0)
    }
  }
}
let d = D()
let wv = WKWebView(frame: NSRect(x: 0, y: 0, width: 900, height: 700))
wv.navigationDelegate = d
let win = NSWindow(contentRect: NSRect(x: -3000, y: -3000, width: 900, height: 700), styleMask: [.borderless], backing: .buffered, defer: false)
win.contentView = wv
win.orderBack(nil)
wv.loadFileURL(dir.appendingPathComponent("page.html"), allowingReadAccessTo: dir)
DispatchQueue.main.asyncAfter(deadline: .now() + 30) { print("TIMEOUT"); exit(2) }
app.run()
