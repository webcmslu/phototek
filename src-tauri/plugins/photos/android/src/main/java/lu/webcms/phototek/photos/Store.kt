// Phototek Plus, the one-time purchase that unlocks backup, freeing up space
// and memories in the phone app: Google Play Billing. Play keeps the
// purchase; the app asks it each time rather than storing it.
package lu.webcms.phototek.photos

import android.app.Activity
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import com.android.billingclient.api.AcknowledgePurchaseParams
import com.android.billingclient.api.BillingClient
import com.android.billingclient.api.BillingClientStateListener
import com.android.billingclient.api.BillingFlowParams
import com.android.billingclient.api.BillingResult
import com.android.billingclient.api.PendingPurchasesParams
import com.android.billingclient.api.ProductDetails
import com.android.billingclient.api.Purchase
import com.android.billingclient.api.QueryProductDetailsParams
import com.android.billingclient.api.QueryPurchasesParams

class Store(private val activity: Activity) {
  /** The `buy` waiting for Play's answer (one at a time). */
  private var buying: Pair<Invoke, String>? = null

  private val client: BillingClient = BillingClient.newBuilder(activity)
    .setListener { result, purchases -> purchased(result, purchases) }
    .enablePendingPurchases(PendingPurchasesParams.newBuilder().enableOneTimeProducts().build())
    // No enableAutoServiceReconnection(): its retries race `connected` below,
    // and a failed connection then never answers.
    .build()

  /** Calls waiting for the connection: Play answers only the first `startConnection`. */
  private val waiting = mutableListOf<Pair<Invoke, () -> Unit>>()
  private var connecting = false

  /** Runs `then` once connected to Play, or answers that it can't be reached. */
  private fun connected(invoke: Invoke, then: () -> Unit) {
    synchronized(waiting) {
      if (client.isReady) {
        then()
        return
      }
      waiting.add(invoke to then)
      if (connecting) return
      connecting = true
    }
    client.startConnection(object : BillingClientStateListener {
      override fun onBillingSetupFinished(result: BillingResult) {
        val calls = synchronized(waiting) {
          connecting = false
          waiting.toList().also { waiting.clear() }
        }
        val ok = result.responseCode == BillingClient.BillingResponseCode.OK
        for ((call, run) in calls) {
          if (ok) {
            run()
          } else if (result.responseCode == BillingClient.BillingResponseCode.BILLING_UNAVAILABLE) {
            call.reject("Google Play can't sell here: no Google account on this device, or Play is missing.")
          } else {
            call.reject("Google Play can't be reached (${result.responseCode}): ${result.debugMessage}")
          }
        }
      }

      override fun onBillingServiceDisconnected() {}
    })
  }

  private fun details(id: String, then: (ProductDetails?) -> Unit) {
    val product = QueryProductDetailsParams.Product.newBuilder()
      .setProductId(id)
      .setProductType(BillingClient.ProductType.INAPP)
      .build()
    val params = QueryProductDetailsParams.newBuilder().setProductList(listOf(product)).build()
    client.queryProductDetailsAsync(params) { _, result -> then(result.productDetailsList.firstOrNull()) }
  }

  /** Whether the Google account owns it; acknowledges purchases not yet acknowledged. */
  private fun owns(id: String, then: (Boolean) -> Unit) {
    val params = QueryPurchasesParams.newBuilder().setProductType(BillingClient.ProductType.INAPP).build()
    client.queryPurchasesAsync(params) { _, purchases ->
      val mine = purchases.filter { id in it.products && it.purchaseState == Purchase.PurchaseState.PURCHASED }
      mine.forEach { acknowledge(it) }
      then(mine.isNotEmpty())
    }
  }

  /** Play refunds a purchase not acknowledged within three days. */
  private fun acknowledge(purchase: Purchase) {
    if (purchase.isAcknowledged) return
    val params = AcknowledgePurchaseParams.newBuilder().setPurchaseToken(purchase.purchaseToken).build()
    client.acknowledgePurchase(params) {}
  }

  /** The price as Play shows it here, and whether it is owned already. */
  fun product(invoke: Invoke, id: String) = connected(invoke) {
    owns(id) { owned ->
      details(id) { details ->
        val price = details?.oneTimePurchaseOfferDetails?.formattedPrice
        val answer = JSObject().put("available", price != null).put("owned", owned)
        if (price != null) answer.put("price", price)
        invoke.resolve(answer)
      }
    }
  }

  /** Shows Play's purchase sheet; the answer comes to `purchased`. */
  fun buy(invoke: Invoke, id: String) = connected(invoke) {
    details(id) { details ->
      if (details == null) {
        invoke.reject("Google Play doesn't offer Phototek Plus right now.")
        return@details
      }
      val product = BillingFlowParams.ProductDetailsParams.newBuilder().setProductDetails(details).build()
      val params = BillingFlowParams.newBuilder().setProductDetailsParamsList(listOf(product)).build()
      activity.runOnUiThread {
        buying = invoke to id
        val result = client.launchBillingFlow(activity, params)
        if (result.responseCode != BillingClient.BillingResponseCode.OK) {
          buying = null
          if (result.responseCode == BillingClient.BillingResponseCode.ITEM_ALREADY_OWNED) {
            invoke.resolve(JSObject().put("owned", true).put("pending", false))
          } else {
            invoke.reject("Google Play: ${result.debugMessage}")
          }
        }
      }
    }
  }

  private fun purchased(result: BillingResult, purchases: List<Purchase>?) {
    val (invoke, id) = buying ?: return
    buying = null
    val mine = purchases.orEmpty().filter { id in it.products }
    when (result.responseCode) {
      BillingClient.BillingResponseCode.OK -> {
        mine.filter { it.purchaseState == Purchase.PurchaseState.PURCHASED }.forEach { acknowledge(it) }
        val owned = mine.any { it.purchaseState == Purchase.PurchaseState.PURCHASED }
        val pending = mine.any { it.purchaseState == Purchase.PurchaseState.PENDING }
        invoke.resolve(JSObject().put("owned", owned).put("pending", pending))
      }
      BillingClient.BillingResponseCode.ITEM_ALREADY_OWNED ->
        invoke.resolve(JSObject().put("owned", true).put("pending", false))
      BillingClient.BillingResponseCode.USER_CANCELED ->
        invoke.resolve(JSObject().put("owned", false).put("pending", false))
      else -> invoke.reject("Google Play: ${result.debugMessage}")
    }
  }

  /** "Restore Purchase": asks Play again. */
  fun restore(invoke: Invoke, id: String) = connected(invoke) {
    owns(id) { owned -> invoke.resolve(JSObject().put("owned", owned).put("pending", false)) }
  }
}
