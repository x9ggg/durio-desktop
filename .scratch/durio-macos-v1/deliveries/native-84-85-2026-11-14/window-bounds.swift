// Read-only equivalent of the /usr/bin/swift -e command used for window-bounds.json.
import CoreGraphics
import Foundation

let rows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID)
    as? [[String: Any]] ?? []
let windows = rows.filter {
    (($0[kCGWindowOwnerName as String] as? String) ?? "").localizedCaseInsensitiveContains("durio")
}.map { row in
    [
        "owner": row[kCGWindowOwnerName as String] ?? "",
        "pid": row[kCGWindowOwnerPID as String] ?? 0,
        "windowNumber": row[kCGWindowNumber as String] ?? 0,
        "name": row[kCGWindowName as String] ?? "",
        "bounds": row[kCGWindowBounds as String] ?? [:],
        "layer": row[kCGWindowLayer as String] ?? 0,
    ] as [String: Any]
}
let data = try JSONSerialization.data(
    withJSONObject: ["windows": windows, "capturedAt": ISO8601DateFormatter().string(from: Date())],
    options: [.prettyPrinted, .sortedKeys]
)
print(String(data: data, encoding: .utf8)!)
