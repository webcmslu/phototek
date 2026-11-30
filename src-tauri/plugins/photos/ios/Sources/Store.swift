// Phototek Plus, the one-time purchase that unlocks backup, freeing up space
// and memories in the phone app: StoreKit 2. The App Store keeps the
// purchase; the app asks it each time rather than storing it.

import StoreKit
import Tauri

class ProductArgs: Decodable {
  let id: String
}

enum Store {
  /// Whether this Apple ID owns the product (and it wasn't refunded).
  static func owns(_ id: String) async -> Bool {
    for await result in Transaction.currentEntitlements {
      if case .verified(let transaction) = result, transaction.productID == id,
        transaction.revocationDate == nil
      {
        return true
      }
    }
    return false
  }

  /// Finishes the purchases made while the app wasn't looking: Ask to Buy
  /// approved later, or bought on another device.
  static func listen() {
    Task.detached {
      for await result in Transaction.updates {
        if case .verified(let transaction) = result {
          await transaction.finish()
        }
      }
    }
  }

  /// The product's price as the App Store shows it here, and whether it is
  /// owned already. `available` is false when the store doesn't know it.
  static func product(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(ProductArgs.self)
    Task {
      let owned = await owns(args.id)
      do {
        if let product = try await Product.products(for: [args.id]).first {
          invoke.resolve(["available": true, "price": product.displayPrice, "owned": owned])
        } else {
          invoke.resolve(["available": false, "owned": owned])
        }
      } catch {
        invoke.resolve(["available": false, "owned": owned])
      }
    }
  }

  /// Shows Apple's purchase sheet. Resolves with whether it is owned now,
  /// and `pending` while a parent has to approve (Ask to Buy).
  static func buy(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(ProductArgs.self)
    Task {
      do {
        guard let product = try await Product.products(for: [args.id]).first else {
          invoke.reject("The App Store doesn't offer Phototek Plus right now.")
          return
        }
        switch try await product.purchase() {
        case .success(let verification):
          guard case .verified(let transaction) = verification else {
            invoke.reject("The App Store couldn't confirm the purchase.")
            return
          }
          await transaction.finish()
          invoke.resolve(["owned": true, "pending": false])
        case .pending:
          invoke.resolve(["owned": false, "pending": true])
        case .userCancelled:
          invoke.resolve(["owned": false, "pending": false])
        @unknown default:
          invoke.resolve(["owned": false, "pending": false])
        }
      } catch {
        invoke.reject(error.localizedDescription)
      }
    }
  }

  /// "Restore Purchase": asks the App Store again (it may ask to sign in).
  static func restore(_ invoke: Invoke) throws {
    let args = try invoke.parseArgs(ProductArgs.self)
    Task {
      do {
        try await AppStore.sync()
      } catch {
        // Cancelled sign-in: answer with what is known.
      }
      invoke.resolve(["owned": await owns(args.id), "pending": false])
    }
  }
}
