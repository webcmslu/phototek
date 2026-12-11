// The phone's photo library, for backing it up to a Phototek server and
// freeing up space (see ../src/lib.rs). Originals only: the photo or video as
// taken, a Live Photo's video, and a RAW's companion; never edited versions.

import ObjectiveC
import Photos
import SwiftRs
import Tauri
import UIKit
import WebKit

class ExportArgs: Decodable {
  let id: String
  let dir: String
}

class DeleteArgs: Decodable {
  let ids: [String]
}

class ShareArgs: Decodable {
  let paths: [String]
  /// Where the button is (x, y, width, height in the page): an iPad shows
  /// the share sheet as a bubble pointing at it.
  let anchor: [Double]
}

class PhotosPlugin: Plugin {
  /// Extra time iOS gives when the app leaves the screen, so that a backup
  /// in progress goes on for a while (backing up while the app is closed
  /// needs a background task, still to do).
  private var extraTime: UIBackgroundTaskIdentifier = .invalid
  private weak var webview: WKWebView?

  override func load(webview: WKWebView) {
    self.webview = webview
    Store.listen()
    DispatchQueue.main.async { self.hideStatusBarInLandscape(tries: 20) }
    let center = NotificationCenter.default
    center.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { [weak self] _ in
      guard let self = self, self.extraTime == .invalid else { return }
      self.extraTime = UIApplication.shared.beginBackgroundTask(withName: "Phototek backup") { [weak self] in
        self?.endExtraTime()
      }
    }
    center.addObserver(forName: UIApplication.willEnterForegroundNotification, object: nil, queue: .main) { [weak self] _ in
      self?.endExtraTime()
    }
  }

