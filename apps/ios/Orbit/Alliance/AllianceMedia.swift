import Foundation
import ImageIO
import UIKit

enum AllianceMedia {
    /// Decode only the current thumbnail. GIF and WebP uploads can contain up to 300 frames.
    @MainActor static func display(_ data: Data, animate: Bool, maxPixels: Int, update: (UIImage) -> Void) async {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil) else {
            if let image = UIImage(data: data) { update(image) }
            return
        }
        let count = CGImageSourceGetCount(source)
        guard count > 0 else { return }
        let options: [CFString: Any] = [kCGImageSourceCreateThumbnailFromImageAlways: true,
                                        kCGImageSourceCreateThumbnailWithTransform: true,
                                        kCGImageSourceThumbnailMaxPixelSize: maxPixels]
        var frame = 0
        repeat {
            guard !Task.isCancelled else { return }
            if let bitmap = CGImageSourceCreateThumbnailAtIndex(source, frame, options as CFDictionary) {
                update(UIImage(cgImage: bitmap))
            } else if frame == 0, let image = UIImage(data: data) { update(image); return }
            guard animate, count > 1 else { return }
            let info = CGImageSourceCopyPropertiesAtIndex(source, frame, nil) as? [CFString: Any]
            let gif = info?[kCGImagePropertyGIFDictionary] as? [CFString: Any]
            let webp = info?[kCGImagePropertyWebPDictionary] as? [CFString: Any]
            let duration = (gif?[kCGImagePropertyGIFUnclampedDelayTime] ?? gif?[kCGImagePropertyGIFDelayTime]
                            ?? webp?[kCGImagePropertyWebPUnclampedDelayTime] ?? webp?[kCGImagePropertyWebPDelayTime]) as? Double
            do { try await Task.sleep(for: .seconds(max(0.02, duration ?? 0.1))) } catch { return }
            frame = (frame + 1) % count
        } while !Task.isCancelled
    }
}
