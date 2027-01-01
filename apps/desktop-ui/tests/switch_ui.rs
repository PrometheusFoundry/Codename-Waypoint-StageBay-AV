//! Switch and port panel of the IP page (SSR, synthetic data) and its typed-value helpers.
use cablepath_desktop_ui::project_ui::ProjectCtl;
use cablepath_desktop_ui::switch_ui::*;
use cablepath_ipplan::IpPlan;
use cablepath_ipplan::topology::{Addressing, PortLink, Switch, Uplink};
use leptos::prelude::*;

fn executor() -> Owner {
    let owner = Owner::new();
    owner.set();
    owner
}

#[test]
fn an_empty_figure_is_not_stated_and_a_bad_one_is_refused() {
    assert_eq!(opt_num::<u16>("  ", "Ports"), Ok(None));
    assert_eq!(opt_num::<u16>("24", "Ports"), Ok(Some(24)));
    let e = opt_num::<u16>("abc", "Ports").unwrap_err();
    assert!(e.starts_with("Ports : "), "{e}");
    assert!(opt_num::<u16>("-3", "Ports").is_err());
}

#[test]
fn vlans_are_sorted_unique_and_inside_the_valid_range() {
    assert_eq!(vlan_list(""), Ok(vec![]));
    assert_eq!(vlan_list("20, 10 20;30"), Ok(vec![10, 20, 30]));
    assert!(vlan_list("0").is_err());
    assert!(vlan_list("4095").is_err());
    assert!(vlan_list("10, x").is_err());
}

#[test]
fn ids_take_the_first_free_number() {
    let ids = ["sw1", "sw3"];
    assert_eq!(next_id("sw", ids.iter().copied()), "sw2");
    assert_eq!(next_id("lk", std::iter::empty()), "lk1");
}

#[test]
fn the_panel_lists_switches_ports_and_uplinks_with_blanks_shown_as_not_stated() {
    let _owner = executor();
    let ctl = ProjectCtl::inert(true, true);
    let mut p = IpPlan::default();
    for (id, name) in [("sw1", "Coeur"), ("sw2", "Scene")] {
        p.add_switch(Switch {
            id: id.into(),
            name: name.into(),
            port_count: (id == "sw1").then_some(24),
            ..Default::default()
        })
        .unwrap();
    }
    p.add_link(PortLink {
        id: "lk1".into(),
        label: "Camera 1".into(),
        switch: "sw1".into(),
        port: "7".into(),
        vlan: Some(20),
        addressing: Addressing::Static,
        ..Default::default()
    })
    .unwrap();
    p.add_uplink(Uplink {
        id: "up1".into(),
        a_switch: "sw1".into(),
        a_port: "24".into(),
        b_switch: "sw2".into(),
        b_port: "1".into(),
        speed_mbps: Some(10000),
        vlans: vec![20],
    })
    .unwrap();
    ctl.ip_plan.set(Some(serde_json::to_string(&p).unwrap()));
    let h = view! { <SwitchPanel ctl=ctl /> }.to_html();
    assert_eq!(h.matches("sw-row").count(), 2, "{h}");
    assert!(h.contains("Coeur") && h.contains("Scene"), "{h}");
    assert_eq!(h.matches("lk-row").count(), 1, "{h}");
    assert!(h.contains("Camera 1") && h.contains("Statique"), "{h}");
    assert_eq!(h.matches("up-row").count(), 1, "{h}");
    assert!(h.contains("Coeur 24") && h.contains("Scene 1"), "{h}");
    // the second switch has no stated port count: a dash, never a number
    assert!(h.contains("\u{2014}"), "{h}");
    // the three forms are there and the add buttons start disabled
    assert!(
        h.contains("switch-form") && h.contains("link-form") && h.contains("uplink-form"),
        "{h}"
    );
    let add = &h[h.find("sw-add").unwrap()..];
    assert!(add[..add.find('>').unwrap()].contains("disabled"), "{h}");
}
