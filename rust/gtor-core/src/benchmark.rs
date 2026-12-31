//! Benchmark harness that times every service-layer operation.
//!
//! Each operation is measured with the pure [`TimingRecorder`], so the
//! harness performs no I/O and allocates only what the operation itself
//! allocates plus the timing samples.

use crate::automation::ServiceAutomation;
use crate::chain::{ChainSelection, TunnelLayer};
use crate::circuit_policy::{CircuitPolicy, CircuitPolicySelection};
use crate::hybrid::{HybridMode, HybridSelection, HybridService};
use crate::protocol::{ProtocolSelection, VpnProtocol};
use crate::service::{
    service_for, ProtocolConfigSource, ProtocolService, ProtocolServiceSet, ServiceConfig,
    ServicePlan,
};
use crate::split_tunnel::{SplitTarget, SplitTunnelSelection};
use crate::timing::{TimingRecorder, TimingReport};

/// Default number of measured iterations per operation.
pub const DEFAULT_ITERATIONS: usize = 1000;

/// The operation names in the order they are measured and rendered.
pub const EXPECTED_OPERATIONS: &[&str] = &[
    "parse_wireguard",
    "parse_openvpn",
    "parse_mesh",
    "parse_ipcp",
    "parse_l2tp",
    "service_default_selection",
    "service_from_selection",
    "service_with_circuit_policy",
    "service_for",
    "set_from_selections",
    "plan_from_selections",
    "plan_from_configs",
    "service_start",
    "service_stop",
    "set_start",
    "set_stop",
    "hybrid_start",
    "hybrid_stop",
    "plan_start_all",
    "plan_stop_all",
    "automation_new",
    "automation_start",
    "automation_stop",
    "automation_reconfigure",
    "automation_set_protocol",
    "automation_set_hybrid",
    "automation_set_circuit_policy",
    "automation_set_split_tunnel",
    "automation_set_chain",
    "automation_set_jitter",
    "parse_blocklist",
    "blocklist_decide",
    "split_tunnel_decide",
    "chain_steps",
    "service_config_parse",
    "recovery_jittered_plan",
    "cover_schedule_next",
    "request_route_filter_dns",
];

const WIRE_GUARD_SAMPLE: &str = "[Interface]\nPrivateKey = abc\nListenPort = 51820\nAddress = 10.0.0.1/24\n\n[Peer]\nPublicKey = def\nAllowedIPs = 10.0.0.2/32\nEndpoint = 1.2.3.4:1234\n";
const OPENVPN_SAMPLE: &str = "port = 1194\ndev tun\nca = /path/ca.crt\n";
const MESH_SAMPLE: &str = "NodeID = node1\nSubnet = 10.0.0.0/24\nRelay = relay1\n";
const IPCP_SAMPLE: &str = "AuthenticName = my-ipsec\nSecretSize = 256\n";
const L2TP_SAMPLE: &str =
    "ip range = 10.0.0.0/24\nppp network = 10.0.0.0\nsubnet mask = 255.255.255.0\n";

fn wireguard_selection() -> ProtocolSelection {
    ProtocolSelection {
        selected: VpnProtocol::WireGuard,
        enabled: true,
    }
}

fn plan_start_selections() -> Vec<ProtocolSelection> {
    vec![
        ProtocolSelection {
            selected: VpnProtocol::Tor,
            enabled: true,
        },
        ProtocolSelection {
            selected: VpnProtocol::Mesh,
            enabled: true,
        },
    ]
}

fn tor_with_mesh_selection() -> HybridSelection {
    HybridSelection {
        mode: HybridMode::TorWithMesh,
    }
}

