//! IP list page (Network): networks and VLANs, one list of every address, findings with a
//! written reason to accept them (AV OFFICE parity A38, slice D, ADR-0014). The model and every
//! rule are `cablepath-ipplan`; a device's main address is `Item::ip` of the equipment list, so
//! editing a row writes back there (two-way) and nothing is stored twice.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_gear::Gear;
use cablepath_ipplan::{Entry, IpPlan, RowRef, Severity, ip_list_csv, sorted};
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

#[component]
pub fn IpSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-iplist">
                <div class="page-head"><h2>{tr("Liste IP")}</h2></div>
                <p class="muted" data-testid="ip-no-project">{tr("Ouvrez un projet pour g\u{e9}rer ses adresses IP.")}</p>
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
        let (mut p, mut g) = (plan(), gear());
        let before = g.clone();
        if let Err(e) = f(&mut p, &mut g) {
            err.set(Some(e));
            return false;
        }
        err.set(None);
        let saved = serde_json::to_string(&p)
            .map_err(|e| e.to_string())
            .and_then(|pj| {
                if g != before {
                    serde_json::to_string(&g)
                        .map(|gj| (pj.clone(), Some(gj)))
                        .map_err(|e| e.to_string())
                } else {
                    Ok((pj, None))
                }
            });
        match saved {
            Ok((pj, gj)) => {
                if let Some(gj) = gj {
                    ctl.on_set_gear.run(Some(gj));
                }
                ctl.on_set_ip_plan.run(Some(pj));
                true
            }
            Err(e) => {
                err.set(Some(e));
                false
            }
        }
    };
    let nn_id = RwSignal::new(String::new());
    let nn_name = RwSignal::new(String::new());
    let nn_cidr = RwSignal::new(String::new());
    let nn_vlan = RwSignal::new(String::new());
    let ne_device = RwSignal::new(String::new());
    let ne_label = RwSignal::new(String::new());
    let ne_ip = RwSignal::new(String::new());
    let ne_note = RwSignal::new(String::new());
    let why = RwSignal::new(String::new());

    let add_network = move |_| {
        let (id, name, cidr) = (
            nn_id.get_untracked(),
            nn_name.get_untracked(),
            nn_cidr.get_untracked(),
        );
        let vt = nn_vlan.get_untracked();
        let vlan = if vt.trim().is_empty() {
            None
        } else if let Ok(v) = vt.trim().parse::<u16>() {
            Some(v)
        } else {
            err.set(Some(tr("Le VLAN doit \u{ea}tre un nombre.").into()));
            return;
        };
        if apply(&|p, _| p.add_network(&id, &name, &cidr, vlan)) {
            for s in [nn_id, nn_name, nn_cidr, nn_vlan] {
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

    let left = move || {
        let p = plan();
        let rows = p
            .networks
            .iter()
            .map(|n| {
                let id = n.id.clone();
                let vlan = n.vlan.map(|v| format!(" \u{b7} VLAN {v}")).unwrap_or_default();
                view! {
                    <li class="run-row">{format!("{} \u{b7} {}{vlan}", n.name, n.cidr)}
                        <button type="button" class="btn" aria-label=tr("Retirer le r\u{e9}seau")
                            on:click=move |_| { let id = id.clone(); apply(&|p, _| { p.remove_network(&id); Ok(()) }); }>{"\u{d7}"}</button></li>
                }
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{tr("R\u{e9}seaux")}</h2></div>
            <ul class="cw-list" data-testid="ip-networks">{rows}</ul>
            <div class="concept-rows" data-testid="ip-network-form">
                <input class="field" placeholder=tr("Identifiant") aria-label=tr("Identifiant") data-testid="ip-nn-id"
                    prop:value=move || nn_id.get() on:input=move |e| nn_id.set(event_target_value(&e)) />
                <input class="field" placeholder=tr("Nom") aria-label=tr("Nom") data-testid="ip-nn-name"
                    prop:value=move || nn_name.get() on:input=move |e| nn_name.set(event_target_value(&e)) />
                <input class="field" placeholder="10.0.1.0/24" aria-label="CIDR" data-testid="ip-nn-cidr"
                    prop:value=move || nn_cidr.get() on:input=move |e| nn_cidr.set(event_target_value(&e)) />
                <input class="field" inputmode="numeric" placeholder="VLAN" aria-label="VLAN" data-testid="ip-nn-vlan"
                    prop:value=move || nn_vlan.get() on:input=move |e| nn_vlan.set(event_target_value(&e)) />
                <button type="button" class="btn" data-testid="ip-add-network" on:click=add_network>{tr("Ajouter le r\u{e9}seau")}</button>
            </div>
        }
    };

    let centre = move || {
        let (p, g) = (plan(), gear());
        let rows = sorted(p.list(&g))
            .into_iter()
            .map(|r| {
                let at = r.at.clone();
                let net = p.network(&r.network).map(|n| n.name.clone()).unwrap_or_default();
                let is_entry = matches!(r.at, RowRef::Entry(_));
                let remove = match (&r.at, is_entry) {
                    (RowRef::Entry(id), true) => {
                        let id = id.clone();
                        Some(view! { <button type="button" class="btn" aria-label=tr("Retirer l\u{2019}adresse")
                            on:click=move |_| { let id = id.clone(); apply(&|p, _| { p.remove_entry(&id); Ok(()) }); }>{"\u{d7}"}</button> })
                    }
                    _ => None,
                };
                view! {
                    <tr><td><input class="field mono" aria-label=tr("Adresse IP") prop:value=r.ip.clone()
                            on:change=move |e| { let t = event_target_value(&e); let at = at.clone(); apply(&|p, g| p.set_ip(g, &at, &t)); } /></td>
                        <td>{r.name.clone()}</td><td>{r.label.clone()}</td><td>{net}</td><td>{r.note.clone()}</td><td>{remove}</td></tr>
                }
            })
            .collect_view();
        let missing = p.missing(&g).len();
        view! {
            <div class="pane-head"><h2>{tr("Liste IP")}</h2></div>
            <table class="grid" data-testid="ip-list">
                <thead><tr><th>{tr("Adresse")}</th><th>{tr("Appareil")}</th><th>{tr("Interface")}</th><th>{tr("R\u{e9}seau")}</th><th>{tr("Note")}</th><th></th></tr></thead>
                <tbody>{rows}</tbody>
            </table>
            <p class="muted small" data-testid="ip-missing">{format!("{} {}", missing, tr("appareils sans adresse"))}</p>
        }
    };

    let right = move || {
        let (p, g) = (plan(), gear());
        let device_opts = g
            .items
            .iter()
            .map(|i| view! { <option value=i.id.clone()>{i.name.clone()}</option> })
            .collect_view();
        let findings = p
            .check(&g)
            .into_iter()
            .map(|f| {
                let sev = match f.severity {
                    Severity::Error => tr("Erreur"),
                    Severity::Warning => tr("Avertissement"),
                };
                let key = f.key.clone();
                let action = match &f.accepted {
                    Some(r) => {
                        let k = f.key.clone();
                        view! {
                            <span class="muted small" data-testid="ip-accepted">{format!("{} : {r}", tr("Accept\u{e9}"))}</span>
                            <button type="button" class="btn" on:click=move |_| { let k = k.clone(); apply(&|p, _| { p.withdraw(&k); Ok(()) }); }>{tr("Retirer l\u{2019}acceptation")}</button>
                        }.into_any()
                    }
                    None => view! {
                        <button type="button" class="btn" data-testid="ip-accept"
                            on:click=move |_| { let (k, j) = (key.clone(), why.get_untracked()); apply(&|p, _| p.accept(&k, &j)); }>{tr("Accepter")}</button>
                    }.into_any(),
                };
                view! { <li>{format!("{sev} \u{b7} {}", f.message)}{action}</li> }
            })
            .collect_view();
        let csv = ip_list_csv(&p, &sorted(p.list(&g)));
        view! {
            <div class="pane-head"><h2>{tr("Constats")}</h2></div>
            <input class="field" placeholder=tr("Raison \u{e9}crite pour accepter") aria-label=tr("Raison") data-testid="ip-why"
                prop:value=move || why.get() on:input=move |e| why.set(event_target_value(&e)) />
            <ul class="cw-list" data-testid="ip-findings">{findings}</ul>
            <div class="pane-head"><h2>{tr("Adresse suppl\u{e9}mentaire")}</h2></div>
            <div class="concept-rows" data-testid="ip-entry-form">
                <select class="field" aria-label=tr("Appareil") data-testid="ip-ne-device" on:change=move |e| ne_device.set(event_target_value(&e))>
                    <option value="">{tr("Hors \u{e9}quipement")}</option>{device_opts}</select>
                <input class="field" placeholder=tr("Interface ou nom") aria-label=tr("Interface") data-testid="ip-ne-label"
                    prop:value=move || ne_label.get() on:input=move |e| ne_label.set(event_target_value(&e)) />
                <input class="field mono" placeholder="10.0.1.5" aria-label=tr("Adresse IP") data-testid="ip-ne-ip"
                    prop:value=move || ne_ip.get() on:input=move |e| ne_ip.set(event_target_value(&e)) />
                <input class="field" placeholder=tr("Note") aria-label=tr("Note") data-testid="ip-ne-note"
                    prop:value=move || ne_note.get() on:input=move |e| ne_note.set(event_target_value(&e)) />
                <button type="button" class="btn" data-testid="ip-add-entry" on:click=add_entry>{tr("Ajouter l\u{2019}adresse")}</button>
            </div>
            <textarea class="field mono" readonly rows="6" data-testid="ip-csv" aria-label="CSV">{csv}</textarea>
        }
    };

    view! {
        <div class="concept-ws ip-ws" data-testid="section-iplist">
            <div class="cw-pane cw-left">{left}</div>
            <div class="cw-pane">{centre}
                {move || err.get().map(|e| view! { <p role="alert" class="blockers" data-testid="ip-error">{e}</p> })}
                {move || ctl.ip_plan_error.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
            </div>
            <div class="cw-pane cw-right">{right}</div>
        </div>
    }
    .into_any()
}
