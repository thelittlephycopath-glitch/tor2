//! Address plan, userspace switch, and IPv4 handling for the lab-only overlay experiment.
//!
//! The overlay is "a network inside a network": virtual ports exchange IPv4 frames entirely in
//! userspace. This module never opens sockets, files, or Android services; an embedder must
//! explicitly feed and drain it. Hosts are restricted to the RFC 2544 benchmarking range
//! (`198.18.0.0/15`) and the private `10.255.0.0/24` lab subnet, and broadcast-like destinations
//! are emulated only inside the switch.

/// Limited broadcast `255.255.255.255`, emulated inside the switch only.
pub const LIMITED_BROADCAST: u32 = 0xFFFF_FFFF;
/// Directed broadcast of the `10.255.0.0/24` lab subnet.
pub const LAB_SUBNET_BROADCAST: u32 = 0x0AFF_00FF;
const LAB_SUBNET_FIRST_HOST: u32 = 0x0AFF_0001;
const LAB_SUBNET_LAST_HOST: u32 = 0x0AFF_00FE;
const RFC2544_START: u32 = 0xC612_0000;
const RFC2544_END: u32 = 0xC613_FFFF;
const RESERVED_CLASS_E_START: u32 = 0xF000_0000;

/// True when `address` is a unicast host inside one of the allowed lab ranges.
pub fn is_allowed_host(address: u32) -> bool {
    (LAB_SUBNET_FIRST_HOST..=LAB_SUBNET_LAST_HOST).contains(&address)
        || (RFC2544_START..=RFC2544_END).contains(&address)
}

/// True when `address` is the limited broadcast `255.255.255.255`.
pub fn is_limited_broadcast(address: u32) -> bool {
    address == LIMITED_BROADCAST
}

/// True when `address` is the directed broadcast of `10.255.0.0/24`.
pub fn is_lab_subnet_broadcast(address: u32) -> bool {
    address == LAB_SUBNET_BROADCAST
}

/// Broadcast-like destinations that may be emulated only inside the overlay switch.
pub fn is_overlay_broadcast(address: u32) -> bool {
    is_limited_broadcast(address) || is_lab_subnet_broadcast(address)
}

/// True for destinations that must never be emitted toward a real interface.
pub fn is_forbidden_egress(address: u32) -> bool {
    !is_allowed_host(address) || is_overlay_broadcast(address) || address >= RESERVED_CLASS_E_START
}

/// True when `address` may be handled by the overlay switch: an allowed host or a broadcast.
pub fn is_allowed_overlay_target(address: u32) -> bool {
    is_allowed_host(address) || is_overlay_broadcast(address)
}

/// A single frame inside the overlay network.
///
/// `hop_limit` is an overlay-local budget, not the IPv4 TTL of a real socket. The switch
/// decrements it on every delivery and never forwards a frame with a zero budget.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlayFrame {
    pub source_address: u32,
    pub destination_address: u32,
    pub hop_limit: u8,
    pub payload: Vec<u8>,
}

/// One delivery produced by [`VirtualOverlaySwitch::submit`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delivery {
    pub port_id: String,
    pub frame: OverlayFrame,
}

struct Port {
    id: String,
    address: u32,
}

/// Userspace virtual switch for the "network inside a network" experiment.
///
/// The switch is pure bookkeeping: it binds no sockets and opens no descriptors. It delivers
/// frames only between attached virtual ports inside the allowed lab ranges, enforces a per-port
/// frame budget per time window, and caps the number of ports so broadcast fan-out is bounded.
///
/// Time is passed in explicitly (`now_millis`) so the switch is deterministic and testable.
pub struct VirtualOverlaySwitch {
    max_frames_per_window: u32,
    rate_window_millis: u64,
    max_ports: usize,
    ports: Vec<Port>,
    windows: std::collections::HashMap<String, (u64, u32)>,
    pub frames_delivered: u64,
    pub dropped_rate_limited: u64,
    pub dropped_invalid_source: u64,
    pub dropped_invalid_target: u64,
    pub dropped_hop_limit: u64,
    pub dropped_unknown_unicast: u64,
}

impl Default for VirtualOverlaySwitch {
    fn default() -> Self {
        Self::new(
            Self::DEFAULT_MAX_FRAMES_PER_WINDOW,
            Self::DEFAULT_RATE_WINDOW_MILLIS,
            Self::DEFAULT_MAX_PORTS,
        )
        .expect("default overlay switch configuration is valid")
    }
}

