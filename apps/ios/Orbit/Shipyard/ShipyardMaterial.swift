import CryptoKit
import ImageIO
import MetalKit
import simd

struct ShipyardMaterialSpec: Decodable {
    struct Map: Decodable { let file, sha256: String; let bytes: Int }
    struct Slot: Decodable { let quad: [[Float]] }
    struct Paint: Decodable { let opacity, responseFloor, responseCeiling: Float }
    struct Target: Decodable { let kind, id: String }
    let version, width, height: Int
    let id, revision, renderer: String
    let target: Target
    let reference: [String]
    let maps: [String: Map]
    let slots: [Slot]
    let paint: Paint

    static func linearColor(_ hex: String) throws -> SIMD4<Float> {
        guard hex.count == 7, hex.first == "#", let rgb = UInt32(hex.dropFirst(), radix: 16) else {
            throw ShipyardMaterialError.invalid("Invalid paint color")
        }
        func linear(_ bits: UInt32) -> Float {
            let v = Float(bits & 255) / 255
            return v <= 0.04045 ? v / 12.92 : pow((v + 0.055) / 1.055, 2.4)
        }
        return SIMD4(linear(rgb >> 16), linear(rgb >> 8), linear(rgb), 1)
    }

    /// Inverse homography from map pixels to unit decal coordinates.
    static func projection(_ quad: [[Float]]) throws -> simd_float3x3 {
        guard quad.count == 4, quad.allSatisfy({ $0.count == 2 && $0.allSatisfy(\.isFinite) }) else {
            throw ShipyardMaterialError.invalid("Malformed decal quadrilateral")
        }
        let v = quad.map { SIMD2<Float>($0[0], $0[1]) }
        let a = v[1] - v[2], b = v[3] - v[2], c = v[0] - v[1] + v[2] - v[3]
        let det = a.x*b.y - b.x*a.y
        guard abs(det) > 0.00001 else { throw ShipyardMaterialError.invalid("Degenerate decal surface") }
        let g = (c.x*b.y - b.x*c.y)/det, h = (a.x*c.y - c.x*a.y)/det
        let x = v[1] - v[0] + g*v[1], y = v[3] - v[0] + h*v[3]
        let matrix = simd_float3x3(columns: (SIMD3(x, g), SIMD3(y, h), SIMD3(v[0], 1)))
        guard abs(matrix.determinant) > 0.00001 else { throw ShipyardMaterialError.invalid("Singular decal surface") }
        return matrix.inverse
    }
}

enum ShipyardMaterialError: Error, LocalizedError {
    case invalid(String)
    var errorDescription: String? { switch self { case .invalid(let message): message } }
}

