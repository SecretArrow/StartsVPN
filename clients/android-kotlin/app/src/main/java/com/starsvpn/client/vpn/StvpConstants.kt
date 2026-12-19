package com.starsvpn.client.vpn

/**
 * Wire constants for the StarsVPN transport.
 *
 * Every value here is copied verbatim from the authoritative transport spec
 * (docs/protocol/TRANSPORT_SPEC.md) and carries a citation of where it comes
 * from. Do not change a constant without re-reading the spec section cited in
 * its KDoc. The unit test [com.starsvpn.client.StvpConstantsTest] pins each of
 * these to the spec values so a typo cannot pass review.
 */
object StvpConstants {

    /** Inner MTU of the tunnel device, in bytes. Spec: transport framing, "Inner MTU 1280". */
    const val INNER_MTU: Int = 1280

    /** Maximum on-the-wire packet size including outer framing. Spec: "MAX_PACKET 1400". */
    const val MAX_PACKET: Int = 1400

    /** Minimum on-the-wire packet size; smaller datagrams are malformed. Spec: "MIN_PACKET 48". */
    const val MIN_PACKET: Int = 48

    /** Base header size in bytes. Spec: "base header 32 B". */
    const val BASE_HEADER_BYTES: Int = 32

    /** Keepalive emission interval in milliseconds. Spec: "KEEPALIVE_INTERVAL 20 s". */
    const val KEEPALIVE_INTERVAL_MS: Long = 20_000L

    /** A peer missing keepalives for this long is presumed dead. Spec: "KEEPALIVE_TIMEOUT 60 s". */
    const val KEEPALIVE_TIMEOUT_MS: Long = 60_000L

    /** An idle session is torn down after this period. Spec: "IDLE_TIMEOUT 90 s". */
    const val IDLE_TIMEOUT_MS: Long = 90_000L

    /** Handshake attempt timeout in milliseconds. Spec: "HANDSHAKE_TIMEOUT 10 s". */
    const val HANDSHAKE_TIMEOUT_MS: Long = 10_000L

    /** Maximum handshake attempts before declaring failure. Spec: "5 attempts". */
    const val HANDSHAKE_MAX_ATTEMPTS: Int = 5

    /** Session key must be renegotiated before this age is reached. Spec: "REKEY_DEADLINE 120 s". */
    const val REKEY_DEADLINE_MS: Long = 120_000L

    /** Anti-replay sliding window width in packets. Spec: "REPLAY_WINDOW 1024". */
    const val REPLAY_WINDOW: Int = 1024

    /** Hard limit of packets sent under one epoch key. Spec: "epoch limits 2^32 packets". */
    const val EPOCH_MAX_PACKETS: ULong = 4_294_967_295UL // 2^32 - 1

    /** Hard limit of an epoch key's lifetime in milliseconds. Spec: "24 h age". */
    const val EPOCH_MAX_AGE_MS: Long = 24 * 60 * 60 * 1000L

    /** VPN interface MTU advertised to the OS (matches [INNER_MTU]). */
    const val TUN_MTU: Int = INNER_MTU
}
