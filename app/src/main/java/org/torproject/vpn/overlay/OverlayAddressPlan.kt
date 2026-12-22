package org.torproject.vpn.overlay

/**
 * Address rules for the lab-only overlay experiment ("network inside a network").
 *
 * Every IPv4 address is represented as an unsigned 32-bit value in a [Long] (0..0xFFFFFFFF).
 * Hosts are restricted to the RFC 2544 benchmarking range (198.18.0.0/15) and the private
 * 10.255.0.0/24 lab subnet. Broadcast targets may only be emulated inside the userspace switch;
 * they are never valid egress destinations.
 */
object OverlayAddressPlan {
    const val LIMITED_BROADCAST: Long = 0xFFFFFFFFL
    const val LAB_SUBNET_BROADCAST: Long = 0x0AFFFFFFL
    private const val LAB_SUBNET_FIRST_HOST: Long = 0x0AFFFF01L
    private const val LAB_SUBNET_LAST_HOST: Long = 0x0AFFFFFEL
    private const val RFC2544_START: Long = 0xC6120000L
    private const val RFC2544_END: Long = 0xC613FFFFL
    private const val RESERVED_CLASS_E_START: Long = 0xF0000000L
    private const val MAX_IPV4: Long = 0xFFFFFFFFL

    fun isValidIpv4(address: Long): Boolean = address in 0L..MAX_IPV4

    /** True when [address] is a unicast host inside either allowed lab range. */
    fun isAllowedHost(address: Long): Boolean =
        address in LAB_SUBNET_FIRST_HOST..LAB_SUBNET_LAST_HOST ||
            address in RFC2544_START..RFC2544_END

    /** True when [address] is the limited broadcast 255.255.255.255. */
    fun isLimitedBroadcast(address: Long): Boolean = address == LIMITED_BROADCAST

    /** True when [address] is the directed broadcast of the 10.255.0.0/24 lab subnet. */
    fun isLabSubnetBroadcast(address: Long): Boolean = address == LAB_SUBNET_BROADCAST

    /** Broadcast-like destinations that may be emulated only inside the overlay switch. */
    fun isOverlayBroadcast(address: Long): Boolean =
        isLimitedBroadcast(address) || isLabSubnetBroadcast(address)

    /** Destinations that must never be emitted toward a real interface. */
    fun isForbiddenEgress(address: Long): Boolean = !isValidIpv4(address) ||
        !isAllowedHost(address) ||
        isOverlayBroadcast(address) ||
        address >= RESERVED_CLASS_E_START

    /**
     * True when [address] may be handled by the overlay switch: an allowed host address or an
     * overlay-only broadcast address.
     */
    fun isAllowedOverlayTarget(address: Long): Boolean =
        isAllowedHost(address) || isOverlayBroadcast(address)
}