impl VirtualOverlaySwitch {
    pub const DEFAULT_MAX_FRAMES_PER_WINDOW: u32 = 64;
    pub const DEFAULT_RATE_WINDOW_MILLIS: u64 = 1_000;
    pub const DEFAULT_MAX_PORTS: usize = 32;

    /// Returns `None` when the budget, window, or port limit is zero.
    pub fn new(
        max_frames_per_window: u32,
        rate_window_millis: u64,
        max_ports: usize,
    ) -> Option<Self> {
        if max_frames_per_window == 0 || rate_window_millis == 0 || max_ports == 0 {
            return None;
        }
        Some(Self {
            max_frames_per_window,
            rate_window_millis,
            max_ports,
            ports: Vec::new(),
            windows: std::collections::HashMap::new(),
            frames_delivered: 0,
            dropped_rate_limited: 0,
            dropped_invalid_source: 0,
            dropped_invalid_target: 0,
            dropped_hop_limit: 0,
            dropped_unknown_unicast: 0,
        })
    }

    /// Attaches a port only for an allowed unicast host address. Duplicate ids or addresses,
    /// disallowed addresses, and anything beyond the port limit are rejected.
    pub fn attach_port(&mut self, port_id: &str, address: u32) -> bool {
        assert!(!port_id.is_empty(), "port id cannot be empty");
        if !is_allowed_host(address) || self.ports.len() >= self.max_ports {
            return false;
        }
        if self
            .ports
            .iter()
            .any(|port| port.id == port_id || port.address == address)
        {
            return false;
        }
        self.ports.push(Port {
            id: port_id.to_owned(),
            address,
        });
        true
    }

    /// Detaches a port and forgets its rate window. Returns false for unknown ids.
    pub fn detach_port(&mut self, port_id: &str) -> bool {
        let Some(index) = self.ports.iter().position(|port| port.id == port_id) else {
            return false;
        };
        self.ports.remove(index);
        self.windows.remove(port_id);
        true
    }

    pub fn port_count(&self) -> usize {
        self.ports.len()
    }

    /// Submits a frame from `source_port_id`.
    ///
    /// Returns the deliveries made to other ports; the sender never receives its own frame.
    /// Invalid, out-of-range, rate-limited, or unknown-unicast frames produce no deliveries and
    /// increment the matching drop counter.
    pub fn submit(
        &mut self,
        now_millis: u64,
        source_port_id: &str,
        frame: &OverlayFrame,
    ) -> Vec<Delivery> {
        let source_address = self
            .ports
            .iter()
            .find(|port| port.id == source_port_id)
            .map(|port| port.address);
        let Some(source_address) = source_address else {
            self.dropped_invalid_source += 1;
            return Vec::new();
        };
        if source_address != frame.source_address {
            self.dropped_invalid_source += 1;
            return Vec::new();
        }
        if !is_allowed_overlay_target(frame.destination_address) {
            self.dropped_invalid_target += 1;
            return Vec::new();
        }
        if frame.hop_limit == 0 {
            self.dropped_hop_limit += 1;
            return Vec::new();
        }
        if !self.consume_window_token(source_port_id, now_millis) {
            self.dropped_rate_limited += 1;
            return Vec::new();
        }

        let next_frame = OverlayFrame {
            hop_limit: frame.hop_limit - 1,
            ..frame.clone()
        };
        let deliveries: Vec<Delivery> = if is_overlay_broadcast(frame.destination_address) {
            self.ports
                .iter()
                .filter(|port| port.id != source_port_id)
                .map(|port| Delivery {
                    port_id: port.id.clone(),
                    frame: next_frame.clone(),
                })
                .collect()
        } else {
            let target = self
                .ports
                .iter()
                .find(|port| port.address == frame.destination_address);
            match target {
                Some(port) if port.id != source_port_id => vec![Delivery {
                    port_id: port.id.clone(),
                    frame: next_frame,
                }],
                _ => {
                    self.dropped_unknown_unicast += 1;
                    return Vec::new();
                }
            }
        };

        self.frames_delivered += deliveries.len() as u64;
        deliveries
    }

    fn consume_window_token(&mut self, port_id: &str, now: u64) -> bool {
        match self.windows.get_mut(port_id) {
            Some((start, count)) if now >= *start && now - *start < self.rate_window_millis => {
                *count += 1;
                *count <= self.max_frames_per_window
            }
            _ => {
                self.windows.insert(port_id.to_owned(), (now, 1));
                true
            }
        }
    }
}

/// Final gate an opt-in experiment must consult before a frame could leave the switch.
pub fn may_egress(frame: &OverlayFrame) -> bool {
    is_allowed_host(frame.source_address)
        && frame.hop_limit > 0
        && !is_forbidden_egress(frame.destination_address)
}

