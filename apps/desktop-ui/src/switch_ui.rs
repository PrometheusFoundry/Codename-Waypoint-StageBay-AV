//! Switches, port links and uplinks of the IP page (network model, slice 1).
//! The model and its findings live in `cablepath-ipplan` (topology.rs); this
//! panel only types values in and removes rows. A figure left empty means
//! "not stated", never a default, and the findings on the IP page say what the
//! typed values imply (port over the switch's count, VLAN not carried, PoE
//! over budget...).

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_gear::Gear;
use cablepath_ipplan::IpPlan;
use cablepath_ipplan::topology::{Addressing, PortLink, Switch, Uplink};
use leptos::prelude::*;

/// A whole number, or `None` when the field is empty; anything else is refused.
pub fn opt_num<T: std::str::FromStr>(text: &str, what: &str) -> Result<Option<T>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    t.parse::<T>()
        .map(Some)
        .map_err(|_| format!("{what} : {}", tr("un nombre entier est attendu.")))
}

/// VLAN ids typed as "10, 20 30"; empty is an empty list.
pub fn vlan_list(text: &str) -> Result<Vec<u16>, String> {
    let mut v = Vec::new();
    for t in text.split([',', ' ', ';']).filter(|t| !t.is_empty()) {
        let n: u16 = t
            .parse()
            .map_err(|_| format!("VLAN : {}", tr("un nombre entier est attendu.")))?;
        if !(1..=4094).contains(&n) {
            return Err(format!("VLAN : {}", tr("entre 1 et 4094.")));
        }
        if !v.contains(&n) {
            v.push(n);
        }
    }
    v.sort_unstable();
    Ok(v)
}

/// First unused id `prefix1`, `prefix2`...
pub fn next_id<'a>(prefix: &str, ids: impl Iterator<Item = &'a str> + Clone) -> String {
    (1..)
        .map(|n| format!("{prefix}{n}"))
        .find(|c| !ids.clone().any(|i| i == c))
        .unwrap_or_else(|| format!("{prefix}1"))
}

fn vlans_text(v: &[u16]) -> String {
    v.iter().map(u16::to_string).collect::<Vec<_>>().join(", ")
}

fn num_text<T: ToString>(v: Option<T>) -> String {
    v.map(|x| x.to_string())
        .unwrap_or_else(|| "\u{2014}".into())
}

pub fn addressing_label(a: Addressing) -> &'static str {
    match a {
        Addressing::Unknown => tr("Inconnu"),
        Addressing::Static => tr("Statique"),
        Addressing::Dhcp => "DHCP",
    }
}

fn parse_plan(doc: Option<String>) -> IpPlan {
    doc.and_then(|d| serde_json::from_str(&d).ok())
        .unwrap_or_default()
}

