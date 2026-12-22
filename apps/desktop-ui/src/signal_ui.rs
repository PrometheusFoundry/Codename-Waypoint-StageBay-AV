//! System design page: the links between devices as one table, with the devices
//! and the length limit of each signal type beside it. The limits are typed by the operator (manufacturer sheet);
//! nothing is built in. The core checks them and reports in Validation.

use crate::i18n::tr;
use crate::icons;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{SignalDeviceDto, SignalFlowDto, SignalLimitDto, SignalLinkDto};
use cablepath_signalflow::parse_metres_um;
use leptos::prelude::*;

#[component]
pub fn SignalFlow(ctl: ProjectCtl) -> impl IntoView {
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
                    <tr data-testid="sf-device">
                        <td class="mono">{d.id.clone()}</td><td>{d.name}</td>
                        <td class="act"><button type="button" class="row-x" aria-label=format!("{} {id}", tr("Supprimer l'appareil"))
                            disabled=move || ctl.busy.get()
                            on:click=move |_| {
                                let mut f = flow();
                                f.devices.retain(|x| x.id != id);
                                save(f);
                            }>{icons::close()}</button></td>
                    </tr>
                }
            })
            .collect_view()
    };
    let link_rows = move || {
        let f = flow();
        // The device's name; its id when the name is unknown.
        let names: Vec<(String, String)> = f
            .devices
            .iter()
            .map(|d| (d.id.clone(), d.name.clone()))
            .collect();
        let name_of = |id: &str| {
            names
                .iter()
                .find(|(i, _)| i == id)
                .map_or_else(|| id.to_string(), |(_, n)| n.clone())
        };
        f.links
            .into_iter()
            .map(|l| {
                let c = l.cable_id.clone();
                view! {
                    <tr data-testid="sf-link">
                        <td class="mono">{l.cable_id.clone()}</td>
                        <td>{name_of(&l.from)}</td><td>{name_of(&l.to)}</td><td>{l.signal.clone()}</td>
                        <td class="act"><button type="button" class="row-x" aria-label=format!("{} {c}", tr("Supprimer la liaison"))
                            disabled=move || ctl.busy.get()
                            on:click=move |_| {
                                let mut f = flow();
                                f.links.retain(|x| x.cable_id != c);
                                save(f);
                            }>{icons::close()}</button></td>
                    </tr>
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
                    <tr data-testid="sf-limit">
                        <td>{l.signal.clone()}</td><td class="mono">{format!("{m} m")}</td>
                        <td class="act"><button type="button" class="row-x" aria-label=format!("{} {s}", tr("Supprimer la limite"))
                            disabled=move || ctl.busy.get()
                            on:click=move |_| {
                                let mut f = flow();
                                f.limits.retain(|x| x.signal != s);
                                save(f);
                            }>{icons::close()}</button></td>
                    </tr>
                }
            })
            .collect_view()
    };
    view! {
        <div class="split" data-testid="signal-flow-card">
            <section class="split-main" aria-label=tr("Liaisons")>
                <table class="table">
                    <thead><tr><th>{tr("C\u{e2}ble")}</th><th>{tr("De")}</th><th>{tr("\u{c0}")}</th><th>{tr("Signal")}</th><th></th></tr></thead>
                    <tbody>{link_rows}</tbody>
                    <tfoot><tr class="entry">
                        <td><select class="field" data-testid="sf-link-cable" aria-label=tr("C\u{e2}ble")
                            on:change=move |ev| l_cable.set(event_target_value(&ev))>
                            <option value="">{tr("C\u{e2}ble\u{2026}")}</option>{cable_options}
                        </select></td>
                        <td><select class="field" data-testid="sf-link-from" aria-label=tr("Appareil source")
                            on:change=move |ev| l_from.set(event_target_value(&ev))>
                            <option value="">{tr("De\u{2026}")}</option>{device_options}
                        </select></td>
                        <td><select class="field" data-testid="sf-link-to" aria-label=tr("Appareil destination")
                            on:change=move |ev| l_to.set(event_target_value(&ev))>
                            <option value="">{tr("\u{c0}\u{2026}")}</option>{device_options}
                        </select></td>
                        <td><input class="field" type="text" data-testid="sf-link-signal" aria-label=tr("Type de signal") placeholder=tr("Signal")
                            prop:value=move || l_signal.get() on:input=move |ev| l_signal.set(event_target_value(&ev)) /></td>
                        <td class="act"><button type="button" class="btn" data-testid="sf-link-add" disabled=move || ctl.busy.get() on:click=add_link>{tr("Ajouter")}</button></td>
                    </tr></tfoot>
                </table>
                {move || form_error.get().or_else(|| ctl.signal_error.get()).map(|e| view! { <p role="alert" class="blockers" data-testid="sf-error">{e}</p> })}
                {move || flow().devices.is_empty().then(|| view! { <p class="muted" data-testid="sf-empty">{tr("Ajoutez d'abord les appareils, \u{e0} droite, puis reliez-les par un c\u{e2}ble du takeoff.")}</p> })}
            </section>
            <aside class="split-side">
                <section>
                    <h3>{tr("Appareils")}</h3>
                    <table class="table">
                        <tbody>{device_rows}</tbody>
                        <tfoot><tr class="entry">
                            <td><input class="field" type="text" data-testid="sf-dev-id" aria-label=tr("Identifiant de l'appareil") placeholder=tr("Identifiant")
                                prop:value=move || dev_id.get() on:input=move |ev| dev_id.set(event_target_value(&ev)) /></td>
                            <td><input class="field" type="text" data-testid="sf-dev-name" aria-label=tr("Nom de l'appareil") placeholder=tr("Nom")
                                prop:value=move || dev_name.get() on:input=move |ev| dev_name.set(event_target_value(&ev)) /></td>
                            <td class="act"><button type="button" class="btn" data-testid="sf-dev-add" disabled=move || ctl.busy.get() on:click=add_device>{tr("Ajouter")}</button></td>
                        </tr></tfoot>
                    </table>
                </section>
                <section>
                    <h3>{tr("Limites de longueur")}</h3>
                    <table class="table">
                        <tbody>{limit_rows}</tbody>
                        <tfoot><tr class="entry">
                            <td><input class="field" type="text" data-testid="sf-lim-signal" aria-label=tr("Signal") placeholder=tr("Signal")
                                prop:value=move || lim_signal.get() on:input=move |ev| lim_signal.set(event_target_value(&ev)) /></td>
                            <td><input class="field mono" type="text" inputmode="decimal" data-testid="sf-lim-m" aria-label=tr("Limite en m\u{e8}tres") placeholder=tr("Limite (m)")
                                prop:value=move || lim_m.get() on:input=move |ev| lim_m.set(event_target_value(&ev)) /></td>
                            <td class="act"><button type="button" class="btn" data-testid="sf-lim-add" disabled=move || ctl.busy.get() on:click=add_limit>{tr("Ajouter")}</button></td>
                        </tr></tfoot>
                    </table>
                    <p class="muted small">{tr("Les limites viennent de la fiche du fabricant : aucune n'est int\u{e9}gr\u{e9}e. Les d\u{e9}passements apparaissent dans Validation.")}</p>
                </section>
            </aside>
        </div>
    }
}
