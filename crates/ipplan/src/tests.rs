use super::*;

fn gear(ips: &[(&str, &str)]) -> Gear {
    let mut g = Gear::default();
    for (id, ip) in ips {
        g.add_item(id, id).unwrap();
        g.items.last_mut().unwrap().ip = (*ip).into();
    }
    g
}

fn plan() -> IpPlan {
    let mut p = IpPlan::default();
    p.add_network("ctl", "Contr\u{f4}le", "10.0.1.0/24", Some(10))
        .unwrap();
    p.add_network("vid", "Vid\u{e9}o", "10.0.2.0/24", Some(20))
        .unwrap();
    p
}

#[test]
fn cidr_parsing_ignores_host_bits_and_refuses_junk() {
    assert_eq!(parse_cidr("10.0.1.77/24"), parse_cidr("10.0.1.0/24"));
    assert!(parse_cidr("10.0.1.0/33").is_none());
    assert!(parse_cidr("10.0.1.0").is_none());
    assert!(parse_cidr("nope/8").is_none());
    assert!(plan().add_network("x", "x", "10.0.1.0/99", None).is_err());
}

#[test]
fn list_reads_items_and_entries_and_deduces_network() {
    let g = gear(&[("a", "10.0.1.5"), ("b", "10.0.2.9"), ("c", "")]);
    let mut p = plan();
    p.add_entry(Entry {
        id: "e1".into(),
        device: "a".into(),
        label: "NIC 2".into(),
        ip: "10.0.2.5".into(),
        network: String::new(),
        note: String::new(),
    })
    .unwrap();
    let rows = p.list(&g);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].network, "ctl");
    assert_eq!(rows[2].name, "a");
    assert_eq!(rows[2].network, "vid");
    assert_eq!(p.missing(&g), vec!["c"]);
}

#[test]
fn duplicate_on_same_network_is_an_error_and_never_auto_dismissed() {
    let g = gear(&[("a", "10.0.1.5"), ("b", "10.0.1.5"), ("c", "10.0.1.6")]);
    let p = plan();
    let f = p.check(&g);
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].key, "dup:10.0.1.5");
    assert_eq!(f[0].severity, Severity::Error);
    assert_eq!(f[0].rows.len(), 2);
    assert_eq!(f[0].accepted, None);
}

#[test]
fn same_address_on_two_declared_networks_is_not_a_duplicate() {
    let g = gear(&[("a", "10.0.1.5")]);
    let mut p = plan();
    p.add_entry(Entry {
        id: "e1".into(),
        device: String::new(),
        label: "Ext".into(),
        ip: "10.0.1.5".into(),
        network: "vid".into(), // explicit other network
        note: String::new(),
    })
    .unwrap();
    let f = p.check(&g);
    assert!(f.iter().all(|x| !x.key.starts_with("dup:")), "{f:?}");
    // but it is outside the range of the network it claims
    assert!(f.iter().any(|x| x.key == "range:entry:e1"));
}

#[test]
fn row_without_network_collides_with_any_network() {
    let g = gear(&[("a", "192.168.0.9"), ("b", "192.168.0.9")]);
    assert_eq!(plan().check(&g).len(), 1);
}

#[test]
fn invalid_text_is_kept_and_reported_not_repaired() {
    let g = gear(&[("a", "10.0.1.300"), ("b", "010.0.1.5")]);
    let p = plan();
    let f = p.check(&g);
    assert_eq!(
        f.iter().filter(|x| x.key.starts_with("invalid:")).count(),
        2
    );
    assert_eq!(p.list(&g)[0].ip, "10.0.1.300");
}

#[test]
fn unknown_device_in_entry_is_flagged() {
    let g = gear(&[]);
    let mut p = plan();
    p.add_entry(Entry {
        id: "e".into(),
        device: "gone".into(),
        label: "x".into(),
        ip: "10.0.1.2".into(),
        network: String::new(),
        note: String::new(),
    })
    .unwrap();
    assert!(p.check(&g).iter().any(|f| f.key == "device:entry:e"));
}

