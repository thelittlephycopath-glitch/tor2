@file:JvmName("GtorNative")

package org.torproject.vpn.security

/**
 * Raw JNI declarations for the Rust core in `rust/gtor-core`.
 *
 * Never call these directly: use [NativeBridge], which owns loading and fallback. The JVM class
 * name is pinned by [JvmName] because the native symbol embeds it.
 */
internal external fun nativeRotateBridgeLines(lines: Array<String>): Array<String>?

internal external fun nativeBuildEchoReply(packet: ByteArray): ByteArray?

internal external fun nativeRedactErrorClass(raw: String): String?
