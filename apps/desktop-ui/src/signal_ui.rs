//! Settings card "Flux de signal": devices, links and the length limit of each
//! signal type. The limits are typed by the operator (manufacturer sheet);
//! nothing is built in. The core checks them and reports in Validation.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{SignalDeviceDto, SignalFlowDto, SignalLimitDto, SignalLinkDto};
use cablepath_signalflow::parse_metres_um;
use leptos::prelude::*;

#[component]
pub fn SignalFlowCard(ctl: ProjectCtl) -> impl IntoView {
    let dev_id = RwSignal::new(String::new());
    let dev_name = RwSignal::new(String::new());
    let l_cable = RwSignal::new(String::new());
    let l_from = RwSignal::new(String::new());
    let l_to = RwSignal::new(String::new());
    let l_signal = RwSignal::new(String::new());
    let lim_signal = RwSignal::new(String::new());
    let lim_m = RwSignal::new(String::new());
    let form_error: RwSignal<Option<String>> = RwSignal::new(None);
    let save = move |f: SignalFlowDto| {
        form_error.set(None);
        ctl.on_set_signal_flow.run(f);
    };
    let flow = move || ctl.signal_flow.get();
    let add_device = move |_| {
        let (id, name) = (
            dev_id.get_untracked().trim().to_string(),
            dev_name.get_untracked().trim().to_string(),
        );
        let mut f = flow();
        if id.is_empty() || f.devices.iter().any(|d| d.id == id) {
            form_error.set(Some(
                tr("Identifiant d'appareil vide ou d\u{e9}j\u{e0} utilis\u{e9}.").into(),
            ));
            return;
        }
        let name = if name.is_empty() { id.clone() } else { name };
        f.devices.push(SignalDeviceDto { id, name });
        dev_id.set(String::new());
        dev_name.set(String::new());
        save(f);
    };
    let add_link = move |_| {
        let (c, a, b, s) = (
            l_cable.get_untracked().trim().to_string(),
            l_from.get_untracked(),
            l_to.get_untracked(),
            l_signal.get_untracked().trim().to_string(),
        );
        let mut f = flow();
        if c.is_empty() || a.is_empty() || b.is_empty() || s.is_empty() {
            form_error.set(Some(
                tr("C\u{e2}ble, deux appareils et un signal sont requis.").into(),
            ));
            return;
        }
        if f.links.iter().any(|l| l.cable_id == c) {
            form_error.set(Some(
                tr("Ce c\u{e2}ble a d\u{e9}j\u{e0} une liaison.").into(),
            ));
            return;
        }
        f.links.push(SignalLinkDto {
            cable_id: c,
            from: a,
            to: b,
            signal: s,
        });
        l_cable.set(String::new());
        save(f);
    };
    let add_limit = move |_| {
        let s = lim_signal.get_untracked().trim().to_string();
        let Some(max_um) = parse_metres_um(&lim_m.get_untracked()) else {
            form_error.set(Some(
                tr("Limite invalide : saisissez des m\u{e8}tres, par exemple 15 ou 15,5.").into(),
            ));
            return;
        };
        if s.is_empty() {
            form_error.set(Some(tr("Nom du signal requis.").into()));
            return;
        }
        let mut f = flow();
        f.limits.retain(|l| l.signal != s);
        f.limits.push(SignalLimitDto { signal: s, max_um });
        lim_signal.set(String::new());
        lim_m.set(String::new());
        save(f);
    };
    // Every cable is in exactly one status group; skip those already linked.
    let cable_options = move || {
        let linked: Vec<String> = flow().links.into_iter().map(|l| l.cable_id).collect();
        ctl.takeoff
            .groups
            .get()
            .into_iter()
            .filter(|g| g.by == "status")
            .flat_map(|g| g.route_ids)
            .filter(|id| !linked.contains(id))
            .map(|id| {
                let v = id.clone();
                view! { <option value=v>{id}</option> }
            })
            .collect_view()
    };
    let device_options = move || {
        flow()
            .devices
            .into_iter()
            .map(|d| view! { <option value=d.id.clone()>{d.name}</option> })
            .collect_view()
    };
    let device_rows = move || {
        flow()
            .devices
            .into_iter()
            .map(|d| {
                let id = d.id.clone();
                view! {
                    <li class="sf-row" data-testid="sf-device">
                        <span class="mono">{d.id.clone()}</span><span>{d.name}</span>
                        <button type="button" class="btn" aria-label=format!("{} {id}", tr("Supprimer l'appareil"))
                            disabled=move || ctl.busy.get()
                            on:click=move |_| {
                                let mut f = flow();
                                f.devices.retain(|x| x.id != id);
                                save(f);
                            }>{tr("Supprimer")}</button>
                    </li>
                }
            })
            .collect_view()
    };
    let link_rows = move || {
        flow()
            .links
            .into_iter()
            .map(|l| {
                let c = l.cable_id.clone();
                view! {
                    <li class="sf-row" data-testid="sf-link">
                        <span class="mono">{l.cable_id.clone()}</span>
                        <span>{format!("{} \u{2192} {} \u{b7} {}", l.from, l.to, l.signal)}</span>
                        <button type="button" class="btn" aria-label=format!("{} {c}", tr("Supprimer la liaison"))
                            disabled=move || ctl.busy.get()
                            on:click=move |_| {
                                let mut f = flow();
                                f.links.retain(|x| x.cable_id != c);
                                save(f);
                            }>{tr("Supprimer")}</button>
                    </li>
                }
            })
            .collect_view()
    };
    let limit_rows = move || {
        flow()
            .limits
            .into_iter()
            .map(|l| {
                let s = l.signal.clone();
                // Display only: whole micrometres shown as metres with 6 decimals trimmed.
                let m = format!("{}.{:06}", l.max_um / 1_000_000, l.max_um % 1_000_000);
                let m = m.trim_end_matches('0').trim_end_matches('.').to_string();
                view! {
                    <li class="sf-row" data-testid="sf-limit">
                        <span class="mono">{l.signal.clone()}</span><span class="mono">{format!("{m} m")}</span>
                        <button type="button" class="btn" aria-label=format!("{} {s}", tr("Supprimer la limite"))
                            disabled=move || ctl.busy.get()
                            on:click=move |_| {
                                let mut f = flow();
                                f.limits.retain(|x| x.signal != s);
                                save(f);
                            }>{tr("Supprimer")}</button>
                    </li>
                }
            })
            .collect_view()
    };
    view! {
        <section class="card" aria-label=tr("Flux de signal") data-testid="signal-flow-card">
            <h2>{tr("Flux de signal")}</h2>
            <p class="muted small">{tr("Appareils, liaisons et limite de longueur par signal. Les limites viennent de la fiche du fabricant : aucune n'est int\u{e9}gr\u{e9}e. Les d\u{e9}passements apparaissent dans Validation.")}</p>
            <h3 class="pane-title">{tr("Appareils")}</h3>
            <ul class="sf-list">{device_rows}</ul>
            <div class="rd-row">
                <input class="field compact" type="text" data-testid="sf-dev-id" aria-label=tr("Identifiant de l'appareil") placeholder=tr("Identifiant")
                    prop:value=move || dev_id.get() on:input=move |ev| dev_id.set(event_target_value(&ev)) />
                <input class="field compact" type="text" data-testid="sf-dev-name" aria-label=tr("Nom de l'appareil") placeholder=tr("Nom")
                    prop:value=move || dev_name.get() on:input=move |ev| dev_name.set(event_target_value(&ev)) />
                <button type="button" class="btn" data-testid="sf-dev-add" disabled=move || ctl.busy.get() on:click=add_device>{tr("Ajouter")}</button>
            </div>
            <h3 class="pane-title">{tr("Liaisons")}</h3>
            <ul class="sf-list">{link_rows}</ul>
            <div class="rd-row">
                <select class="field compact" data-testid="sf-link-cable" aria-label=tr("C\u{e2}ble")
                    on:change=move |ev| l_cable.set(event_target_value(&ev))>
                    <option value="">{tr("C\u{e2}ble\u{2026}")}</option>{cable_options}
                </select>
                <select class="field compact" data-testid="sf-link-from" aria-label=tr("Appareil source")
                    on:change=move |ev| l_from.set(event_target_value(&ev))>
                    <option value="">{tr("De\u{2026}")}</option>{device_options}
                </select>
                <select class="field compact" data-testid="sf-link-to" aria-label=tr("Appareil destination")
                    on:change=move |ev| l_to.set(event_target_value(&ev))>
                    <option value="">{tr("\u{c0}\u{2026}")}</option>{device_options}
                </select>
                <input class="field compact" type="text" data-testid="sf-link-signal" aria-label=tr("Type de signal") placeholder=tr("Signal")
                    prop:value=move || l_signal.get() on:input=move |ev| l_signal.set(event_target_value(&ev)) />
                <button type="button" class="btn" data-testid="sf-link-add" disabled=move || ctl.busy.get() on:click=add_link>{tr("Ajouter")}</button>
            </div>
            <h3 class="pane-title">{tr("Limites de longueur")}</h3>
            <ul class="sf-list">{limit_rows}</ul>
            <div class="rd-row">
                <input class="field compact" type="text" data-testid="sf-lim-signal" aria-label=tr("Signal") placeholder=tr("Signal")
                    prop:value=move || lim_signal.get() on:input=move |ev| lim_signal.set(event_target_value(&ev)) />
                <input class="field compact mono" type="text" inputmode="decimal" data-testid="sf-lim-m" aria-label=tr("Limite en m\u{e8}tres") placeholder=tr("Limite (m)")
                    prop:value=move || lim_m.get() on:input=move |ev| lim_m.set(event_target_value(&ev)) />
                <button type="button" class="btn" data-testid="sf-lim-add" disabled=move || ctl.busy.get() on:click=add_limit>{tr("Enregistrer")}</button>
            </div>
            {move || form_error.get().or_else(|| ctl.signal_error.get()).map(|e| view! { <p role="alert" class="blockers" data-testid="sf-error">{e}</p> })}
        </section>
    }
}