/// Measures every operation `iterations` times and returns the report.
pub fn run_all_with(iterations: usize) -> TimingReport {
    let mut recorder = TimingRecorder::new();
    for _ in 0..iterations {
        recorder.measure("parse_wireguard", || {
            let _ = crate::wire_guard::parse_config(WIRE_GUARD_SAMPLE).expect("valid config");
        });
        recorder.measure("parse_openvpn", || {
            let _ = crate::openvpn::parse_config(OPENVPN_SAMPLE).expect("valid config");
        });
        recorder.measure("parse_mesh", || {
            let _ = crate::mesh::parse_config(MESH_SAMPLE).expect("valid config");
        });
        recorder.measure("parse_ipcp", || {
            let _ = crate::ipcp::parse_config(IPCP_SAMPLE).expect("valid config");
        });
        recorder.measure("parse_l2tp", || {
            let _ = crate::l2tp::parse_config(L2TP_SAMPLE).expect("valid config");
        });

        recorder.measure("service_default_selection", || {
            let _ = ProtocolService::default_selection();
        });
        recorder.measure("service_from_selection", || {
            let _ = ProtocolService::from_selection(ProtocolSelection {
                selected: VpnProtocol::WireGuard,
                enabled: true,
            });
        });
        recorder.measure("service_with_circuit_policy", || {
            let _ = ProtocolService::with_circuit_policy(
                VpnProtocol::WireGuard,
                CircuitPolicySelection::default_selection(),
            );
        });
        recorder.measure("service_for", || {
            let _ = service_for(VpnProtocol::WireGuard);
        });
        recorder.measure("set_from_selections", || {
            let _ = ProtocolServiceSet::from_selections(vec![wireguard_selection()]);
        });
        recorder.measure("plan_from_selections", || {
            let _ = ServicePlan::from_selections(
                vec![wireguard_selection()],
                HybridSelection::default_selection(),
            );
        });
        recorder.measure("plan_from_configs", || {
            let config = crate::wire_guard::parse_config(WIRE_GUARD_SAMPLE).expect("valid config");
            let boxed: Box<dyn ProtocolConfigSource> = Box::new(config);
            let _ = ServicePlan::from_configs(vec![boxed]);
        });

        recorder.measure("service_start", || {
            let mut s = service_for(VpnProtocol::WireGuard);
            s.start().expect("start");
        });
        recorder.measure("service_stop", || {
            let mut s = service_for(VpnProtocol::WireGuard);
            s.start().expect("start");
            s.stop().expect("stop");
        });
        recorder.measure("set_start", || {
            let mut s = ProtocolServiceSet::from_selections(vec![wireguard_selection()]);
            s.start().expect("start");
        });
        recorder.measure("set_stop", || {
            let mut s = ProtocolServiceSet::from_selections(vec![wireguard_selection()]);
            s.start().expect("start");
            s.stop().expect("stop");
        });
        recorder.measure("hybrid_start", || {
            let mut h = HybridService::tor_with_mesh();
            h.tor.enabled = true;
            h.mesh.as_mut().expect("mesh service").enabled = true;
            h.start().expect("start");
        });
        recorder.measure("hybrid_stop", || {
            let mut h = HybridService::tor_with_mesh();
            h.tor.enabled = true;
            h.mesh.as_mut().expect("mesh service").enabled = true;
            h.start().expect("start");
            h.stop().expect("stop");
        });
        recorder.measure("plan_start_all", || {
            let mut p =
                ServicePlan::from_selections(plan_start_selections(), tor_with_mesh_selection());
            p.start().expect("start");
        });
        recorder.measure("plan_stop_all", || {
            let mut p =
                ServicePlan::from_selections(plan_start_selections(), tor_with_mesh_selection());
            p.start().expect("start");
            p.stop().expect("stop");
        });

        recorder.measure("automation_new", || {
            let _ = ServiceAutomation::new(
                vec![wireguard_selection()],
                HybridSelection::default_selection(),
            );
        });
        recorder.measure("automation_start", || {
            let mut a = ServiceAutomation::new(
                vec![wireguard_selection()],
                HybridSelection::default_selection(),
            );
            a.start().expect("start");
        });
        recorder.measure("automation_stop", || {
            let mut a = ServiceAutomation::new(
                vec![wireguard_selection()],
                HybridSelection::default_selection(),
            );
            a.start().expect("start");
            a.stop().expect("stop");
        });
        recorder.measure("automation_reconfigure", || {
            let mut a = ServiceAutomation::new(
                vec![wireguard_selection()],
                HybridSelection::default_selection(),
            );
            a.reconfigure(
                vec![ProtocolSelection {
                    selected: VpnProtocol::Mesh,
                    enabled: true,
                }],
                HybridSelection::default_selection(),
            )
            .expect("reconfigure");
        });
        recorder.measure("automation_set_protocol", || {
            let mut a = ServiceAutomation::new(
                vec![wireguard_selection()],
                HybridSelection::default_selection(),
            );
            a.set_protocol(ProtocolSelection {
                selected: VpnProtocol::Mesh,
                enabled: true,
            })
            .expect("set_protocol");
        });
        recorder.measure("automation_set_hybrid", || {
            let mut a = ServiceAutomation::new(
                vec![wireguard_selection()],
                HybridSelection::default_selection(),
            );
            a.set_hybrid(tor_with_mesh_selection()).expect("set_hybrid");
        });
        recorder.measure("automation_set_circuit_policy", || {
            let mut a = ServiceAutomation::new(
                vec![wireguard_selection()],
                HybridSelection::default_selection(),
            );
            a.set_circuit_policy(CircuitPolicySelection {
                policy: CircuitPolicy::NewCircuit,
                force: true,
            })
            .expect("set_circuit_policy");
        });
        recorder.measure("automation_set_split_tunnel", || {
            let mut a = ServiceAutomation::new(
                vec![wireguard_selection()],
                HybridSelection::default_selection(),
            );
            a.set_split_tunnel(
                SplitTunnelSelection::new().rule("ads.example.com", SplitTarget::Direct),
            )
            .expect("set_split_tunnel");
        });
        recorder.measure("automation_set_chain", || {
            let mut a = ServiceAutomation::new(
                vec![wireguard_selection()],
                HybridSelection::default_selection(),
            );
            a.set_chain(ChainSelection::new().tunnel(TunnelLayer::Vpn))
                .expect("set_chain");
        });
        recorder.measure("automation_set_jitter", || {
            let mut a = ServiceAutomation::new(
                vec![wireguard_selection()],
                HybridSelection::default_selection(),
            );
            a.set_jitter(0x1234).expect("set_jitter");
        });

        recorder.measure("parse_blocklist", || {
            let mut list = crate::blocklist::Blocklist::new();
            let _ = list.parse("0.0.0.0 ads.example.com\n127.0.0.1 tracker.example.net\n");
        });
        recorder.measure("blocklist_decide", || {
            let mut list = crate::blocklist::Blocklist::new();
            list.parse("0.0.0.0 ads.example.com\n");
            let _ = list.decide("ads.example.com");
        });
        recorder.measure("split_tunnel_decide", || {
            let selection = crate::split_tunnel::SplitTunnelSelection::new()
                .rule("ads.example.com", crate::split_tunnel::SplitTarget::Direct);
            let _ = selection.decide("ads.example.com");
        });
        recorder.measure("chain_steps", || {
            let _ = crate::chain::ChainSelection::new().steps();
        });

        recorder.measure("service_config_parse", || {
            let text = "protocol = wireguard\nhybrid = tor_only\n";
            let _ = ServiceConfig::parse(text);
        });

        recorder.measure("recovery_jittered_plan", || {
            let policy = crate::recovery::RecoveryBackoffPolicy::new(1_000, 60_000, 5)
                .expect("valid policy");
            let lines = [
                "line-a".to_owned(),
                "line-b".to_owned(),
                "line-c".to_owned(),
            ];
            let _ = crate::recovery::plan_automatic_recovery_jittered(
                true,
                1,
                &lines,
                &policy,
                Some(0x1234),
                250,
            );
        });
        recorder.measure("cover_schedule_next", || {
            let mut schedule =
                crate::cover_traffic::CoverTrafficIntervalSchedule::new(1_000, 5_000, 0x4242)
                    .expect("valid schedule");
            let _ = schedule.next_interval_millis();
        });

        recorder.measure("request_route_filter_dns", || {
            let mut list = crate::blocklist::Blocklist::new();
            list.parse("0.0.0.0 ads.example.com\n");
            let policy = crate::request_route::RequestRoutePolicy::new()
                .with_blocklist(list)
                .with_split_tunnel(crate::split_tunnel::SplitTunnelSelection::new());
            let hosts = vec!["ads.example.com".to_owned(), "example.com".to_owned()];
            let _ = policy.filter_dns_hosts(&hosts);
        });
    }
    recorder.report()
}

