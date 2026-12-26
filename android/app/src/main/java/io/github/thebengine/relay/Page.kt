package io.github.thebengine.relay

import android.content.Intent
import android.net.Uri
import android.util.Base64
import android.util.Log
import android.webkit.RenderProcessGoneDetail
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit

/** Answers the page's requests from Relay's core. No port is opened. */
class Page(private val gone: () -> Unit) : WebViewClient() {
    /** Bodies come ahead of their requests, in pieces (see `page.js`). */
    private val bodies = ConcurrentHashMap<String, CompletableFuture<ByteArray>>()
    private val pieces = HashMap<String, ByteArrayOutputStream>()

    private fun body(id: String) = bodies.getOrPut(id) { CompletableFuture() }

    /** A message of the page, on the window's thread. */
    fun heard(message: String) {
        if (!message.startsWith("body ")) return Core.page(message)
        val (_, id, last, data) = message.split(' ', limit = 4)
        val whole = pieces.getOrPut(id) { ByteArrayOutputStream() }
        whole.write(Base64.decode(data, Base64.DEFAULT))
        if (last == "1") {
            pieces.remove(id)
            body(id).complete(whole.toByteArray())
        }
    }

    override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
        val url = request.url
        // Pictures, films and sounds from elsewhere are the page's own business.
        if ("${url.scheme}://${url.authority}" != Core.origin) return null
        val path = url.encodedPath.orEmpty().ifEmpty { "/" } + (url.encodedQuery?.let { "?$it" } ?: "")
        val id = request.requestHeaders.entries.firstOrNull { it.key.equals("X-Relay-Body", true) }?.value
        val answer = try {
            val body = id?.let { body(it).get(1, TimeUnit.MINUTES) }
            Core.request(request.method, path, body)
        } catch (error: Exception) {
            Log.e(Core.TAG, "a request of the page was not answered", error)
            null
        } finally {
            id?.let(bodies::remove)
        }
        return answer?.let(::response) ?: WebResourceResponse(
            "text/plain", null, 503, "Relay is not running", mapOf("Cache-Control" to "no-store"), ByteArrayInputStream(ByteArray(0)),
        )
    }

    private fun response(block: ByteArray): WebResourceResponse {
        val read = ByteBuffer.wrap(block)
        val status = read.short.toInt()
        fun text() = ByteArray(read.short.toInt()).also { read.get(it) }.decodeToString()
        val type = text().split(';').map(String::trim)
        val headers = mapOf(
            "Cache-Control" to text(),
            "X-Content-Type-Options" to "nosniff",
            "Permissions-Policy" to "gamepad=(), hid=(), usb=(), serial=(), bluetooth=(), midi=()",
        )
        val charset = type.drop(1).firstOrNull { it.startsWith("charset=") }?.removePrefix("charset=")
            ?: if (type[0].startsWith("text/")) "utf-8" else null
        val body = ByteArrayInputStream(block, read.position(), read.remaining())
        // Android takes no answer that sends the page on; the core gives none.
        return WebResourceResponse(type[0], charset, status, "Relay", headers, body)
    }

    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
        val url = request.url
        if ("${url.scheme}://${url.authority}" == Core.origin) return false
        // Relay's window never leaves Relay.
        if (request.hasGesture()) openOutside(view, url)
        return true
    }

    private fun openOutside(view: WebView, url: Uri) {
        if (url.scheme !in setOf("http", "https", "mailto")) return
        runCatching { view.context.startActivity(Intent(Intent.ACTION_VIEW, url).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
    }

    /** Android ends the page's process when memory is short. */
    override fun onRenderProcessGone(view: WebView, detail: RenderProcessGoneDetail): Boolean {
        Core.happened("page.gone", true)
        gone()
        return true
    }
}