#[test]
fn acceptance_needs_a_reason_and_can_be_withdrawn() {
    let g = gear(&[("a", "10.0.1.5"), ("b", "10.0.1.5")]);
    let mut p = plan();
    assert!(p.accept("dup:10.0.1.5", "  ").is_err());
    p.accept("dup:10.0.1.5", "Redondance VRRP, adresse virtuelle")
        .unwrap();
    assert_eq!(
        p.check(&g)[0].accepted.as_deref(),
        Some("Redondance VRRP, adresse virtuelle")
    );
    p.withdraw("dup:10.0.1.5");
    assert_eq!(p.check(&g)[0].accepted, None);
}

#[test]
fn set_ip_writes_back_to_the_item_and_to_entries() {
    let mut g = gear(&[("a", "10.0.1.5")]);
    let mut p = plan();
    p.add_entry(Entry {
        id: "e".into(),
        device: "a".into(),
        label: "n2".into(),
        ip: "10.0.2.5".into(),
        network: String::new(),
        note: String::new(),
    })
    .unwrap();
    p.set_ip(&mut g, &RowRef::Item("a".into()), " 10.0.1.50 ")
        .unwrap();
    p.set_ip(&mut g, &RowRef::Entry("e".into()), "10.0.2.50")
        .unwrap();
    assert_eq!(g.items[0].ip, "10.0.1.50");
    assert_eq!(p.entries[0].ip, "10.0.2.50");
    assert!(
        p.set_ip(&mut g, &RowRef::Item("zz".into()), "1.1.1.1")
            .is_err()
    );
}

#[test]
fn removing_a_network_releases_explicit_assignments() {
    let mut p = plan();
    p.add_entry(Entry {
        id: "e".into(),
        device: String::new(),
        label: "x".into(),
        ip: "10.0.9.1".into(),
        network: "ctl".into(),
        note: String::new(),
    })
    .unwrap();
    p.remove_network("ctl");
    assert!(p.entries[0].network.is_empty());
}

#[test]
fn sorted_is_numeric_and_csv_quotes_and_neutralises_formulas() {
    let g = gear(&[("b", "10.0.1.10"), ("a", "10.0.1.9"), ("z", "bad")]);
    let p = plan();
    let rows = sorted(p.list(&g));
    assert_eq!(rows[0].ip, "10.0.1.9");
    assert_eq!(rows[2].ip, "bad");
    let mut g2 = gear(&[("=cmd", "10.0.1.1")]);
    g2.items[0].name = "=cmd,\"x\"".into();
    let csv = ip_list_csv(&p, &p.list(&g2));
    assert!(csv.contains("\"'=cmd,\"\"x\"\"\""), "{csv}");
    assert!(csv.starts_with("Adresse,Appareil"));
}

#[test]
fn plan_round_trips_through_json_with_defaults() {
    let p: IpPlan = serde_json::from_str("{}").unwrap();
    assert_eq!(p, IpPlan::default());
    let q = plan();
    let back: IpPlan = serde_json::from_str(&serde_json::to_string(&q).unwrap()).unwrap();
    assert_eq!(q, back);
}

#[test]
fn a_port_ip_typed_on_the_gear_page_is_listed_edited_and_checked() {
    use cablepath_gear::{Dir, Port, PortInfo};
    let mut g = gear(&[("a", "10.0.1.5")]);
    g.add_module(
        "a",
        "LAN",
        vec![Port {
            id: "eth2".into(),
            label: "ETH 2".into(),
            signal: "Ethernet".into(),
            dir: Dir::Io,
            connector: "RJ45".into(),
        }],
    )
    .unwrap();
    g.set_port_info(
        "a",
        "eth2",
        PortInfo { ip: "10.0.1.5".into(), rate: "1G".into(), ..Default::default() },
    )
    .unwrap();
    let mut p = IpPlan::default();
    let rows = p.list(&g);
    let port_row = rows.iter().find(|r| matches!(r.at, RowRef::Port(..))).unwrap();
    assert_eq!((port_row.label.as_str(), port_row.ip.as_str(), port_row.note.as_str()), ("ETH 2", "10.0.1.5", "1G"));
    // The same address on the main interface and on a port is a duplicate.
    assert!(p.check(&g).iter().any(|f| f.message.contains("10.0.1.5")), "{:?}", p.check(&g));
    p.set_ip(&mut g, &RowRef::Port("a".into(), "eth2".into()), "10.0.1.6").unwrap();
    assert_eq!(g.item("a").unwrap().port_info["eth2"].ip, "10.0.1.6");
    assert_eq!(g.item("a").unwrap().port_info["eth2"].rate, "1G", "other fields are kept");
}