/// The panel. `ctl` carries the stored documents and their saving.
#[component]
pub fn SwitchPanel(ctl: ProjectCtl) -> impl IntoView {
    let plan = move || parse_plan(ctl.ip_plan.get());
    let gear = move || -> Gear {
        ctl.gear
            .get()
            .and_then(|d| serde_json::from_str(&d).ok())
            .unwrap_or_default()
    };
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    let apply = move |f: &dyn Fn(&mut IpPlan) -> Result<(), String>| -> bool {
        let mut p = parse_plan(ctl.ip_plan.get_untracked());
        match f(&mut p).and_then(|()| serde_json::to_string(&p).map_err(|e| e.to_string())) {
            Ok(j) => {
                err.set(None);
                ctl.on_set_ip_plan.run(Some(j));
                true
            }
            Err(e) => {
                err.set(Some(e));
                false
            }
        }
    };

    // switch form
    let (s_name, s_ports, s_speed, s_poe, s_vlans) = (
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
    );
    let add_switch = move |_| {
        let built = (|| -> Result<Switch, String> {
            Ok(Switch {
                id: String::new(),
                name: s_name.get_untracked().trim().to_string(),
                port_count: opt_num(&s_ports.get_untracked(), &tr("Ports"))?,
                max_speed_mbps: opt_num(&s_speed.get_untracked(), &tr("Vitesse max"))?,
                poe_budget_w: opt_num(&s_poe.get_untracked(), &tr("Budget PoE"))?,
                vlans: vlan_list(&s_vlans.get_untracked())?,
                ..Default::default()
            })
        })();
        match built {
            Err(e) => err.set(Some(e)),
            Ok(sw) => {
                if apply(&|p| {
                    let mut s = sw.clone();
                    s.id = next_id("sw", p.switches.iter().map(|x| x.id.as_str()));
                    p.add_switch(s)
                }) {
                    for f in [s_name, s_ports, s_speed, s_poe, s_vlans] {
                        f.set(String::new());
                    }
                }
            }
        }
    };

    // link form
    let (l_device, l_label, l_switch, l_port, l_vlan, l_speed, l_poe, l_mac) = (
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
    );
    let l_addr = RwSignal::new("unknown".to_string());
    let add_link = move |_| {
        let built = (|| -> Result<PortLink, String> {
            Ok(PortLink {
                id: String::new(),
                device: l_device.get_untracked(),
                label: l_label.get_untracked().trim().to_string(),
                switch: l_switch.get_untracked(),
                port: l_port.get_untracked().trim().to_string(),
                vlan: opt_num(&l_vlan.get_untracked(), "VLAN")?,
                speed_mbps: opt_num(&l_speed.get_untracked(), &tr("Vitesse"))?,
                poe_w: opt_num(&l_poe.get_untracked(), "PoE")?,
                addressing: match l_addr.get_untracked().as_str() {
                    "static" => Addressing::Static,
                    "dhcp" => Addressing::Dhcp,
                    _ => Addressing::Unknown,
                },
                mac: l_mac.get_untracked().trim().to_string(),
                ..Default::default()
            })
        })();
        match built {
            Err(e) => err.set(Some(e)),
            Ok(l) => {
                if apply(&|p| {
                    let mut x = l.clone();
                    x.id = next_id("lk", p.links.iter().map(|y| y.id.as_str()));
                    p.add_link(x)
                }) {
                    for f in [l_device, l_label, l_port, l_vlan, l_speed, l_poe, l_mac] {
                        f.set(String::new());
                    }
                }
            }
        }
    };

    // uplink form
    let (u_a, u_ap, u_b, u_bp, u_speed, u_vlans) = (
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
        RwSignal::new(String::new()),
    );
    let add_uplink = move |_| {
        let built = (|| -> Result<Uplink, String> {
            Ok(Uplink {
                id: String::new(),
                a_switch: u_a.get_untracked(),
                a_port: u_ap.get_untracked().trim().to_string(),
                b_switch: u_b.get_untracked(),
                b_port: u_bp.get_untracked().trim().to_string(),
                speed_mbps: opt_num(&u_speed.get_untracked(), &tr("Vitesse"))?,
                vlans: vlan_list(&u_vlans.get_untracked())?,
            })
        })();
        match built {
            Err(e) => err.set(Some(e)),
            Ok(u) => {
                if apply(&|p| {
                    let mut x = u.clone();
                    x.id = next_id("up", p.uplinks.iter().map(|y| y.id.as_str()));
                    p.add_uplink(x)
                }) {
                    for f in [u_ap, u_bp, u_speed, u_vlans] {
                        f.set(String::new());
                    }
                }
            }
        }
    };

    let switch_opts = move || {
        plan()
            .switches
            .iter()
            .map(|s| view! { <option value=s.id.clone()>{s.name.clone()}</option> })
            .collect_view()
    };
    let switch_name = move |id: &str| {
        plan()
            .switch(id)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| id.to_string())
    };
    let device_opts = move || {
        gear()
            .items
            .iter()
            .map(|i| view! { <option value=i.id.clone()>{i.name.clone()}</option> })
            .collect_view()
    };

    let switch_rows = move || {
        plan()
            .switches
            .into_iter()
            .map(|s| {
                let id = s.id.clone();
                view! {
                    <tr data-testid="sw-row">
                        <td>{s.name.clone()}</td><td>{num_text(s.port_count)}</td><td>{num_text(s.max_speed_mbps)}</td>
                        <td>{num_text(s.poe_budget_w)}</td><td>{vlans_text(&s.vlans)}</td>
                        <td><button type="button" class="btn" data-testid="sw-remove"
                            on:click=move |_| { let id = id.clone(); apply(&|p| { p.remove_switch(&id); Ok(()) }); }>{tr("Retirer")}</button></td>
                    </tr>
                }
            })
            .collect_view()
    };
    let link_rows = move || {
        let g = gear();
        plan()
            .links
            .into_iter()
            .map(|l| {
                let id = l.id.clone();
                let who = g
                    .item(&l.device)
                    .map(|i| i.name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| l.label.clone());
                view! {
                    <tr data-testid="lk-row">
                        <td>{who}</td><td>{switch_name(&l.switch)}</td><td class="mono">{l.port.clone()}</td>
                        <td>{num_text(l.vlan)}</td><td>{num_text(l.speed_mbps)}</td><td>{num_text(l.poe_w)}</td>
                        <td>{addressing_label(l.addressing)}</td><td class="mono">{l.mac.clone()}</td>
                        <td><button type="button" class="btn" data-testid="lk-remove"
                            on:click=move |_| { let id = id.clone(); apply(&|p| { p.remove_link(&id); Ok(()) }); }>{tr("Retirer")}</button></td>
                    </tr>
                }
            })
            .collect_view()
    };
    let uplink_rows = move || {
        plan()
            .uplinks
            .into_iter()
            .map(|u| {
                let id = u.id.clone();
                view! {
                    <tr data-testid="up-row">
                        <td>{format!("{} {}", switch_name(&u.a_switch), u.a_port)}</td>
                        <td>{format!("{} {}", switch_name(&u.b_switch), u.b_port)}</td>
                        <td>{num_text(u.speed_mbps)}</td><td>{vlans_text(&u.vlans)}</td>
                        <td><button type="button" class="btn" data-testid="up-remove"
                            on:click=move |_| { let id = id.clone(); apply(&|p| { p.remove_uplink(&id); Ok(()) }); }>{tr("Retirer")}</button></td>
                    </tr>
                }
            })
            .collect_view()
    };
    let text_in = |sig: RwSignal<String>, label: &'static str, testid: &'static str| {
        view! {
            <label>{label}<input class="field" data-testid=testid
                prop:value=move || sig.get() on:input=move |e| sig.set(event_target_value(&e)) /></label>
        }
    };
    let pick = |sig: RwSignal<String>, label: &'static str, testid: &'static str, opts: AnyView| {
        view! {
            <label>{label}
                <select class="field" data-testid=testid prop:value=move || sig.get()
                    on:change=move |e| sig.set(event_target_value(&e))>
                    <option value="">{"\u{2014}"}</option>
                    {opts}
                </select>
            </label>
        }
    };

    view! {
        <section data-testid="switch-panel">
            <div class="pane-head"><h2>{tr("Commutateurs")}</h2></div>
            <table class="table">
                <thead><tr><th>{tr("Nom")}</th><th>{tr("Ports")}</th><th>{tr("Vitesse max")}</th><th>{tr("Budget PoE")}</th><th>"VLAN"</th><th></th></tr></thead>
                <tbody>{switch_rows}</tbody>
            </table>
            <div class="side-form" data-testid="switch-form">
                {text_in(s_name, tr("Nom"), "sw-name")}
                {text_in(s_ports, tr("Ports"), "sw-ports")}
                {text_in(s_speed, tr("Vitesse max (Mbit/s)"), "sw-speed")}
                {text_in(s_poe, tr("Budget PoE (W)"), "sw-poe")}
                {text_in(s_vlans, tr("VLAN (10, 20\u{2026})"), "sw-vlans")}
                <button type="button" class="btn wide" data-testid="sw-add"
                    disabled=move || s_name.with(|n| n.trim().is_empty()) on:click=add_switch>{tr("Ajouter le commutateur")}</button>
            </div>

            <div class="pane-head"><h2>{tr("Ports branch\u{e9}s")}</h2></div>
            <table class="table">
                <thead><tr>
                    <th>{tr("Appareil")}</th><th>{tr("Commutateur")}</th><th>{tr("Port")}</th><th>"VLAN"</th>
                    <th>{tr("Vitesse")}</th><th>"PoE"</th><th>{tr("Adressage")}</th><th>"MAC"</th><th></th>
                </tr></thead>
                <tbody>{link_rows}</tbody>
            </table>
            <div class="side-form" data-testid="link-form">
                {pick(l_device, tr("Appareil"), "lk-device", device_opts().into_any())}
                {text_in(l_label, tr("Ou nom libre"), "lk-label")}
                {pick(l_switch, tr("Commutateur"), "lk-switch", switch_opts().into_any())}
                {text_in(l_port, tr("Port"), "lk-port")}
                {text_in(l_vlan, "VLAN", "lk-vlan")}
                {text_in(l_speed, tr("Vitesse (Mbit/s)"), "lk-speed")}
                {text_in(l_poe, tr("PoE (W)"), "lk-poe")}
                <label>{tr("Adressage")}
                    <select class="field" data-testid="lk-addr" prop:value=move || l_addr.get()
                        on:change=move |e| l_addr.set(event_target_value(&e))>
                        <option value="unknown">{tr("Inconnu")}</option>
                        <option value="static">{tr("Statique")}</option>
                        <option value="dhcp">"DHCP"</option>
                    </select>
                </label>
                {text_in(l_mac, "MAC", "lk-mac")}
                <button type="button" class="btn wide" data-testid="lk-add"
                    disabled=move || l_switch.with(|s| s.is_empty()) || l_port.with(|p| p.trim().is_empty())
                    on:click=add_link>{tr("Ajouter le port")}</button>
            </div>

            <div class="pane-head"><h2>{tr("Liaisons entre commutateurs")}</h2></div>
            <table class="table">
                <thead><tr><th>{tr("C\u{f4}t\u{e9} A")}</th><th>{tr("C\u{f4}t\u{e9} B")}</th><th>{tr("Vitesse")}</th><th>"VLAN"</th><th></th></tr></thead>
                <tbody>{uplink_rows}</tbody>
            </table>
            <div class="side-form" data-testid="uplink-form">
                {pick(u_a, tr("Commutateur A"), "up-a", switch_opts().into_any())}
                {text_in(u_ap, tr("Port A"), "up-ap")}
                {pick(u_b, tr("Commutateur B"), "up-b", switch_opts().into_any())}
                {text_in(u_bp, tr("Port B"), "up-bp")}
                {text_in(u_speed, tr("Vitesse (Mbit/s)"), "up-speed")}
                {text_in(u_vlans, tr("VLAN transport\u{e9}s"), "up-vlans")}
                <button type="button" class="btn wide" data-testid="up-add"
                    disabled=move || u_a.with(|s| s.is_empty()) || u_b.with(|s| s.is_empty())
                    on:click=add_uplink>{tr("Ajouter la liaison")}</button>
            </div>
            {move || err.get().map(|e| view! { <p role="alert" class="blockers" data-testid="switch-error">{e}</p> })}
            <p class="muted small">{tr("Une case vide veut dire \u{ab} non indiqu\u{e9} \u{bb}, jamais une valeur par d\u{e9}faut. Les constats (port hors limite, VLAN non transport\u{e9}, PoE d\u{e9}pass\u{e9}\u{2026}) apparaissent \u{e0} droite.")}</p>
        </section>
    }
}