/// Minimum IPv4 header length in bytes.
pub const MIN_HEADER_BYTES: usize = 20;
/// IANA protocol number for ICMP.
pub const ICMP_PROTOCOL: u8 = 1;
const CHECKSUM_OFFSET: usize = 10;
const VALID_HEADER_SUM: u16 = 0xFFFF;
const ICMP_ECHO_REQUEST: u8 = 8;
const ICMP_ECHO_REPLY: u8 = 0;
const ICMP_MIN_BYTES: usize = 8;
const REPLY_TTL: u8 = 64;

/// A structurally validated IPv4 header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ipv4Header {
    pub source_address: u32,
    pub destination_address: u32,
    pub protocol: u8,
    pub ttl: u8,
    pub payload_offset: usize,
    pub total_length: usize,
}

/// Parses a packet without modifying it.
///
/// Rejects a wrong version, a header shorter than the minimum or longer than the packet, an
/// inconsistent total length, and an exhausted TTL. Malformed input returns `None`; nothing in
/// this module panics on caller-provided bytes.
pub fn parse_ipv4(packet: &[u8]) -> Option<Ipv4Header> {
    if packet.len() < MIN_HEADER_BYTES {
        return None;
    }
    if packet[0] >> 4 != 4 {
        return None;
    }
    let header_length = usize::from(packet[0] & 0x0F) * 4;
    if header_length < MIN_HEADER_BYTES || packet.len() < header_length {
        return None;
    }
    let total_length = usize::from(read_u16(packet, 2));
    if total_length < header_length || total_length > packet.len() {
        return None;
    }
    let ttl = packet[8];
    if ttl == 0 {
        return None;
    }
    Some(Ipv4Header {
        source_address: read_u32(packet, 12),
        destination_address: read_u32(packet, 16),
        protocol: packet[9],
        ttl,
        payload_offset: header_length,
        total_length,
    })
}

/// Returns a copy truncated to the declared length with the TTL decremented and the header
/// checksum recomputed.
///
/// Returns `None` for malformed input, a bad incoming checksum, or `ttl <= 1`. The caller's
/// slice is never modified.
pub fn forward_ipv4(packet: &[u8]) -> Option<Vec<u8>> {
    let header = parse_ipv4(packet)?;
    if header.ttl <= 1 {
        return None;
    }
    if ones_complement_sum(&packet[..header.payload_offset]) != VALID_HEADER_SUM {
        return None;
    }

    let mut forwarded = packet[..header.total_length].to_vec();
    forwarded[8] = header.ttl - 1;
    forwarded[CHECKSUM_OFFSET] = 0;
    forwarded[CHECKSUM_OFFSET + 1] = 0;
    let checksum = !ones_complement_sum(&forwarded[..header.payload_offset]);
    forwarded[CHECKSUM_OFFSET] = (checksum >> 8) as u8;
    forwarded[CHECKSUM_OFFSET + 1] = checksum as u8;
    Some(forwarded)
}

/// Builds an ICMP echo reply for a well-formed IPv4 echo request, or `None` for anything else.
///
/// This is the only packet the overlay never generates from outside itself: addresses are
/// swapped, the TTL is reset, and both checksums are recomputed. The caller's slice is never
/// modified, and no reply is generated for non-echo, malformed, or checksum-invalid input.
pub fn build_echo_reply(packet: &[u8]) -> Option<Vec<u8>> {
    let header = parse_ipv4(packet)?;
    if header.protocol != ICMP_PROTOCOL {
        return None;
    }
    if ones_complement_sum(&packet[..header.payload_offset]) != VALID_HEADER_SUM {
        return None;
    }
    let offset = header.payload_offset;
    let icmp_length = header.total_length - offset;
    if icmp_length < ICMP_MIN_BYTES {
        return None;
    }
    if packet[offset] != ICMP_ECHO_REQUEST || packet[offset + 1] != 0 {
        return None;
    }
    if ones_complement_sum(&packet[offset..offset + icmp_length]) != VALID_HEADER_SUM {
        return None;
    }

    let mut reply = packet[..header.total_length].to_vec();
    reply.swap(12, 16);
    reply.swap(13, 17);
    reply.swap(14, 18);
    reply.swap(15, 19);
    reply[8] = REPLY_TTL;
    reply[offset] = ICMP_ECHO_REPLY;
    reply[offset + 2] = 0;
    reply[offset + 3] = 0;
    let icmp_checksum = !ones_complement_sum(&reply[offset..offset + icmp_length]);
    reply[offset + 2] = (icmp_checksum >> 8) as u8;
    reply[offset + 3] = icmp_checksum as u8;
    reply[CHECKSUM_OFFSET] = 0;
    reply[CHECKSUM_OFFSET + 1] = 0;
    let header_checksum = !ones_complement_sum(&reply[..offset]);
    reply[CHECKSUM_OFFSET] = (header_checksum >> 8) as u8;
    reply[CHECKSUM_OFFSET + 1] = header_checksum as u8;
    Some(reply)
}

