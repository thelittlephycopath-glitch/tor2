//! Deterministic chaos/property experiment: many pseudo-random inputs must never panic and
//! must preserve the overlay's safety invariants. This is not a proof of absence of bugs.

use gtor_core::overlay::{
    build_echo_reply, forward_ipv4, is_allowed_host, is_allowed_overlay_target, parse_ipv4,
    OverlayFrame, VirtualOverlaySwitch, ICMP_PROTOCOL,
};

fn lcg(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state
}

fn byte(state: &mut u64) -> u8 {
    (lcg(state) >> 56) as u8
}

fn gen_bytes(state: &mut u64, max: usize) -> Vec<u8> {
    let len = (lcg(state) as usize) % (max + 1);
    let mut out = vec![0u8; len];
    for b in &mut out {
        *b = byte(state);
    }
    out
}

fn make_valid_ipv4(
    payload_len: usize,
    proto: u8,
    ttl: u8,
    src: u32,
    dst: u32,
    fill: u8,
) -> Vec<u8> {
    let total = 20 + payload_len;
    let mut p = vec![0u8; total];
    p[0] = 0x45;
    p[1] = 0;
    p[2] = (total >> 8) as u8;
    p[3] = total as u8;
    p[8] = ttl;
    p[9] = proto;
    p[12..16].copy_from_slice(&src.to_be_bytes());
    p[16..20].copy_from_slice(&dst.to_be_bytes());
    for b in &mut p[20..] {
        *b = fill;
    }
    // header checksum
    let mut sum: u32 = 0;
    for i in (0..20).step_by(2) {
        sum += u16::from_be_bytes([p[i], p[i + 1]]) as u32;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    let csum = !(sum as u16);
    p[10] = (csum >> 8) as u8;
    p[11] = csum as u8;
    p
}

#[test]
fn chaos_parse_never_panics_and_lengths_are_consistent() {
    let mut state = 0xC0FFEE_u64;
    for _ in 0..100_000 {
        let buf = gen_bytes(&mut state, 96);
        if let Some(h) = parse_ipv4(&buf) {
            assert!(h.payload_offset >= 20);
            assert!(h.total_length >= h.payload_offset);
            assert!(h.total_length <= buf.len());
            assert!(h.ttl > 0);
        }
    }
}

#[test]
fn chaos_forward_never_panics_and_preserves_invariants() {
    let mut state = 0xA11CE_u64;
    for _ in 0..50_000 {
        let buf = gen_bytes(&mut state, 96);
        if let Some(out) = forward_ipv4(&buf) {
            let inp = parse_ipv4(&buf).unwrap();
            let outp = parse_ipv4(&out).unwrap();
            assert_eq!(outp.ttl, inp.ttl - 1);
            assert_eq!(outp.source_address, inp.source_address);
            assert_eq!(outp.destination_address, inp.destination_address);
            assert_eq!(outp.protocol, inp.protocol);
            assert_eq!(outp.total_length, inp.total_length);
        }
    }
}

#[test]
fn chaos_echo_responder_never_panics_and_replies_are_valid() {
    let mut state = 0xBAD5EED_u64;
    // also try some well-formed echo requests
    for i in 0..5_000u32 {
        let src = 0x0AFF_0002u32;
        let dst = 0x0AFF_0001u32;
        let mut p = make_valid_ipv4(8, ICMP_PROTOCOL, 64, src, dst, (i & 0xff) as u8);
        // ICMP echo request header
        let off = 20;
        p[off] = 8;
        p[off + 1] = 0; // type/code
        p[off + 2] = 0;
        p[off + 3] = 0; // checksum zeroed
        p[off + 4] = (i >> 8) as u8;
        p[off + 5] = i as u8; // id
        p[off + 6] = 0;
        p[off + 7] = 1; // seq
                        // icmp checksum
        let mut sum: u32 = 0;
        for j in (off..off + 8).step_by(2) {
            sum += u16::from_be_bytes([p[j], p[j + 1]]) as u32;
        }
        while (sum >> 16) != 0 {
            sum = (sum & 0xFFFF) + (sum >> 16);
        }
        let c = !(sum as u16);
        p[off + 2] = (c >> 8) as u8;
        p[off + 3] = c as u8;
        let reply = build_echo_reply(&p).expect("valid echo request should produce reply");
        let rh = parse_ipv4(&reply).expect("reply must parse");
        assert_eq!(rh.source_address, dst);
        assert_eq!(rh.destination_address, src);
        assert_eq!(rh.protocol, ICMP_PROTOCOL);
        let rp = &reply[rh.payload_offset..rh.total_length];
        assert_eq!(rp[0], 0); // echo reply
    }
    // random bytes must never panic
    for _ in 0..50_000 {
        let buf = gen_bytes(&mut state, 128);
        let _ = build_echo_reply(&buf);
    }
}

#[test]
fn chaos_switch_never_panics_and_invariants_hold() {
    let mut state = 0x1234_5678_9ABC_DEF0_u64;
    let mut sw = VirtualOverlaySwitch::default();
    let a1 = 0x0AFF_0002u32; // 10.255.0.2
    let a2 = 0x0AFF_0003u32; // 10.255.0.3
    assert!(is_allowed_host(a1));
    assert!(sw.attach_port("p1", a1));
    assert!(sw.attach_port("p2", a2));
    let mut now = 0u64;
    for _ in 0..50_000 {
        now = now.wrapping_add(lcg(&mut state) % 5);
        let op = (lcg(&mut state) % 6) as u8;
        match op {
            0 | 1 => {
                let (src_id, src_addr, _dst_addr) = if op == 0 {
                    ("p1", a1, a2)
                } else {
                    ("p2", a2, a1)
                };
                let dst = if lcg(&mut state).is_multiple_of(3) {
                    0x0AFF_00FF
                } else if op == 0 {
                    a2
                } else {
                    a1
                };
                let frame = OverlayFrame {
                    source_address: src_addr,
                    destination_address: dst,
                    hop_limit: ((lcg(&mut state) % 4) as u8),
                    payload: gen_bytes(&mut state, 32),
                };
                if !is_allowed_overlay_target(dst) {
                    continue;
                }
                let deliveries = sw.submit(now, src_id, &frame);
                for d in deliveries {
                    assert_ne!(d.port_id, src_id);
                    assert!(is_allowed_host(d.frame.source_address));
                    // hop limit decremented
                    if frame.hop_limit > 0 {
                        assert_eq!(d.frame.hop_limit, frame.hop_limit - 1);
                    }
                }
            }
            2 => {
                let _ = sw.detach_port("p1");
                let _ = sw.attach_port("p1", a1);
            }
            3 => {
                let _ = sw.detach_port("p2");
                let _ = sw.attach_port("p2", a2);
            }
            4 => {
                // malformed/random frame
                let frame = OverlayFrame {
                    source_address: (lcg(&mut state) as u32),
                    destination_address: (lcg(&mut state) as u32),
                    hop_limit: (lcg(&mut state) & 0xff) as u8,
                    payload: gen_bytes(&mut state, 16),
                };
                let _ = sw.submit(now, "p1", &frame);
            }
            _ => { /* tick */ }
        }
    }
}

#[test]
fn chaos_feature_decisions_never_panic_and_stay_bounded() {
    use gtor_core::features::{decide_recovery_v2, redact_error_class, RecoveryDecision};
    let mut state = 0xFEA7_0001_u64;
    for _ in 0..50_000 {
        let attempt = (lcg(&mut state) % 12) as u32;
        let max_attempts = 1 + (lcg(&mut state) % 12) as u32;
        let can_rotate = lcg(&mut state).is_multiple_of(2);
        match decide_recovery_v2(attempt, max_attempts, can_rotate) {
            RecoveryDecision::RetrySame { delay_ms }
            | RecoveryDecision::RotateTransport { delay_ms } => {
                assert!(delay_ms <= 30_000);
                assert!(attempt < max_attempts);
            }
            RecoveryDecision::GiveUp => assert!(attempt >= max_attempts),
        }
        let class = redact_error_class(&format!("{}-{}", lcg(&mut state), lcg(&mut state)));
        assert!(!class.is_empty());
    }
}

#[test]
fn chaos_isolation_labels_stay_consistent() {
    use gtor_core::features::HealthSnapshot;
    use gtor_core::features::HealthState;
    use gtor_core::isolation::{app_tag, IsolationKey, IsolationScope, RequestClass};
    let mut state = 0x150_A710_u64;
    let scopes = [
        IsolationScope::Shared,
        IsolationScope::PerApp,
        IsolationScope::PerAppRequestClass,
    ];
    let classes = [
        RequestClass::General,
        RequestClass::Dns,
        RequestClass::Interactive,
    ];
    for _ in 0..50_000 {
        let scope = scopes[(lcg(&mut state) % scopes.len() as u64) as usize];
        let class = classes[(lcg(&mut state) % classes.len() as u64) as usize];
        let app = format!("app{}", lcg(&mut state) % 7);
        let key = IsolationKey::new(scope, &app, class);
        let label = key.bucket_label();
        assert!(!label.is_empty());
        assert!(!label.contains("://"));
        match scope {
            IsolationScope::Shared => assert_eq!(label, "shared"),
            IsolationScope::PerApp => assert_eq!(label, format!("app:{}", app_tag(&app))),
            IsolationScope::PerAppRequestClass => {
                assert_eq!(label, format!("app:{}:{}", app_tag(&app), class.tag()))
            }
        }
        // The raw app identifier must never appear in a bucket label.
        assert!(!label.contains(&app));
        let snapshot = HealthSnapshot::new(
            HealthState::Recovering,
            (lcg(&mut state) % 10) as u32,
            Some(format!("timeout at {}", lcg(&mut state))),
        );
        assert!(snapshot.last_error_class.as_deref() == Some("timeout"));
    }
}

#[test]
fn chaos_blocklist_never_panics_and_keeps_its_invariants() {
    use gtor_core::blocklist::{BlockDecision, Blocklist};
    let mut state = 0xB10C_0001_u64;
    for _round in 0..200 {
        let mut list = Blocklist::new();
        let rule_count = (lcg(&mut state) % 40) as usize;
        for _ in 0..rule_count {
            let a = lcg(&mut state) % 5;
            let b = lcg(&mut state) % 5;
            let kind = lcg(&mut state) % 5;
            let domain = format!("d{a}.example{b}");
            let line = match kind {
                0 => format!("||{domain}^\n"),
                1 => format!("0.0.0.0 {domain}\n"),
                2 => format!("@@||{domain}^\n"),
                3 => format!("*.{domain}\n"),
                _ => format!("garbage /regex/ {}\n", lcg(&mut state)),
            };
            list.parse(&line);
        }
        // Any stored rule must match its own domain; adding an exception must always win.
        for _ in 0..50 {
            let a = lcg(&mut state) % 5;
            let b = lcg(&mut state) % 5;
            let domain = format!("d{a}.example{b}");
            let before = list.decide(&domain);
            if before == BlockDecision::Blocked {
                list.parse(&format!("@@||{domain}^\n"));
                assert_eq!(list.decide(&domain), BlockDecision::Excepted);
            }
        }
        for _ in 0..200 {
            let host = format!(
                "x{}.d{}.example{}",
                lcg(&mut state) % 3,
                lcg(&mut state) % 5,
                lcg(&mut state) % 5
            );
            let _ = list.decide(&host);
        }
        assert!(list.len() <= rule_count + 50);
    }
}
