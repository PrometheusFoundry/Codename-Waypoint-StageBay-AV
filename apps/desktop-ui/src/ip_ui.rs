//! IP list page (Network): networks and VLANs, one list of every address, findings with a
//! written reason to accept them (AV OFFICE parity A38, slice D, ADR-0014). The model and every
//! rule are `cablepath-ipplan`; a device's main address is `Item::ip` of the equipment list, so
//! editing a row writes back there (two-way) and nothing is stored twice.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_gear::Gear;
use cablepath_ipplan::{Entry, IpPlan, Network, Row, RowRef, Severity, sorted};
use leptos::prelude::*;

fn parse<T: serde::de::DeserializeOwned + Default>(doc: Option<String>) -> T {
    doc.and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default()
}

fn next_entry_id(plan: &IpPlan) -> String {
    let n = plan
        .entries
        .iter()
        .filter_map(|e| e.id.strip_prefix('a').and_then(|n| n.parse::<u32>().ok()))
        .max()
        .unwrap_or(0);
    format!("a{}", n + 1)
}

/// First free id for a new network. Networks are told apart by name and range.
fn next_network_id(plan: &IpPlan) -> String {
    (1..)
        .map(|n| format!("n{n}"))
        .find(|id| plan.network(id).is_none())
        .unwrap_or_default()
}