/// One's complement 16-bit sum; a valid IPv4 header sums to `0xFFFF`.
fn ones_complement_sum(bytes: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let (chunks, remainder) = bytes.as_chunks::<2>();
    for chunk in chunks {
        sum += u32::from(u16::from_be_bytes(*chunk));
    }
    if let [last] = remainder {
        sum += u32::from(*last) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    sum as u16
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(a: u8, b: u8, c: u8, d: u8) -> u32 {
        u32::from_be_bytes([a, b, c, d])
    }

    const HOST_A: u32 = 0x0AFF_0001;
    const HOST_B: u32 = 0xC612_0002;
    const HOST_C: u32 = 0xC612_0003;

    fn frame(source: u32, destination: u32, hop_limit: u8, body: u8) -> OverlayFrame {
        OverlayFrame {
            source_address: source,
            destination_address: destination,
            hop_limit,
            payload: vec![body],
        }
    }

    // Address plan ---------------------------------------------------------

    #[test]
    fn only_lab_and_rfc2544_hosts_are_allowed() {
        assert!(is_allowed_host(ip(10, 255, 0, 1)));
        assert!(is_allowed_host(ip(10, 255, 0, 254)));
        assert!(is_allowed_host(ip(198, 18, 0, 0)));
        assert!(is_allowed_host(ip(198, 19, 255, 255)));

        assert!(!is_allowed_host(ip(10, 255, 0, 0)));
        assert!(!is_allowed_host(ip(10, 255, 0, 255)));
        assert!(!is_allowed_host(ip(198, 17, 255, 255)));
        assert!(!is_allowed_host(ip(198, 20, 0, 0)));
        assert!(!is_allowed_host(ip(1, 1, 1, 1)));
        assert!(!is_allowed_host(u32::MAX));
        assert!(!is_allowed_host(0));
    }

    #[test]
    fn broadcasts_are_emulated_only_inside_the_switch() {
        assert!(is_overlay_broadcast(ip(255, 255, 255, 255)));
        assert!(is_overlay_broadcast(ip(10, 255, 0, 255)));
        assert!(!is_overlay_broadcast(ip(10, 255, 0, 1)));
        assert!(!is_overlay_broadcast(ip(198, 18, 0, 1)));

        assert!(is_forbidden_egress(ip(255, 255, 255, 255)));
        assert!(is_forbidden_egress(ip(10, 255, 0, 255)));
        assert!(is_forbidden_egress(ip(8, 8, 8, 8)));
        assert!(is_forbidden_egress(ip(240, 0, 0, 1)));
        assert!(!is_forbidden_egress(ip(198, 18, 0, 1)));
    }

    #[test]
    fn overlay_targets_accept_allowed_hosts_and_broadcasts_only() {
        assert!(is_allowed_overlay_target(ip(10, 255, 0, 2)));
        assert!(is_allowed_overlay_target(ip(198, 18, 1, 2)));
        assert!(is_allowed_overlay_target(ip(255, 255, 255, 255)));
        assert!(!is_allowed_overlay_target(ip(192, 168, 1, 1)));
        assert!(!is_allowed_overlay_target(ip(198, 17, 0, 1)));
    }

    // Switch ---------------------------------------------------------------

    #[test]
    fn attaches_only_valid_unique_hosts() {
        let mut switch = VirtualOverlaySwitch::default();
        assert!(switch.attach_port("a", HOST_A));
        assert!(switch.attach_port("b", HOST_B));
        assert!(!switch.attach_port("a", HOST_C));
        assert!(!switch.attach_port("c", HOST_A));
        assert!(!switch.attach_port("d", ip(8, 8, 8, 8)));
        assert!(!switch.attach_port("e", ip(255, 255, 255, 255)));
        assert_eq!(switch.port_count(), 2);
    }

    #[test]
    fn unicast_is_delivered_only_to_the_target_with_decremented_hop_limit() {
        let mut switch = VirtualOverlaySwitch::default();
        switch.attach_port("a", HOST_A);
        switch.attach_port("b", HOST_B);
        switch.attach_port("c", HOST_C);

        let deliveries = switch.submit(0, "a", &frame(HOST_A, HOST_B, 3, 9));

        assert_eq!(deliveries.len(), 1);
        assert_eq!(deliveries[0].port_id, "b");
        assert_eq!(deliveries[0].frame.hop_limit, 2);
        assert_eq!(deliveries[0].frame.source_address, HOST_A);
        assert_eq!(deliveries[0].frame.payload, vec![9]);
        assert_eq!(switch.frames_delivered, 1);
    }

    #[test]
    fn broadcasts_reach_every_other_port_and_never_the_sender() {
        let mut switch = VirtualOverlaySwitch::default();
        switch.attach_port("a", HOST_A);
        switch.attach_port("b", HOST_B);
        switch.attach_port("c", HOST_C);

        let limited = switch.submit(0, "a", &frame(HOST_A, LIMITED_BROADCAST, 4, 0));
        let mut ids: Vec<&str> = limited.iter().map(|d| d.port_id.as_str()).collect();
        ids.sort_unstable();
        assert_eq!(ids, ["b", "c"]);
        assert_eq!(switch.frames_delivered, 2);

        let directed = switch.submit(0, "a", &frame(HOST_A, LAB_SUBNET_BROADCAST, 4, 0));
        assert_eq!(directed.len(), 2);
    }

    #[test]
    fn invalid_source_target_and_hop_limit_are_dropped_with_separate_counters() {
        let mut switch = VirtualOverlaySwitch::default();
        switch.attach_port("a", HOST_A);
        switch.attach_port("b", HOST_B);

        assert!(switch
            .submit(0, "missing", &frame(HOST_A, HOST_B, 4, 0))
            .is_empty());
        assert!(switch
            .submit(0, "a", &frame(HOST_B, HOST_B, 4, 0))
            .is_empty());
        assert!(switch
            .submit(0, "a", &frame(HOST_A, ip(8, 8, 8, 8), 4, 0))
            .is_empty());
        assert!(switch
            .submit(0, "a", &frame(HOST_A, ip(240, 0, 0, 1), 4, 0))
            .is_empty());
        assert!(switch
            .submit(0, "a", &frame(HOST_A, HOST_B, 0, 0))
            .is_empty());

        assert_eq!(switch.dropped_invalid_source, 2);
        assert_eq!(switch.dropped_invalid_target, 2);
        assert_eq!(switch.dropped_hop_limit, 1);
        assert_eq!(switch.frames_delivered, 0);
    }

    #[test]
    fn unknown_and_self_unicast_are_dropped() {
        let mut switch = VirtualOverlaySwitch::default();
        switch.attach_port("a", HOST_A);
        switch.attach_port("b", HOST_B);

        assert!(switch
            .submit(0, "a", &frame(HOST_A, HOST_C, 4, 0))
            .is_empty());
        assert!(switch
            .submit(0, "a", &frame(HOST_A, HOST_A, 4, 0))
            .is_empty());
        assert_eq!(switch.dropped_unknown_unicast, 2);
    }

    #[test]
    fn per_port_window_budget_is_enforced_and_recovers_after_the_window() {
        let mut switch = VirtualOverlaySwitch::new(2, 1_000, 32).unwrap();
        switch.attach_port("a", HOST_A);
        switch.attach_port("b", HOST_B);

        assert_eq!(switch.submit(0, "a", &frame(HOST_A, HOST_B, 4, 0)).len(), 1);
        assert_eq!(switch.submit(0, "a", &frame(HOST_A, HOST_B, 4, 0)).len(), 1);
        assert!(switch
            .submit(0, "a", &frame(HOST_A, HOST_B, 4, 0))
            .is_empty());
        assert_eq!(switch.dropped_rate_limited, 1);

        // Port b has its own budget.
        assert_eq!(switch.submit(0, "b", &frame(HOST_B, HOST_A, 4, 0)).len(), 1);

        assert_eq!(
            switch
                .submit(1_000, "a", &frame(HOST_A, HOST_B, 4, 0))
                .len(),
            1
        );
        assert_eq!(switch.dropped_rate_limited, 1);
    }

    #[test]
    fn clock_going_backwards_starts_a_fresh_window() {
        let mut switch = VirtualOverlaySwitch::new(1, 1_000, 32).unwrap();
        switch.attach_port("a", HOST_A);
        switch.attach_port("b", HOST_B);

        assert_eq!(
            switch.submit(500, "a", &frame(HOST_A, HOST_B, 4, 0)).len(),
            1
        );
        assert!(switch
            .submit(500, "a", &frame(HOST_A, HOST_B, 4, 0))
            .is_empty());
        assert_eq!(
            switch.submit(100, "a", &frame(HOST_A, HOST_B, 4, 0)).len(),
            1
        );
    }

    #[test]
    fn detaching_removes_the_port_and_frees_its_address() {
        let mut switch = VirtualOverlaySwitch::default();
        switch.attach_port("a", HOST_A);
        switch.attach_port("b", HOST_B);
        assert!(switch.detach_port("b"));
        assert!(!switch.detach_port("b"));
        assert!(switch
            .submit(0, "a", &frame(HOST_A, HOST_B, 4, 0))
            .is_empty());
        assert!(switch
            .submit(0, "a", &frame(HOST_A, LIMITED_BROADCAST, 4, 0))
            .is_empty());
        assert!(switch.attach_port("c", HOST_B));
    }

    #[test]
    fn port_limit_bounds_broadcast_fan_out() {
        let mut switch = VirtualOverlaySwitch::new(64, 1_000, 2).unwrap();
        assert!(switch.attach_port("a", HOST_A));
        assert!(switch.attach_port("b", HOST_B));
        assert!(!switch.attach_port("c", HOST_C));
        assert_eq!(switch.port_count(), 2);

        let deliveries = switch.submit(0, "a", &frame(HOST_A, LIMITED_BROADCAST, 4, 0));
        assert_eq!(deliveries.len(), 1);
        assert_eq!(deliveries[0].port_id, "b");
    }

    #[test]
    fn egress_guard_rejects_broadcasts_and_out_of_range_destinations() {
        assert!(may_egress(&frame(HOST_A, HOST_B, 4, 0)));
        assert!(!may_egress(&frame(HOST_A, LIMITED_BROADCAST, 4, 0)));
        assert!(!may_egress(&frame(HOST_A, LAB_SUBNET_BROADCAST, 4, 0)));
        assert!(!may_egress(&frame(HOST_A, ip(8, 8, 8, 8), 4, 0)));
        assert!(!may_egress(&frame(HOST_A, HOST_B, 0, 0)));
    }

    // IPv4 -----------------------------------------------------------------

    /// Independent checksum implementation used only to build and verify fixtures.
    fn checksum(bytes: &[u8]) -> u16 {
        let mut sum: u32 = 0;
        let mut index = 0;
        while index + 1 < bytes.len() {
            sum += u32::from(u16::from_be_bytes([bytes[index], bytes[index + 1]]));
            index += 2;
        }
        if index < bytes.len() {
            sum += u32::from(bytes[index]) << 8;
        }
        while sum > 0xFFFF {
            sum = (sum & 0xFFFF) + (sum >> 16);
        }
        !(sum as u16)
    }

    fn packet(ttl: u8, protocol: u8, payload_size: usize, options: usize) -> Vec<u8> {
        let header_length = 20 + options;
        let total_length = header_length + payload_size;
        let mut bytes = vec![0u8; total_length];
        bytes[0] = 0x40 | (header_length as u8 / 4);
        bytes[2] = (total_length >> 8) as u8;
        bytes[3] = total_length as u8;
        bytes[8] = ttl;
        bytes[9] = protocol;
        write_u32(&mut bytes, 12, HOST_A);
        write_u32(&mut bytes, 16, HOST_B);
        for (index, byte) in bytes[header_length..].iter_mut().enumerate() {
            *byte = 0x40 + index as u8;
        }
        let sum = checksum(&bytes[..header_length]);
        bytes[10] = (sum >> 8) as u8;
        bytes[11] = sum as u8;
        bytes
    }

    fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
        bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
    }

    fn header_sum(bytes: &[u8]) -> u16 {
        let mut sum: u32 = 0;
        let mut index = 0;
        while index + 1 < bytes.len() {
            sum += u32::from(u16::from_be_bytes([bytes[index], bytes[index + 1]]));
            index += 2;
        }
        while sum > 0xFFFF {
            sum = (sum & 0xFFFF) + (sum >> 16);
        }
        sum as u16
    }

    #[test]
    fn parses_a_valid_header() {
        let header = parse_ipv4(&packet(64, 17, 4, 0)).unwrap();
        assert_eq!(header.source_address, HOST_A);
        assert_eq!(header.destination_address, HOST_B);
        assert_eq!(header.protocol, 17);
        assert_eq!(header.ttl, 64);
        assert_eq!(header.payload_offset, 20);
        assert_eq!(header.total_length, 24);
    }

    #[test]
    fn rejects_malformed_headers() {
        assert!(parse_ipv4(&[0u8; 19]).is_none());

        let mut wrong_version = packet(64, 17, 4, 0);
        wrong_version[0] = 0x55;
        assert!(parse_ipv4(&wrong_version).is_none());

        let mut short_header = packet(64, 17, 4, 0);
        short_header[0] = 0x44;
        assert!(parse_ipv4(&short_header).is_none());

        let mut header_longer_than_packet = packet(64, 17, 4, 0);
        header_longer_than_packet[0] = 0x4F;
        assert!(parse_ipv4(&header_longer_than_packet).is_none());

        let mut total_too_small = packet(64, 17, 4, 0);
        total_too_small[2] = 0;
        total_too_small[3] = 10;
        assert!(parse_ipv4(&total_too_small).is_none());

        let mut total_too_large = packet(64, 17, 4, 0);
        total_too_large[3] = 120;
        assert!(parse_ipv4(&total_too_large).is_none());

        assert!(parse_ipv4(&packet(0, 17, 4, 0)).is_none());
    }

    #[test]
    fn forwarding_decrements_ttl_and_recomputes_a_valid_checksum() {
        let original = packet(9, 17, 4, 0);
        let forwarded = forward_ipv4(&original).unwrap();

        assert_eq!(forwarded[8], 8);
        assert_eq!(forwarded.len(), original.len());
        assert_eq!(header_sum(&forwarded[..20]), 0xFFFF);
        assert_eq!(forwarded[20..], original[20..]);
        assert_eq!(original[8], 9);
    }

    #[test]
    fn forwarding_keeps_options_and_checksums_only_the_header() {
        let original = packet(64, 17, 6, 4);
        let forwarded = forward_ipv4(&original).unwrap();

        assert_eq!(parse_ipv4(&forwarded).unwrap().payload_offset, 24);
        assert_eq!(forwarded.len(), 30);
        assert_eq!(header_sum(&forwarded[..24]), 0xFFFF);
    }

    fn icmp_echo_request(kind: u8, code: u8, payload_size: usize) -> Vec<u8> {
        let icmp_length = 8 + payload_size;
        let total_length = 20 + icmp_length;
        let mut bytes = vec![0u8; total_length];
        bytes[0] = 0x45;
        bytes[2] = (total_length >> 8) as u8;
        bytes[3] = total_length as u8;
        bytes[8] = 64;
        bytes[9] = ICMP_PROTOCOL;
        write_u32(&mut bytes, 12, HOST_A);
        write_u32(&mut bytes, 16, HOST_B);
        bytes[20] = kind;
        bytes[21] = code;
        bytes[24] = 0x12;
        bytes[25] = 0x34;
        for index in 0..payload_size {
            bytes[28 + index] = 0x60 + index as u8;
        }
        let icmp_sum = checksum(&bytes[20..20 + icmp_length]);
        bytes[22] = (icmp_sum >> 8) as u8;
        bytes[23] = icmp_sum as u8;
        let header_sum = checksum(&bytes[..20]);
        bytes[10] = (header_sum >> 8) as u8;
        bytes[11] = header_sum as u8;
        bytes
    }

    #[test]
    fn echo_request_produces_a_valid_reply_with_swapped_addresses() {
        let request = icmp_echo_request(8, 0, 8);
        let reply = build_echo_reply(&request).unwrap();

        let header = parse_ipv4(&reply).unwrap();
        assert_eq!(header.source_address, HOST_B);
        assert_eq!(header.destination_address, HOST_A);
        assert_eq!(header.ttl, 64);
        assert_eq!(header.protocol, ICMP_PROTOCOL);
        assert_eq!(reply[20], 0);
        assert_eq!(header_sum(&reply[..20]), 0xFFFF);
        assert_eq!(header_sum(&reply[20..]), 0xFFFF);
        assert_eq!(request[24..], reply[24..]);
        assert_eq!(request[20], 8);
    }

    #[test]
    fn non_echo_and_truncated_packets_get_no_reply() {
        assert!(build_echo_reply(&icmp_echo_request(0, 0, 4)).is_none());
        assert!(build_echo_reply(&icmp_echo_request(8, 1, 4)).is_none());
        assert!(build_echo_reply(&packet(64, 17, 4, 0)).is_none());
        assert!(build_echo_reply(&[]).is_none());
        let truncated = icmp_echo_request(8, 0, 4)[..24].to_vec();
        assert!(build_echo_reply(&truncated).is_none());
    }

    #[test]
    fn corrupted_checksums_get_no_reply() {
        let mut corrupted_icmp = icmp_echo_request(8, 0, 4);
        corrupted_icmp[28] = corrupted_icmp[28].wrapping_add(1);
        assert!(build_echo_reply(&corrupted_icmp).is_none());

        let mut corrupted_header = icmp_echo_request(8, 0, 4);
        corrupted_header[12] = corrupted_header[12].wrapping_add(1);
        assert!(build_echo_reply(&corrupted_header).is_none());
    }

    #[test]
    fn forwarding_rejects_exhausted_ttl_and_bad_checksum() {
        assert!(forward_ipv4(&packet(1, 17, 4, 0)).is_none());

        let mut corrupted = packet(64, 17, 4, 0);
        corrupted[10] = corrupted[10].wrapping_add(1);
        assert!(forward_ipv4(&corrupted).is_none());

        assert!(forward_ipv4(&[]).is_none());
    }

    // Adversarial input ----------------------------------------------------

    /// Small deterministic LCG so robustness tests need no dependencies.
    struct Lcg(u64);

    impl Lcg {
        fn next_u32(&mut self) -> u32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as u32
        }

        fn next_usize(&mut self, end: usize) -> usize {
            if end == 0 {
                0
            } else {
                self.next_u32() as usize % end
            }
        }

        fn next_u8(&mut self) -> u8 {
            self.next_u32() as u8
        }

        fn next_u64(&mut self) -> u64 {
            (u64::from(self.next_u32()) << 32) | u64::from(self.next_u32())
        }
    }

    #[test]
    fn ipv4_parsing_and_forwarding_never_panic_on_random_input() {
        let mut random = Lcg(20_261_222);
        for _ in 0..5_000 {
            let mut bytes = vec![0u8; random.next_usize(80)];
            for byte in &mut bytes {
                *byte = random.next_u8();
            }
            if parse_ipv4(&bytes).is_none() {
                assert!(forward_ipv4(&bytes).is_none());
            } else {
                // Forwarding may still reject (checksum, TTL), but must never panic.
                let _ = forward_ipv4(&bytes);
            }
        }
    }

    #[test]
    fn structured_packets_with_mutated_fields_are_handled_safely() {
        let mut random = Lcg(424_242);
        let base = packet(64, 17, 8, 0);
        for _ in 0..2_000 {
            let mut mutated = base.clone();
            for _ in 0..random.next_usize(6) {
                let index = random.next_usize(mutated.len());
                mutated[index] = random.next_u8();
            }
            if let Some(header) = parse_ipv4(&mutated) {
                assert!(header.total_length <= mutated.len());
                assert!(header.payload_offset >= MIN_HEADER_BYTES);
            }
            let _ = forward_ipv4(&mutated);
        }
    }

    #[test]
    fn switch_never_panics_on_random_sources_targets_and_payloads() {
        let mut random = Lcg(7);
        let mut switch = VirtualOverlaySwitch::new(8, 1_000, 4).unwrap();
        let addresses = [
            0x0AFF_0001u32,
            0x0AFF_00FE,
            0xC612_0000,
            0xC613_FFFF,
            0x0808_0808,
            u32::MAX,
            0,
        ];
        for (index, address) in addresses.iter().enumerate() {
            switch.attach_port(&format!("port-{index}"), *address);
        }

        let mut now = 0u64;
        for _ in 0..5_000 {
            now += u64::from(random.next_u32() % 3);
            let source = addresses[random.next_usize(addresses.len())];
            let target = if random.next_u32().is_multiple_of(2) {
                addresses[random.next_usize(addresses.len())]
            } else {
                random.next_u32()
            };
            let frame = OverlayFrame {
                source_address: source,
                destination_address: target,
                hop_limit: (random.next_u32() % 5) as u8,
                payload: vec![0u8; random.next_usize(12)],
            };
            let port_id = format!("port-{}", random.next_usize(6));
            for delivery in switch.submit(now, &port_id, &frame) {
                assert!(delivery.frame.hop_limit < frame.hop_limit);
                assert_ne!(delivery.port_id, port_id);
            }
        }
    }

    #[test]
    fn egress_guard_never_allows_broadcast_or_foreign_targets() {
        let mut random = Lcg(99);
        for _ in 0..5_000 {
            let frame = OverlayFrame {
                source_address: random.next_u32(),
                destination_address: random.next_u32(),
                hop_limit: (random.next_u32() % 4) as u8,
                payload: Vec::new(),
            };
            if may_egress(&frame) {
                assert!(is_allowed_host(frame.destination_address));
                assert!(is_allowed_host(frame.source_address));
                assert!(frame.hop_limit > 0);
                assert!(!is_overlay_broadcast(frame.destination_address));
            }
            let _ = random.next_u64();
        }
    }
}
