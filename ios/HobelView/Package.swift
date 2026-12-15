// swift-tools-version: 5.9
import Foundation
import PackageDescription

let packageDir = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
let xcframeworkPath = packageDir.appendingPathComponent("HobelView.xcframework").path
let hasXCFramework = FileManager.default.fileExists(atPath: xcframeworkPath)

var hobelViewDependencies: [Target.Dependency] = ["CHobelView"]
if hasXCFramework {
    hobelViewDependencies.append(.target(name: "HobelViewBinary", condition: .when(platforms: [.iOS])))
}

var targets: [Target] = [
    .target(
        name: "CHobelView",
        path: "Sources/CHobelView",
        publicHeadersPath: "include"
    ),
    .target(
        name: "HobelView",
        dependencies: hobelViewDependencies,
        path: "Sources/HobelView",
        linkerSettings: [
            .linkedFramework("UIKit", .when(platforms: [.iOS])),
            .linkedFramework("GameController", .when(platforms: [.iOS])),
            .linkedFramework("UniformTypeIdentifiers", .when(platforms: [.iOS])),
            .linkedFramework("QuartzCore", .when(platforms: [.iOS])),
            .linkedFramework("Metal", .when(platforms: [.iOS])),
            .linkedFramework("CoreText", .when(platforms: [.iOS])),
            .linkedFramework("CoreGraphics", .when(platforms: [.iOS])),
            .linkedFramework("CoreFoundation", .when(platforms: [.iOS])),
        ]
    ),
    .testTarget(
        name: "HobelViewTests",
        dependencies: ["HobelView"],
        path: "Tests/HobelViewTests"
    ),
]

if hasXCFramework {
    targets.append(
        .binaryTarget(
            name: "HobelViewBinary",
            path: "HobelView.xcframework"
        )
    )
}

let package = Package(
    name: "HobelView",
    platforms: [
        .iOS(.v15),
    ],
    products: [
        .library(
            name: "HobelView",
            targets: ["HobelView"]
        ),
    ],
    targets: targets
)