// ---- topology (network plan slice 1) ----

use crate::topology::{Addressing, PortLink, Switch, Uplink};

fn sw(id: &str, vlans: &[u16]) -> Switch {
    Switch {
        id: id.into(),
        name: id.to_uppercase(),
        port_count: Some(24),
        max_speed_mbps: Some(1000),
        vlans: vlans.to_vec(),
        ..Default::default()
    }
}

fn link(id: &str, device: &str, s: &str, port: &str) -> PortLink {
    PortLink {
        id: id.into(),
        device: device.into(),
        switch: s.into(),
        port: port.into(),
        ..Default::default()
    }
}

fn keys(p: &IpPlan, g: &Gear) -> Vec<String> {
    p.check(g).into_iter().map(|f| f.key).collect()
}

#[test]
fn old_plans_without_topology_load_and_stay_quiet() {
    let p: IpPlan = serde_json::from_str(r#"{"networks":[],"entries":[]}"#).unwrap();
    assert!(p.switches.is_empty() && p.links.is_empty() && p.uplinks.is_empty());
    // Devices with an address are not nagged about ports until a switch exists.
    assert!(keys(&p, &gear(&[("A", "10.0.1.5")])).is_empty());
    let back: IpPlan = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(back, p);
}

#[test]
fn add_refuses_bad_input() {
    let mut p = plan();
    assert!(p.add_switch(Switch::default()).is_err());
    p.add_switch(sw("s1", &[10])).unwrap();
    assert!(p.add_switch(sw("s1", &[])).is_err());
    assert!(p.add_link(link("l1", "A", "nope", "1")).is_err());
    assert!(p.add_link(link("l1", "A", "s1", " ")).is_err());
    p.add_link(link("l1", "A", "s1", "1")).unwrap();
    assert!(p.add_link(link("l1", "B", "s1", "2")).is_err());
    assert!(
        p.add_uplink(Uplink {
            id: "u".into(),
            a_switch: "s1".into(),
            b_switch: "s1".into(),
            ..Default::default()
        })
        .is_err()
    );
}

#[test]
fn port_reused_and_noport_and_switch_removal() {
    let g = gear(&[("A", "10.0.1.5"), ("B", "10.0.1.6"), ("C", "10.0.1.7")]);
    let mut p = plan();
    p.add_switch(sw("s1", &[10])).unwrap();
    p.add_link(link("l1", "A", "s1", "Gi1")).unwrap();
    p.add_link(link("l2", "B", "s1", "gi1")).unwrap();
    let k = keys(&p, &g);
    assert!(k.contains(&"net-port:s1:gi1".to_string()));
    assert!(k.contains(&"net-noport:C".to_string()));
    assert!(!k.contains(&"net-noport:A".to_string()));
    p.remove_switch("s1");
    assert!(p.links.is_empty() && keys(&p, &g).is_empty());
}

#[test]
fn speed_portno_vlan_and_network_vlan_mismatch() {
    let g = gear(&[("A", "10.0.2.5")]); // network "vid" is VLAN 20
    let mut p = plan();
    p.add_switch(sw("s1", &[10])).unwrap();
    let mut l = link("l1", "A", "s1", "40");
    l.speed_mbps = Some(10000);
    l.vlan = Some(10);
    p.add_link(l).unwrap();
    let k = keys(&p, &g);
    for want in ["net-speed:l1", "net-portno:l1"] {
        assert!(k.contains(&want.to_string()), "{want} in {k:?}");
    }
    // VLAN 10 is declared on the switch, but the address lives on VLAN 20.
    assert!(k.iter().any(|x| x.starts_with("net-vlanmix:l1")));
    assert!(!k.contains(&"net-vlan:l1".to_string()));
    p.links[0].vlan = Some(99);
    assert!(keys(&p, &g).contains(&"net-vlan:l1".to_string()));
}

#[test]
fn poe_sums_only_known_draws_and_never_invents() {
    let g = gear(&[]);
    let mut p = plan();
    let mut s = sw("s1", &[]);
    s.poe_budget_w = Some(60);
    p.add_switch(s).unwrap();
    for (i, w) in [Some(30), Some(25), None].into_iter().enumerate() {
        let mut l = link(&format!("l{i}"), "", "s1", &format!("{}", i + 1));
        l.label = format!("cam{i}");
        l.poe_w = w;
        p.add_link(l).unwrap();
    }
    assert!(!keys(&p, &g).contains(&"net-poe:s1".to_string())); // 55 W of 60 W
    p.links[1].poe_w = Some(35);
    assert!(keys(&p, &g).contains(&"net-poe:s1".to_string())); // 65 W
}

#[test]
fn duplicate_mac_ignores_case_and_separators_and_bad_macs() {
    let g = gear(&[]);
    let mut p = plan();
    p.add_switch(sw("s1", &[])).unwrap();
    for (i, m) in ["AA:BB:CC:00:11:22", "aabb.cc00.1122", "zz", "zz"]
        .iter()
        .enumerate()
    {
        let mut l = link(&format!("l{i}"), "", "s1", &format!("{}", i + 1));
        l.label = format!("d{i}");
        l.mac = (*m).into();
        l.addressing = Addressing::Dhcp;
        p.add_link(l).unwrap();
    }
    let k = keys(&p, &g);
    assert_eq!(k.iter().filter(|x| x.starts_with("net-mac:")).count(), 1);
}

#[test]
fn vlan_must_be_carried_between_switches() {
    let g = gear(&[]);
    let mut p = plan();
    p.add_switch(sw("s1", &[10, 20])).unwrap();
    p.add_switch(sw("s2", &[10, 20])).unwrap();
    p.add_switch(sw("s3", &[10])).unwrap();
    for (i, (s, v)) in [("s1", 10), ("s2", 10), ("s3", 10), ("s1", 20), ("s2", 20)]
        .iter()
        .enumerate()
    {
        let mut l = link(&format!("l{i}"), "", s, &format!("{}", i + 1));
        l.label = format!("d{i}");
        l.vlan = Some(*v);
        p.add_link(l).unwrap();
    }
    // Trunk s1-s2 carries only VLAN 10; s3 hangs off s2 and carries 10.
    p.add_uplink(Uplink {
        id: "u1".into(),
        a_switch: "s1".into(),
        a_port: "47".into(),
        b_switch: "s2".into(),
        b_port: "47".into(),
        speed_mbps: Some(10000),
        vlans: vec![10],
    })
    .unwrap();
    p.add_uplink(Uplink {
        id: "u2".into(),
        a_switch: "s2".into(),
        a_port: "48".into(),
        b_switch: "s3".into(),
        b_port: "48".into(),
        speed_mbps: Some(1000),
        vlans: vec![10],
    })
    .unwrap();
    let k = keys(&p, &g);
    assert!(k.contains(&"net-trunk:20:s2".to_string()), "{k:?}"); // 20 not on the trunk
    assert!(!k.iter().any(|x| x.starts_with("net-trunk:10")));
    assert!(k.contains(&"net-uplink-speed:u1:s1".to_string())); // 10G on a 1G-limited switch
    // Accepting needs a written reason and then marks the finding.
    assert!(p.accept("net-trunk:20:s2", " ").is_err());
    p.accept(
        "net-trunk:20:s2",
        "VLAN 20 isol\u{e9}e sur s1 et s2 : voulu",
    )
    .unwrap();
    let f = p
        .check(&g)
        .into_iter()
        .find(|f| f.key == "net-trunk:20:s2")
        .unwrap();
    assert!(f.accepted.is_some());
}