/// Measures every operation [`DEFAULT_ITERATIONS`] times.
pub fn run_all() -> TimingReport {
    run_all_with(DEFAULT_ITERATIONS)
}

/// Renders one line per timing entry.
pub fn render(report: &TimingReport) -> String {
    report
        .entries
        .iter()
        .map(|entry| {
            let s = &entry.sample;
            format!(
                "{} count={} total_ns={} min_ns={} max_ns={} mean_ns={} p50_ns={} p95_ns={} p99_ns={}",
                entry.name,
                s.count,
                s.total_ns,
                s.min_ns,
                s.max_ns,
                s.mean_ns,
                s.p50_ns,
                s.p95_ns,
                s.p99_ns
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_all_with_two_iterations_records_every_operation() {
        let report = run_all_with(2);
        assert_eq!(report.len(), EXPECTED_OPERATIONS.len());
        for &name in EXPECTED_OPERATIONS {
            let entry = report.get(name).expect(name);
            assert_eq!(entry.sample.count, 2);
        }
    }

    #[test]
    fn run_all_uses_default_iterations() {
        let report = run_all();
        assert_eq!(report.len(), EXPECTED_OPERATIONS.len());
        for &name in EXPECTED_OPERATIONS {
            let entry = report.get(name).expect(name);
            assert_eq!(entry.sample.count, DEFAULT_ITERATIONS as u64);
        }
    }

    #[test]
    fn render_contains_every_operation() {
        let report = run_all_with(1);
        let text = render(&report);
        for &name in EXPECTED_OPERATIONS {
            assert!(text.contains(name), "missing {}", name);
        }
    }
}