  /// An iPhone turned sideways shows the photo across the whole screen, as
  /// in Photos: no clock over it. Tauri's window controller keeps the status
  /// bar in every orientation, and has no setting for it, so its answer to
  /// `prefersStatusBarHidden` is replaced: hidden when the screen is short
  /// (an iPhone in landscape; never on iPad, whose height stays regular).
  @MainActor
  private func hideStatusBarInLandscape(tries: Int) {
    // The window's root controller decides about the status bar; Tauri's
    // own controller too, in case it is a different one.
    guard let root = webview?.window?.rootViewController else {
      // The window comes a little after the plugin.
      if tries > 0 {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { self.hideStatusBarInLandscape(tries: tries - 1) }
      }
      return
    }
    var controllers = [root]
    if let own = manager.viewController, own !== root { controllers.append(own) }
    let hidden: @convention(block) (UIViewController) -> Bool = { controller in
      controller.traitCollection.verticalSizeClass == .compact
    }
    let selector = #selector(getter: UIViewController.prefersStatusBarHidden)
    for controller in controllers {
      class_replaceMethod(type(of: controller), selector, imp_implementationWithBlock(hidden), "B@:")
      controller.setNeedsStatusBarAppearanceUpdate()
      if #available(iOS 17.0, *) {
        controller.registerForTraitChanges([UITraitVerticalSizeClass.self]) { (controller: UIViewController, _) in
          controller.setNeedsStatusBarAppearanceUpdate()
        }
      }
    }
    if #unavailable(iOS 17.0) {
      NotificationCenter.default.addObserver(
        forName: UIDevice.orientationDidChangeNotification, object: nil, queue: .main
      ) { _ in
        controllers.forEach { $0.setNeedsStatusBarAppearanceUpdate() }
      }
    }
  }

  private func endExtraTime() {
    if extraTime != .invalid {
      UIApplication.shared.endBackgroundTask(extraTime)
      extraTime = .invalid
    }
  }

  /// Not on iOS yet: answers that nothing was scheduled.
  @objc public func scheduleBackup(_ invoke: Invoke) {
    invoke.resolve(["scheduled": false])
  }

  @objc public func cancelBackup(_ invoke: Invoke) {
    invoke.resolve(["scheduled": false])
  }

  /// Asks for access to the photo library (the system asks the user once).
  @objc public func requestAccess(_ invoke: Invoke) {
    PHPhotoLibrary.requestAuthorization(for: .readWrite) { status in
      invoke.resolve([
        "granted": status == .authorized || status == .limited,
        "limited": status == .limited,
      ])
    }
  }

  /// Every photo and video, oldest first: id, when it was taken (ms), kind.
  @objc public func list(_ invoke: Invoke) {
    DispatchQueue.global(qos: .userInitiated).async {
      let options = PHFetchOptions()
      options.sortDescriptors = [NSSortDescriptor(key: "creationDate", ascending: true)]
      let assets = PHAsset.fetchAssets(with: options)
      var items: [[String: Any]] = []
      items.reserveCapacity(assets.count)
      assets.enumerateObjects { asset, _, _ in
        guard asset.mediaType == .image || asset.mediaType == .video else { return }
        let taken = (asset.creationDate ?? asset.modificationDate)?.timeIntervalSince1970 ?? 0
        items.append([
          "id": asset.localIdentifier,
          "taken": Int64(taken * 1000),
          "video": asset.mediaType == .video,
        ])
      }
      invoke.resolve(["items": items])
    }
  }

  /// Writes the originals of one photo or video into `dir`, downloading them
  /// from iCloud if the phone keeps only smaller versions.
  @objc public func export(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(ExportArgs.self)
    guard let asset = PHAsset.fetchAssets(withLocalIdentifiers: [args.id], options: nil).firstObject
    else {
      invoke.reject("This photo is no longer on the phone.")
      return
    }
    let wanted: [PHAssetResourceType] = [.photo, .video, .pairedVideo, .alternatePhoto]
    let resources = PHAssetResource.assetResources(for: asset).filter { wanted.contains($0.type) }
    let folder = URL(fileURLWithPath: args.dir, isDirectory: true)
    try? FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    let options = PHAssetResourceRequestOptions()
    options.isNetworkAccessAllowed = true
    DispatchQueue.global(qos: .userInitiated).async {
      var files: [[String: Any]] = []
      var failure: String?
      for resource in resources {
        let target = folder.appendingPathComponent(resource.originalFilename)
        try? FileManager.default.removeItem(at: target)
        let done = DispatchSemaphore(value: 0)
        PHAssetResourceManager.default().writeData(for: resource, toFile: target, options: options) { error in
          if let error = error {
            failure = error.localizedDescription
          } else {
            files.append(["path": target.path, "name": resource.originalFilename])
          }
          done.signal()
        }
        done.wait()
        if failure != nil { break }
      }
      if let failure = failure {
        invoke.reject(failure)
      } else {
        invoke.resolve(["files": files])
      }
    }
  }

  /// Deletes photos and videos; the system asks the user to confirm. They
  /// stay 30 days in Recently Deleted.
  @objc public func delete(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(DeleteArgs.self)
    let assets = PHAsset.fetchAssets(withLocalIdentifiers: args.ids, options: nil)
    PHPhotoLibrary.shared().performChanges({
      PHAssetChangeRequest.deleteAssets(assets)
    }) { deleted, _ in
      invoke.resolve(["deleted": deleted])
    }
  }

  // Phototek Plus (Store.swift).
  @objc public func storeProduct(_ invoke: Invoke) throws { try Store.product(invoke) }
  @objc public func storeBuy(_ invoke: Invoke) throws { try Store.buy(invoke) }
  @objc public func storeRestore(_ invoke: Invoke) throws { try Store.restore(invoke) }

  /// Opens the share sheet with files from the app's cache.
  @objc public func share(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(ShareArgs.self)
    let urls = args.paths.map { URL(fileURLWithPath: $0) }
    DispatchQueue.main.async {
      self.presentShare(urls: urls, anchor: args.anchor)
      invoke.resolve()
    }
  }

  /// The window the share sheet is shown from on iPhone, while it is open.
  private var shareWindow: UIWindow?

  private func presentShare(urls: [URL], anchor: [Double]) {
    guard !urls.isEmpty, let controller = self.manager.viewController else { return }
    let sheet = UIActivityViewController(activityItems: urls, applicationActivities: nil)
    if UIDevice.current.userInterfaceIdiom == .pad {
      // iPad: a popover pointing at the button.
      if let popover = sheet.popoverPresentationController {
        let view: UIView = self.webview ?? controller.view
        let a = anchor.count == 4 ? anchor : [0, 0, 0, 0]
        popover.sourceView = view
        popover.sourceRect = CGRect(x: a[0], y: a[1], width: max(a[2], 1), height: max(a[3], 1))
      }
      controller.present(sheet, animated: true)
      return
    }
    // iPhone: the usual sheet from the bottom. Presented from the app's own
    // window (made by Tauri) the iOS 26 share sheet comes narrow, jumbled
    // and cut off at the screen's edge, whatever the style or anchor (builds
    // 19 and 20); from a plain window of ours it is right (seen in the
    // simulator, iOS 26.2). The window goes away with the sheet.
    guard let scene = controller.view.window?.windowScene else {
      controller.present(sheet, animated: true)
      return
    }
    shareWindow?.isHidden = true
    let window = PassThroughWindow(windowScene: scene)
    let host = ShareHost()
    window.rootViewController = host
    window.windowLevel = .alert
    window.makeKeyAndVisible()
    shareWindow = window
    let close: () -> Void = { [weak self, weak window] in
      guard let self = self, let window = window, self.shareWindow === window else { return }
      window.isHidden = true
      self.shareWindow = nil
      controller.view.window?.makeKey()
    }
    // Closed by the sheet itself (sent, cancelled, swiped down)…
    sheet.completionWithItemsHandler = { _, _, _, _ in close() }
    // …or by a tap beside it, as in Photos.
    host.onTapOutside = { [weak sheet] in
      guard let sheet = sheet, sheet.presentingViewController != nil else { return close() }
      sheet.dismiss(animated: true, completion: close)
    }
    host.present(sheet, animated: true)
  }

  /// Never a TV on iOS (Apple TV has no web view).
  @objc public func isTelevision(_ invoke: Invoke) {
    invoke.resolve(["tv": false])
  }

  /// The phone's name, as its owner set it when the system allows it.
  @objc public func deviceName(_ invoke: Invoke) {
    DispatchQueue.main.async {
      invoke.resolve(["name": UIDevice.current.name])
    }
  }
}

/// The empty screen the iPhone share sheet is shown from: a tap on it,
/// beside the sheet, closes the sheet.
private class ShareHost: UIViewController {
  var onTapOutside: (() -> Void)?

  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .clear
    view.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(tapped)))
  }

  @objc private func tapped() { onTapOutside?() }
}

/// The share sheet's window. Once nothing is shown in it any more, touches
/// go through to the app, so it can never block the app should it outlive
/// the sheet; while the sheet is open, a tap beside it reaches ShareHost.
private class PassThroughWindow: UIWindow {
  override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
    let view = super.hitTest(point, with: event)
    let showing = rootViewController?.presentedViewController != nil
    return view === rootViewController?.view && !showing ? nil : view
  }
}

@_cdecl("init_plugin_photos")
public func initPlugin() -> Plugin {
  return PhotosPlugin()
}