#[component]
pub fn IpSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-iplist">
                <crate::components::NeedProject testid="ip-no-project" text=tr("Ouvrez un projet pour g\u{e9}rer ses adresses IP.") />
            </div>
        }
        .into_any();
    };
    let plan = move || parse::<IpPlan>(ctl.ip_plan.get());
    let gear = move || parse::<Gear>(ctl.gear.get());
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    // Apply a change to the plan and the equipment; show a refusal, or save both. The
    // equipment is saved only when it changed.
    let apply = move |f: &dyn Fn(&mut IpPlan, &mut Gear) -> Result<(), String>| -> bool {
        let mut p = parse::<IpPlan>(ctl.ip_plan.get_untracked());
        let mut g = parse::<Gear>(ctl.gear.get_untracked());
        let (p0, g0) = (p.clone(), g.clone());
        let text = |r: serde_json::Result<String>| r.map_err(|e| e.to_string());
        let saved = f(&mut p, &mut g)
            .and_then(|()| Gear::check_locks(&g0, &g))
            .and_then(|()| {
                let pj = (p != p0)
                    .then(|| text(serde_json::to_string(&p)))
                    .transpose()?;
                let gj = (g != g0)
                    .then(|| text(serde_json::to_string(&g)))
                    .transpose()?;
                Ok((pj, gj))
            });
        match saved {
            Ok((pj, gj)) => {
                err.set(None);
                if gj.is_some() {
                    ctl.on_set_gear.run(gj);
                }
                if pj.is_some() {
                    ctl.on_set_ip_plan.run(pj);
                }
                true
            }
            Err(e) => {
                err.set(Some(e));
                false
            }
        }
    };
    let nn_name = RwSignal::new(String::new());
    let nn_cidr = RwSignal::new(String::new());
    let nn_vlan = RwSignal::new(String::new());
    let ne_device = RwSignal::new(String::new());
    let ne_label = RwSignal::new(String::new());
    let ne_ip = RwSignal::new(String::new());
    let ne_note = RwSignal::new(String::new());
    // The finding being accepted (its key) and the reason typed for it.
    let asking = RwSignal::new(String::new());
    let why = RwSignal::new(String::new());

    let add_network = move |_| {
        let (name, cidr) = (nn_name.get_untracked(), nn_cidr.get_untracked());
        let vt = nn_vlan.get_untracked();
        let vlan = if vt.trim().is_empty() {
            None
        } else if let Ok(v) = vt.trim().parse::<u16>() {
            Some(v)
        } else {
            err.set(Some(tr("Le VLAN doit \u{ea}tre un nombre.").into()));
            return;
        };
        if apply(&|p, _| {
            let id = next_network_id(p);
            // Without a name, the range is what people call it.
            let name = if name.trim().is_empty() { &cidr } else { &name };
            p.add_network(&id, name, &cidr, vlan)
        }) {
            for s in [nn_name, nn_cidr, nn_vlan] {
                s.set(String::new());
            }
        }
    };
    let add_entry = move |_| {
        let (device, label, ip, note) = (
            ne_device.get_untracked(),
            ne_label.get_untracked(),
            ne_ip.get_untracked(),
            ne_note.get_untracked(),
        );
        if apply(&|p, _| {
            let id = next_entry_id(p);
            p.add_entry(Entry {
                id,
                device: device.clone(),
                label: label.clone(),
                ip: ip.clone(),
                network: String::new(),
                note: note.clone(),
            })
        }) {
            for s in [ne_device, ne_label, ne_ip, ne_note] {
                s.set(String::new());
            }
        }
    };

    let networks = move || {
        let (p, g) = (plan(), gear());
        let list = p.list(&g);
        let none = p.networks.is_empty();
        let rows = p
            .networks
            .iter()
            .map(|n| {
                let id = n.id.clone();
                let used = list.iter().filter(|r| r.network == n.id).count();
                let vlan = n.vlan.map(|v| format!("VLAN {v}")).unwrap_or_default();
                view! {
                    <li><span class="grow">{n.name.clone()}<small class="mono">{n.cidr.clone()}</small></span>
                        <span class="muted">{format!("{used} {}", if used == 1 { tr("adresse") } else { tr("adresses") })}<small>{vlan}</small></span>
                        <button type="button" class="row-x" aria-label=tr("Retirer le r\u{e9}seau") title=tr("Retirer le r\u{e9}seau")
                            on:click=move |_| { let id = id.clone(); apply(&|p, _| { p.remove_network(&id); Ok(()) }); }>{crate::icons::close()}</button></li>
                }
            })
            .collect_view();
        view! {
            <ul class="ip-nets" data-testid="ip-networks">{rows}</ul>
            {none.then(|| view! { <p class="muted">{tr("Aucun r\u{e9}seau. Une adresse trouve son r\u{e9}seau d\u{e8}s que sa plage est d\u{e9}clar\u{e9}e.")}</p> })}
        }
    };

    // Rows are keyed on what they show: a field never stays on screen for another address.
    let rows = move || {
        crate::keep_focus::keep_focus();
        let (p, g) = (plan(), gear());
        // The rows named by an open finding carry its colour.
        let open: Vec<_> = p
            .check(&g)
            .into_iter()
            .filter(|f| f.accepted.is_none())
            .collect();
        sorted(p.list(&g))
            .into_iter()
            .map(|r| {
                let mark = open
                    .iter()
                    .filter(|f| f.rows.contains(&r.at))
                    .map(|f| f.severity)
                    .min()
                    .map(|s| if s == Severity::Error { "bad" } else { "warn" });
                (mark, p.network(&r.network).cloned(), r)
            })
            .collect::<Vec<_>>()
    };
    let row = move |(mark, net, r): (Option<&'static str>, Option<Network>, Row)| {
        let at = r.at.clone();
        let vlan = net
            .as_ref()
            .and_then(|n| n.vlan)
            .map(|v| v.to_string())
            .unwrap_or_default();
        let (key, remove) = match &r.at {
            RowRef::Entry(id) => {
                let (key, id) = (format!("e-{id}"), id.clone());
                (
                    key,
                    Some(
                        view! { <button type="button" class="row-x" aria-label=tr("Retirer l\u{2019}adresse") title=tr("Retirer l\u{2019}adresse")
                        on:click=move |_| { let id = id.clone(); apply(&|p, _| { p.remove_entry(&id); Ok(()) }); }>{crate::icons::close()}</button> },
                    ),
                )
            }
            RowRef::Item(id) => (format!("i-{id}"), None),
            RowRef::Port(id, port) => (format!("p-{id}-{port}"), None),
        };
        view! {
            <tr class=mark><td><input class="field mono" aria-label=format!("{} : {}", tr("Adresse IP"), r.name) data-testid=format!("ip-row-{key}") prop:value=r.ip.clone()
                    on:change=move |e| { let t = event_target_value(&e); let at = at.clone(); apply(&|p, g| p.set_ip(g, &at, &t)); } /></td>
                <td>{r.name}</td><td>{r.label}</td><td>{net.map(|n| n.name)}</td><td class="mono">{vlan}</td><td>{r.note}</td><td class="act">{remove}</td></tr>
        }
    };
    let device_opts = move || {
        gear()
            .items
            .into_iter()
            .map(|i| {
                let id = i.id.clone();
                view! { <option value=i.id selected=move || ne_device.get() == id>{i.name}</option> }
            })
            .collect_view()
    };
    let centre = view! {
        <div class="pane-head"><h2>{tr("Liste IP")}</h2>
            <crate::components::Help text=tr("L\u{2019}adresse d\u{2019}un appareil est celle de la page \u{c9}quipement : la changer ici la change l\u{e0}-bas. Une deuxi\u{e8}me interface, ou un appareil hors \u{e9}quipement, s\u{2019}ajoute sous la liste.") />
            <span class="grow"></span>
            {move || view! { <crate::components::ExportCsv ctl=ctl kind="ip" disabled=plan().list(&gear()).is_empty() testid="ip-export" /> }}
        </div>
        <crate::components::ExportNote ctl=ctl kind="ip" />
        <div class="table-page">
            <table class="table" data-testid="ip-list">
                <thead><tr><th>{tr("Adresse")}</th><th>{tr("Appareil")}</th><th>{tr("Interface")}</th><th>{tr("R\u{e9}seau")}</th><th>"VLAN"</th><th>{tr("Note")}</th><th></th></tr></thead>
                <tbody><For each=rows key=|r| format!("{r:?}") children=row /></tbody>
                <tfoot><tr class="entry" data-testid="ip-entry-form">
                    <td><input class="field mono" placeholder="10.0.1.5" aria-label=tr("Adresse IP") data-testid="ip-ne-ip"
                        prop:value=move || ne_ip.get() on:input=move |e| ne_ip.set(event_target_value(&e)) /></td>
                    <td><select class="field" aria-label=tr("Appareil") data-testid="ip-ne-device" on:change=move |e| ne_device.set(event_target_value(&e))>
                        <option value="" selected=move || ne_device.with(String::is_empty)>{tr("Hors \u{e9}quipement")}</option>{device_opts}</select></td>
                    <td><input class="field" placeholder=tr("Interface ou nom") aria-label=tr("Interface") data-testid="ip-ne-label"
                        prop:value=move || ne_label.get() on:input=move |e| ne_label.set(event_target_value(&e)) /></td>
                    <td></td><td></td>
                    <td><input class="field" placeholder=tr("Note") aria-label=tr("Note") data-testid="ip-ne-note"
                        prop:value=move || ne_note.get() on:input=move |e| ne_note.set(event_target_value(&e)) /></td>
                    <td class="act"><button type="button" class="btn primary" data-testid="ip-add-entry"
                        disabled=move || ne_ip.with(|t| t.trim().is_empty()) || (ne_device.with(String::is_empty) && ne_label.with(|t| t.trim().is_empty()))
                        on:click=add_entry>{tr("Ajouter")}</button></td>
                </tr></tfoot>
            </table>
        </div>
    };

    let findings = move || {
        crate::keep_focus::keep_focus();
        let (p, g) = (plan(), gear());
        let list = p.check(&g);
        let none = list.is_empty();
        let rows = list
            .into_iter()
            .map(|f| {
                let (class, sev) = match (&f.accepted, f.severity) {
                    (Some(_), _) => ("chip", tr("Accept\u{e9}")),
                    (None, Severity::Error) => ("chip bad", tr("Erreur")),
                    (None, Severity::Warning) => ("chip warn", tr("Avertissement")),
                };
                let (k, k2, k3) = (f.key.clone(), f.key.clone(), f.key.clone());
                let action = match f.accepted.clone() {
                    Some(r) => view! {
                        <span class="muted" data-testid="ip-accepted">{r}</span>
                        <button type="button" class="btn" on:click=move |_| { let k = k.clone(); apply(&|p, _| { p.withdraw(&k); Ok(()) }); }>{tr("Retirer l\u{2019}acceptation")}</button>
                    }.into_any(),
                    None => (move || if asking.with(|a| *a == k) {
                        let k = k2.clone();
                        view! {
                            <input class="field" placeholder=tr("Raison \u{e9}crite pour accepter") aria-label=tr("Raison") data-testid="ip-why"
                                prop:value=move || why.get() on:input=move |e| why.set(event_target_value(&e)) />
                            <button type="button" class="btn" data-testid="ip-accept-ok" disabled=move || why.with(|w| w.trim().is_empty())
                                on:click=move |_| { let j = why.get_untracked(); if apply(&|p, _| p.accept(&k, &j)) { asking.set(String::new()); why.set(String::new()); } }>{tr("Accepter")}</button>
                        }.into_any()
                    } else {
                        let k = k3.clone();
                        view! {
                            <button type="button" class="btn" data-testid="ip-accept"
                                on:click=move |_| { why.set(String::new()); asking.set(k.clone()); }>{tr("Accepter avec une raison\u{2026}")}</button>
                        }.into_any()
                    }).into_any(),
                };
                view! { <li><span class=class>{sev}</span><span>{f.message}</span>{action}</li> }
            })
            .collect_view();
        view! {
            <section>
                <h3>{tr("Constats")}</h3>
                <ul class="gear-list" data-testid="ip-findings">{rows}</ul>
                {none.then(|| view! { <p class="muted">{tr("Aucun conflit d\u{2019}adresse.")}</p> })}
            </section>
        }
    };

    let missing = move || {
        let (p, g) = (plan(), gear());
        p.missing(&g)
            .into_iter()
            .filter_map(|id| g.item(id))
            .map(|i| (i.id.clone(), i.name.clone()))
            .collect::<Vec<_>>()
    };
    let missing_title = move || {
        let n = missing().len();
        let what = if n == 1 {
            tr("appareil sans adresse")
        } else {
            tr("appareils sans adresse")
        };
        format!("{n} {what}")
    };
    let missing_row = move |(id, name): (String, String)| {
        let testid = format!("ip-set-{id}");
        view! {
            <label><span>{name}</span><input class="field mono" placeholder="10.0.1.5" data-testid=testid
                on:change=move |e| { let t = event_target_value(&e); let at = RowRef::Item(id.clone()); apply(&|p, g| p.set_ip(g, &at, &t)); } /></label>
        }
    };

    view! {
        <div class="concept-ws doc-ws" data-testid="section-iplist">
            <div class="cw-pane cw-left">
                <div class="pane-head"><h2>{tr("R\u{e9}seaux")}</h2></div>
                {networks}
                <div class="pane-head"><h2>{tr("Ajouter un r\u{e9}seau")}</h2></div>
                <div class="side-form" data-testid="ip-network-form">
                    <label class="wide">{tr("Nom")}<input class="field" placeholder=tr("Contr\u{f4}le, Dante, NDI\u{2026}") data-testid="ip-nn-name"
                        prop:value=move || nn_name.get() on:input=move |e| nn_name.set(event_target_value(&e)) /></label>
                    <label>{tr("Plage")}<input class="field mono" placeholder="10.0.1.0/24" data-testid="ip-nn-cidr"
                        prop:value=move || nn_cidr.get() on:input=move |e| nn_cidr.set(event_target_value(&e)) /></label>
                    <label>"VLAN"<input class="field" inputmode="numeric" data-testid="ip-nn-vlan"
                        prop:value=move || nn_vlan.get() on:input=move |e| nn_vlan.set(event_target_value(&e)) /></label>
                    <button type="button" class="btn wide" data-testid="ip-add-network" disabled=move || nn_cidr.with(|c| c.trim().is_empty())
                        on:click=add_network>{tr("Ajouter le r\u{e9}seau")}</button>
                </div>
                <crate::switch_ui::SwitchPanel ctl=ctl />
            </div>
            <div class="cw-pane">
                {centre}
                {move || err.get().or_else(|| ctl.ip_plan_error.get()).map(|e| view! { <p role="alert" class="blockers foot" data-testid="ip-error">{e}</p> })}
            </div>
            <div class="cw-pane cw-right split-side">
                {findings}
                <section>
                    <h3 data-testid="ip-missing">{missing_title}</h3>
                    <div class="ip-missing"><For each=missing key=|m| m.clone() children=missing_row /></div>
                </section>
            </div>
        </div>
    }
    .into_any()
}