/// Hold GPU resources for the selected package between edits. Only an explicit
/// paint, emblem or hull change dispatches a frame.
actor ShipyardMaterialRenderer {
    private struct Package {
        let spec: ShipyardMaterialSpec
        let maps: [MTLTexture]
        let transforms: [simd_float3x3]
    }
    private var installed: (path: String, material: Package)?
    private var device: MTLDevice?
    private var queue: MTLCommandQueue?
    private var pipeline: MTLComputePipelineState?

    func render(game: GameStore, itemID: String, skin: JSONValue, primary: String, accent: String,
                decal: CGImage?, paired: Bool) async throws -> CGImage {
        guard let gpu = device ?? MTLCreateSystemDefaultDevice() else { throw ShipyardMaterialError.invalid("GPU unavailable") }
        device = gpu
        if pipeline == nil, let shader = gpu.makeDefaultLibrary()?.makeFunction(name: "shipyardPaint") {
            pipeline = try await gpu.makeComputePipelineState(function: shader)
            queue = gpu.makeCommandQueue()
        }
        guard let pipeline, let queue else { throw ShipyardMaterialError.invalid("Missing paint shader") }
        let material = try await package(game: game, itemID: itemID, skin: skin, device: gpu)
        try Task.checkCancellation()
        let manifest = material.spec
        let descriptor = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: manifest.width,
                                                                  height: manifest.height, mipmapped: false)
        descriptor.storageMode = .shared
        descriptor.usage = [.shaderWrite]
        guard let output = gpu.makeTexture(descriptor: descriptor), let command = queue.makeCommandBuffer() else { throw ShipyardMaterialError.invalid("GPU allocation failed") }
        let paint = manifest.paint
        let count = decal == nil ? 0 : paired ? material.transforms.count : min(1, material.transforms.count)
        let parameters = try [primary, accent].map(ShipyardMaterialSpec.linearColor)
            + manifest.reference.map(ShipyardMaterialSpec.linearColor)
            + [SIMD4<Float>(paint.opacity, paint.responseFloor, paint.responseCeiling, Float(count))]
        let emblem = try decal.map { try Self.decalTexture($0, gpu: gpu) }
        // Create the encoder only after every throwing validation and texture allocation.
        guard let encoder = command.makeComputeCommandEncoder() else { throw ShipyardMaterialError.invalid("GPU encoder unavailable") }
        encoder.setComputePipelineState(pipeline)
        for (i, map) in material.maps.enumerated() { encoder.setTexture(map, index: i) }
        encoder.setTexture(emblem ?? material.maps[0], index: 5)
        encoder.setTexture(output, index: 6)
        parameters.withUnsafeBytes { encoder.setBytes($0.baseAddress!, length: $0.count, index: 0) }
        let transforms = material.transforms.isEmpty ? [matrix_identity_float3x3] : material.transforms
        transforms.withUnsafeBytes { encoder.setBytes($0.baseAddress!, length: $0.count, index: 1) }
        let width = pipeline.threadExecutionWidth
        encoder.dispatchThreads(MTLSize(width: manifest.width, height: manifest.height, depth: 1),
                                threadsPerThreadgroup: MTLSize(width: width, height: min(8, pipeline.maxTotalThreadsPerThreadgroup / width), depth: 1))
        encoder.endEncoding()
        await withCheckedContinuation { continuation in
            command.addCompletedHandler { _ in continuation.resume() }
            command.commit()
        }
        try Task.checkCancellation()
        guard command.status == .completed else { throw ShipyardMaterialError.invalid("GPU paint pass failed") }
        let stride = manifest.width * 4
        var data = Data(count: stride * manifest.height)
        data.withUnsafeMutableBytes { output.getBytes($0.baseAddress!, bytesPerRow: stride,
            from: MTLRegionMake2D(0, 0, manifest.width, manifest.height), mipmapLevel: 0) }
        guard let provider = CGDataProvider(data: data as CFData),
              let rendered = CGImage(width: manifest.width, height: manifest.height, bitsPerComponent: 8, bitsPerPixel: 32,
                                     bytesPerRow: stride, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                     bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.premultipliedLast.rawValue),
                                     provider: provider, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
        else { throw ShipyardMaterialError.invalid("Unable to present rendered pixels") }
        return rendered
    }

    private static func decalTexture(_ image: CGImage, gpu: MTLDevice) throws -> MTLTexture {
        let width = image.width, height = image.height
        guard width > 0, height > 0, width <= 1024, height <= 1024 else {
            throw ShipyardMaterialError.invalid("Unexpected emblem texture dimensions")
        }
        let stride = width * 4
        guard let ctx = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8,
                                  bytesPerRow: stride, space: CGColorSpace(name: CGColorSpace.sRGB)!,
                                  bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue | CGBitmapInfo.byteOrder32Big.rawValue),
              let pixels = ctx.data else { throw ShipyardMaterialError.invalid("Emblem bitmap unavailable") }
        ctx.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
        let desc = MTLTextureDescriptor.texture2DDescriptor(pixelFormat: .rgba8Unorm, width: width, height: height, mipmapped: false)
        desc.storageMode = .shared
        desc.usage = .shaderRead
        guard let texture = gpu.makeTexture(descriptor: desc) else { throw ShipyardMaterialError.invalid("Emblem texture unavailable") }
        texture.replace(region: MTLRegionMake2D(0, 0, width, height), mipmapLevel: 0, withBytes: pixels, bytesPerRow: stride)
        return texture
    }

    private func package(game: GameStore, itemID: String, skin: JSONValue, device: MTLDevice) async throws -> Package {
        let id = skin.allianceText("id"), revision = skin.allianceText("package_revision")
        let safe = #"^[a-z0-9][a-z0-9-]{0,63}$"#
        let base = "/art/ship-skins/\(id)/\(revision)/"
        let path = base + "manifest.json"
        guard [id,revision].allSatisfy({ $0.range(of: safe, options: .regularExpression) != nil }),
              skin["package_url"] == .string(path) else { throw ShipyardMaterialError.invalid("Invalid installed package path") }
        if let installed, installed.path == path, installed.material.spec.target.id == itemID { return installed.material }
        let bytes = try await game.requestBytes(path)
        guard bytes.count <= 32768 else { throw ShipyardMaterialError.invalid("Manifest exceeds 32 KiB") }
        let spec = try JSONDecoder().decode(ShipyardMaterialSpec.self, from: bytes)
        guard spec.version == 1, spec.id == id, spec.revision == revision, spec.renderer == "finish-decal-v1",
              spec.target.kind == "Ship", spec.target.id == itemID, spec.reference.count == 2, spec.slots.count <= 8,
              (1...2048).contains(spec.width), (1...2048).contains(spec.height) else {
            throw ShipyardMaterialError.invalid("Unsupported package version, target or dimensions")
        }
        let loader = MTKTextureLoader(device: device)
        var textures: [MTLTexture] = []
        for key in ["source", "material", "response", "receiver", "decalResponse"] {
            guard let map = spec.maps[key], map.file.range(of: #"^[a-z0-9-]+\.png$"#, options: .regularExpression) != nil,
                  (1...16*1024*1024).contains(map.bytes) else { throw ShipyardMaterialError.invalid("Invalid \(key) map") }
            let data = try await game.requestBytes(base + map.file)
            try Task.checkCancellation()
            guard data.count == map.bytes, SHA256.hash(data: data).map({ String(format: "%02x",$0) }).joined() == map.sha256,
                  let source = CGImageSourceCreateWithData(data as CFData, nil),
                  let properties = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
                  properties[kCGImagePropertyPixelWidth] as? Int == spec.width,
                  properties[kCGImagePropertyPixelHeight] as? Int == spec.height else {
                throw ShipyardMaterialError.invalid("Installed \(key) map failed integrity or size check")
            }
            let texture = try await loader.newTexture(data: data, options: [.SRGB: false, .origin: MTKTextureLoader.Origin.topLeft])
            textures.append(texture)
        }
        let package = try Package(spec: spec, maps: textures, transforms: spec.slots.map { try ShipyardMaterialSpec.projection($0.quad) })
        installed = (path, package)
        return package
    }
}
