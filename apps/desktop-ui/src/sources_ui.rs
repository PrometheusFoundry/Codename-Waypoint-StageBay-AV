//! Network sources (ADR-0019): the NDI senders that announce themselves. The
//! listener is OFF until switched on here. Announced is not connected, and the
//! page never says it is.

use crate::i18n::tr;
use crate::i18n_msg::tr_msg;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{MonitorDto, NdiPreviewDto, NdiSourceDto, NdiStatusDto};
use cablepath_signalnet::{
    Destination, DestinationKind, Finding, NdiSource, RouteBook, check_routes,
};
use leptos::prelude::*;

/// "3 s ago" style age of an announcement.
pub fn seen_text(seconds: u64) -> String {
    format!("{} {seconds} s", tr("il y a"))
}

/// `address:port`, or the host name when no address was announced.
pub fn address_text(s: &NdiSourceDto) -> String {
    match s.addresses.first() {
        Some(a) => format!("{a}:{}", s.port),
        None => format!("{}:{}", s.host, s.port),
    }
}

/// `16:9` style ratio of a picture size.
pub fn ratio_text(width: u32, height: u32) -> String {
    let (mut a, mut b) = (width, height);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    if a == 0 {
        return String::new();
    }
    format!("{}:{}", width / a, height / a)
}

/// Size, ratio, rate and transparency of the picture being previewed.
pub fn picture_text(p: &NdiPreviewDto) -> String {
    let mut out = format!(
        "{} \u{d7} {} ({})",
        p.width,
        p.height,
        ratio_text(p.width, p.height)
    );
    if p.rate_den > 0 {
        let rate = f64::from(p.rate_num) / f64::from(p.rate_den);
        out.push_str(&format!(" \u{b7} {rate:.2} {}", tr("images/s")));
    }
    if p.alpha {
        out.push_str(&format!(" \u{b7} {}", tr("avec transparence")));
    }
    out
}

/// `48.0 kHz` and the channel count of the sound being metered.
pub fn sound_text(p: &NdiPreviewDto) -> String {
    format!(
        "{:.1} kHz \u{b7} {} {}",
        f64::from(p.sample_rate) / 1000.0,
        p.channels,
        tr("canaux")
    )
}

/// One meter per channel, -60 to 0 dBFS.
#[component]
pub fn SoundMeters(preview: NdiPreviewDto) -> impl IntoView {
    (preview.sample_rate > 0).then(|| {
        view! {
            <div data-testid="ndi-sound">
                <p data-testid="ndi-sound-facts">{sound_text(&preview)}</p>
                {preview.levels_dbfs.iter().enumerate().map(|(i, db)| view! {
                    <p class="ndi-meter" data-testid="ndi-meter">
                        <span>{format!("{} {}", tr("Canal"), i + 1)}</span>
                        <meter min="-60" max="0" low="-18" high="-6" optimum="-30" value=format!("{db:.1}")></meter>
                        <span>{format!("{db:.0} dBFS")}</span>
                    </p>
                }).collect_view()}
            </div>
        }
    })
}

/// The sound map in force for a source (saved one, else straight through) and
/// the level each output would read. `None` until sound arrives.
pub fn mapped_levels(
    book: &RouteBook,
    p: &NdiPreviewDto,
) -> Option<(cablepath_signalnet::AudioMap, Vec<f32>)> {
    if p.source.is_empty() || p.sample_rate == 0 || p.channels == 0 {
        return None;
    }
    let map = book
        .audio_of(&p.source)
        .cloned()
        .unwrap_or_else(|| cablepath_signalnet::AudioMap::straight(p.channels.min(16)));
    let levels = map.output_levels(&p.levels_dbfs);
    Some((map, levels))
}

/// Outputs of the sound map: source channel, gain and mute, each with its meter.
/// Changes are saved with the routes; nothing here plays or changes a sample.
#[component]
pub fn SoundMap(
    preview: RwSignal<NdiPreviewDto>,
    routes: RwSignal<Option<String>>,
    save: Callback<Option<String>>,
) -> impl IntoView {
    view! {
        {move || {
            let p = preview.get();
            let book = routes.with(|j| j.as_deref().and_then(|j| RouteBook::parse(j).ok()).unwrap_or_default());
            let (map, levels) = mapped_levels(&book, &p)?;
            let source = p.source.clone();
            let channels = p.channels;
            let findings = map.check(channels);
            let edit = std::rc::Rc::new(move |i: usize, f: Box<dyn Fn(&mut cablepath_signalnet::OutputChannel)>| {
                let mut b = routes.with_untracked(|j| j.as_deref().and_then(|j| RouteBook::parse(j).ok()).unwrap_or_default());
                let mut m = b.audio_of(&source).cloned().unwrap_or_else(|| cablepath_signalnet::AudioMap::straight(channels.min(16)));
                if let Some(o) = m.outputs.get_mut(i) { f(o); }
                b.set_audio(&source, Some(m));
                save.run(Some(b.to_json()));
            });
            Some(view! {
                <div data-testid="ndi-soundmap">
                    <h4>{tr("Carte des canaux de sortie")}</h4>
                    {map.outputs.iter().enumerate().map(|(i, o)| {
                        let db = levels[i];
                        let (e1, e2, e3) = (edit.clone(), edit.clone(), edit.clone());
                        view! {
                            <p class="ndi-meter" data-testid="ndi-map-row">
                                <span>{o.name.clone()}</span>
                                <label>{tr("Canal source")}" "
                                    <input class="field" type="number" min="1" data-testid="ndi-map-source"
                                        prop:value=o.source.map(|c| c.to_string()).unwrap_or_default()
                                        on:change=move |ev| {
                                            let v = event_target_value(&ev).trim().parse::<u32>().ok();
                                            e1(i, Box::new(move |o| o.source = v));
                                        } />
                                </label>
                                <label>{tr("Gain (dB)")}" "
                                    <input class="field" type="number" step="0.5" min="-60" max="12" data-testid="ndi-map-gain"
                                        prop:value=format!("{}", o.gain_db)
                                        on:change=move |ev| {
                                            let v = event_target_value(&ev).trim().parse::<f32>().unwrap_or(0.0);
                                            e2(i, Box::new(move |o| o.gain_db = v));
                                        } />
                                </label>
                                <label>
                                    <input type="checkbox" data-testid="ndi-map-mute" prop:checked=o.mute
                                        on:change=move |ev| {
                                            let v = event_target_checked(&ev);
                                            e3(i, Box::new(move |o| o.mute = v));
                                        } />
                                    " "{tr("Muet")}
                                </label>
                                <meter min="-60" max="0" low="-18" high="-6" optimum="-30" value=format!("{db:.1}")></meter>
                                <span>{format!("{db:.0} dBFS")}</span>
                            </p>
                        }
                    }).collect_view()}
                    <ul data-testid="ndi-map-findings">
                        {findings.iter().map(|f| view! { <li>{map_finding_text(f)}</li> }).collect_view()}
                    </ul>
                    <p class="muted">{tr("Les niveaux montrent ce que donnerait ce r\u{e9}glage ; aucun son n\u{2019}est jou\u{e9} ni modifi\u{e9}.")}</p>
                </div>
            })
        }}
    }
}

/// French text for one sound map problem.
pub fn map_finding_text(f: &cablepath_signalnet::audiomap::Finding) -> String {
    use cablepath_signalnet::audiomap::Finding as F;
    match f {
        F::SourceChannelMissing { output, channel } => {
            format!("{output} : la source n\u{2019}a pas de canal {channel}")
        }
        F::SourceChannelZero { output } => format!("{output} : les canaux commencent \u{e0} 1"),
        F::GainOutOfRange { output, gain_db } => {
            format!("{output} : gain {gain_db} dB hors de -60 \u{e0} +12 dB")
        }
        F::DuplicateOutputName { name } => format!("deux sorties se nomment {name}"),
        F::EmptyOutputName => "une sortie n\u{2019}a pas de nom".to_owned(),
    }
}

/// The picture of the source being previewed, or why there is none.
#[component]
pub fn PreviewPanel(preview: RwSignal<NdiPreviewDto>, stop: Callback<()>) -> impl IntoView {
    view! {
        {move || {
            let p = preview.get();
            if p.source.is_empty() {
                return None;
            }
            Some(view! {
                <div data-testid="ndi-preview">
                    <h3>{p.source.clone()}</h3>
                    {match (&p.error, p.png_base64.is_empty()) {
                        (Some(e), _) => view! { <p role="alert" class="blockers foot" data-testid="ndi-preview-error">{tr_msg(e)}</p> }.into_any(),
                        (None, true) => view! { <p class="muted">{tr("En attente de la premi\u{e8}re image\u{2026}")}</p> }.into_any(),
                        (None, false) => view! {
                            <img data-testid="ndi-preview-picture" class="ndi-picture" alt=p.source.clone()
                                src=format!("data:image/png;base64,{}", p.png_base64) />
                            <p data-testid="ndi-preview-facts">{picture_text(&p)}</p>
                        }.into_any(),
                    }}
                    <SoundMeters preview=p.clone() />
                    <p class="muted">{tr("Aper\u{e7}u r\u{e9}duit, environ 5 images par seconde. Le son est mesur\u{e9}, pas jou\u{e9} (r\u{e9}f\u{e9}rence SMPTE).")}</p>
                    <button type="button" class="btn" data-testid="ndi-preview-stop" on:click=move |_| stop.run(())>
                        {tr("Arr\u{ea}ter l\u{2019}aper\u{e7}u")}
                    </button>
                </div>
            })
        }}
    }
}

/// Destinations of the project: its LED walls and screens, by name.
pub fn destinations_of(led_json: Option<&str>) -> Vec<Destination> {
    let mut out: Vec<Destination> = Vec::new();
    for s in crate::liveops_ui::screens_of(led_json) {
        if !out.iter().any(|d| d.id == s.name) {
            out.push(Destination {
                id: s.name.clone(),
                name: s.name,
                kind: DestinationKind::Screen,
            });
        }
    }
    out
}

/// What is wrong with each destination, given what the network announced.
/// With the listener off, nothing is known, so no source is called missing.
/// The announced sources as the core wants them.
pub fn sources_of(status: &NdiStatusDto) -> Vec<NdiSource> {
    status
        .sources
        .iter()
        .map(|s| NdiSource {
            name: s.name.clone(),
            host: s.host.clone(),
            port: s.port,
            addresses: Vec::new(),
            txt: Default::default(),
        })
        .collect()
}

pub fn route_findings(
    destinations: &[Destination],
    book: &RouteBook,
    status: &NdiStatusDto,
) -> Vec<Finding> {
    let seen = sources_of(status);
    let mut all = check_routes(destinations, &book.routes, &seen);
    if !status.on {
        all.retain(|f| !matches!(f, Finding::SourceNotSeen { .. }));
    }
    all
}

fn finding_text(f: &Finding) -> String {
    match f {
        Finding::UnknownDestination { destination } => {
            format!("{destination} : {}", tr("\u{e9}cran absent du projet"))
        }
        Finding::SourceNotSeen {
            source,
            destination,
        } => format!(
            "{destination} : {source} {}",
            tr("n\u{2019}est pas annonc\u{e9}e")
        ),
        Finding::DestinationHasTwoSources { destination, .. } => {
            format!("{destination} : {}", tr("deux sources"))
        }
        Finding::DestinationUnrouted { destination } => {
            format!("{destination} : {}", tr("aucune source"))
        }
        Finding::DuplicateSourceName { source } => {
            format!("{source} : {}", tr("nom annonc\u{e9} deux fois"))
        }
    }
}

/// French text of what the output pre-flight says about one screen.
pub fn output_text(state: &cablepath_signalnet::OutputState) -> String {
    use cablepath_signalnet::OutputState as O;
    match state {
        O::Ready { monitor, .. } => format!("{} {monitor}", tr("pr\u{ea}t pour")),
        O::NoRoute => tr("pas de source").to_owned(),
        O::NotAScreen => String::new(),
        O::SourceNotSeen { .. } => tr("source non vue sur le r\u{e9}seau").to_owned(),
        O::NoMonitor => tr("choisir un moniteur").to_owned(),
        O::MonitorMissing { monitor } => format!("{monitor} : {}", tr("moniteur absent")),
        O::MonitorTaken { monitor, other } => {
            format!(
                "{monitor} : {} {other}",
                tr("d\u{e9}j\u{e0} utilis\u{e9} par")
            )
        }
    }
}

/// The computer's monitors as the pre-flight wants them.
pub fn core_monitors(list: &[MonitorDto]) -> Vec<cablepath_signalnet::Monitor> {
    list.iter()
        .map(|m| cablepath_signalnet::Monitor {
            id: m.id.clone(),
            name: m.id.clone(),
            width: m.width,
            height: m.height,
        })
        .collect()
}

/// One row per screen with the source it should show, then the warnings.
#[component]
pub fn RouteList(
    status: RwSignal<NdiStatusDto>,
    led: RwSignal<Option<String>>,
    routes: RwSignal<Option<String>>,
    save: Callback<Option<String>>,
    /// Monitors the computer reports now.
    monitors: RwSignal<Vec<MonitorDto>>,
) -> impl IntoView {
    let destinations = Memo::new(move |_| led.with(|j| destinations_of(j.as_deref())));
    let book = Memo::new(move |_| {
        routes.with(|j| {
            j.as_deref()
                .and_then(|j| RouteBook::parse(j).ok())
                .unwrap_or_default()
        })
    });
    // Names offered in the lists: announced now, plus the ones already saved. Memo, so
    // the one-second refresh does not rebuild an open list.
    let names = Memo::new(move |_| {
        let mut n: Vec<String> =
            status.with(|s| s.sources.iter().map(|x| x.name.clone()).collect());
        n.extend(book.with(|b| {
            b.routes
                .iter()
                .map(|r| r.source.clone())
                .collect::<Vec<_>>()
        }));
        n.sort();
        n.dedup();
        n
    });
    view! {
        <div data-testid="ndi-routes">
            <h3>{tr("Quelle source va sur quel \u{e9}cran")}</h3>
            {move || {
                let list = destinations.get();
                if list.is_empty() {
                    return view! { <p class="muted" data-testid="ndi-no-screens">{tr("Aucun \u{e9}cran ni mur LED dans ce projet.")}</p> }.into_any();
                }
                let names = names.get();
                let mons = monitors.get();
                let plans = status.with(|st| book.with(|b| {
                    cablepath_signalnet::plan_outputs(&list, &b.routes, &b.assignments, &core_monitors(&mons), &sources_of(st))
                }));
                view! {
                    <table class="table">
                        <tbody>
                            {list.into_iter().map(|d| {
                                let dest = d.id.clone();
                                let current = book.with(|b| b.source_of(&d.id).unwrap_or("").to_owned());
                                let dest2 = d.id.clone();
                                let current_monitor = book.with(|b| b.monitor_of(&d.id).unwrap_or("").to_owned());
                                // Only while listening: off, "not seen" would be a guess.
                                let listening = status.with(|st| st.on);
                                let plan = plans.iter().find(|p| p.destination == d.id).filter(|_| listening).map(|p| output_text(&p.state)).unwrap_or_default();
                                let mons = mons.clone();
                                view! {
                                    <tr data-testid="ndi-route">
                                        <td>{d.name.clone()}</td>
                                        <td>
                                            <select class="field" aria-label=d.name.clone()
                                                on:change=move |ev| {
                                                    let mut b = book.get_untracked();
                                                    b.set(&dest, &event_target_value(&ev));
                                                    save.run((!b.routes.is_empty()).then(|| b.to_json()));
                                                }>
                                                <option value="" selected=current.is_empty()>{tr("aucune source")}</option>
                                                {names.iter().map(|n| view! {
                                                    <option value=n.clone() selected={*n == current}>{n.clone()}</option>
                                                }).collect_view()}
                                            </select>
                                        </td>
                                        <td>
                                            <select class="field" data-testid="ndi-monitor" aria-label=format!("{} {}", tr("Moniteur"), d.name)
                                                on:change=move |ev| {
                                                    let mut b = book.get_untracked();
                                                    b.set_monitor(&dest2, &event_target_value(&ev));
                                                    save.run(Some(b.to_json()));
                                                }>
                                                <option value="" selected=current_monitor.is_empty()>{tr("aucun moniteur")}</option>
                                                {mons.iter().map(|m| view! {
                                                    <option value=m.id.clone() selected={m.id == current_monitor}>{format!("{} \u{b7} {}\u{d7}{}", m.id, m.width, m.height)}</option>
                                                }).collect_view()}
                                            </select>
                                        </td>
                                        <td data-testid="ndi-output-state">{plan}</td>
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                }.into_any()
            }}
            <ul data-testid="ndi-findings">
                {move || {
                    let d = destinations.get();
                    status.with(|s| book.with(|b| route_findings(&d, b, s)))
                        .iter()
                        .map(|f| view! { <li>{finding_text(f)}</li> })
                        .collect_view()
                }}
            </ul>
        </div>
    }
}

/// The table of announced sources.
#[component]
pub fn SourceList(
    status: RwSignal<NdiStatusDto>,
    on_preview: Callback<(String, String)>,
) -> impl IntoView {
    view! {
        {move || {
            let st = status.get();
            if !st.on {
                view! { <p data-testid="ndi-off">{tr("L\u{2019}\u{e9}coute est \u{e9}teinte : rien n\u{2019}est envoy\u{e9} sur le r\u{e9}seau.")}</p> }.into_any()
            } else if st.sources.is_empty() {
                view! { <p data-testid="ndi-none">{tr("Aucune source annonc\u{e9}e pour l\u{2019}instant.")}</p> }.into_any()
            } else {
                view! {
                    <table class="table" data-testid="ndi-table">
                        <thead><tr>
                            <th>{tr("Source")}</th><th>{tr("Adresse")}</th>
                            <th>{tr("Machine")}</th><th>{tr("Derni\u{e8}re annonce")}</th><th></th>
                        </tr></thead>
                        <tbody>
                            {st.sources.iter().map(|s| view! {
                                <tr data-testid="ndi-row">
                                    <td>{s.name.clone()}</td>
                                    <td>{address_text(s)}</td>
                                    <td>{s.host.clone()}</td>
                                    <td>{seen_text(s.seen_ago_s)}</td>
                                    <td>{
                                        let pick = (s.name.clone(), address_text(s));
                                        view! {
                                            <button type="button" class="btn" data-testid="ndi-preview-start"
                                                on:click=move |_| on_preview.run(pick.clone())>
                                                {tr("Aper\u{e7}u")}
                                            </button>
                                        }
                                    }</td>
                                </tr>
                            }).collect_view()}
                        </tbody>
                    </table>
                }.into_any()
            }
        }}
    }
}

#[component]
pub fn SourcesSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let status = RwSignal::new(NdiStatusDto::default());
    let card = RwSignal::new(String::new());
    let monitors: RwSignal<Vec<MonitorDto>> = RwSignal::new(Vec::new());
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    leptos::task::spawn_local(async move {
        if let Ok(m) = crate::api::list_monitors().await {
            let _ = monitors.try_set(m);
        }
    });
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    // The switch lives in the host, so it survives leaving the page: ask again
    // every second while the page is shown.
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let refresh = move || {
            leptos::task::spawn_local(async move {
                match crate::api::ndi_status().await {
                    Ok(s) => {
                        let _ = status.try_set(s);
                    }
                    Err(e) => {
                        let _ = error.try_set(Some(e));
                    }
                }
            });
        };
        refresh();
        if let Ok(h) = set_interval_with_handle(refresh, std::time::Duration::from_secs(1)) {
            on_cleanup(move || h.clear());
        }
    }
    let preview = RwSignal::new(NdiPreviewDto::default());
    // The preview costs network and processor time, so it ends with the page.
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let refresh = move || {
            if preview.with_untracked(|p| p.source.is_empty()) {
                return;
            }
            leptos::task::spawn_local(async move {
                if let Ok(p) = crate::api::ndi_preview_status().await
                    && preview
                        .try_with_untracked(|now| now.source == p.source)
                        .unwrap_or(false)
                {
                    let _ = preview.try_set(p);
                }
            });
        };
        if let Ok(h) = set_interval_with_handle(refresh, std::time::Duration::from_millis(250)) {
            on_cleanup(move || h.clear());
        }
        on_cleanup(|| {
            leptos::task::spawn_local(async {
                let _ = crate::api::ndi_preview_stop().await;
            });
        });
    }
    let on_preview = Callback::new(move |pick: (String, String)| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        leptos::task::spawn_local(async move {
            match crate::api::ndi_preview_start(&pick.0, &pick.1).await {
                Ok(p) => {
                    preview.set(p);
                    error.set(None);
                }
                Err(e) => error.set(Some(e)),
            }
        });
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        let _ = pick;
    });
    let stop_preview = Callback::new(move |()| {
        preview.set(NdiPreviewDto::default());
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        leptos::task::spawn_local(async {
            let _ = crate::api::ndi_preview_stop().await;
        });
    });
    let on_switch = move |_| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        leptos::task::spawn_local(async move {
            let result = if status.get_untracked().on {
                crate::api::ndi_stop()
                    .await
                    .map(|()| NdiStatusDto::default())
            } else {
                crate::api::ndi_start(&card.get_untracked()).await
            };
            match result {
                Ok(s) => {
                    status.set(s);
                    error.set(None);
                }
                Err(e) => error.set(Some(e)),
            }
        });
    };
    view! {
        <div class="page" data-testid="section-sources">
            <div class="pane-head"><h2>{tr("Sources NDI\u{ae} sur le r\u{e9}seau")}</h2></div>
            <p>
                <label>{tr("Carte r\u{e9}seau (adresse IPv4, facultatif)")}" "
                    <input class="field" data-testid="ndi-card" placeholder="192.168.1.20"
                        prop:value=move || card.get()
                        prop:disabled=move || status.get().on
                        on:input=move |ev| card.set(event_target_value(&ev)) />
                </label>" "
                <button type="button" class="btn" data-testid="ndi-switch" on:click=on_switch>
                    {move || if status.get().on { tr("Arr\u{ea}ter l\u{2019}\u{e9}coute") } else { tr("\u{c9}couter le r\u{e9}seau") }}
                </button>
            </p>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers foot" data-testid="ndi-error">{tr_msg(&e)}</p> })}
            <SourceList status=status on_preview=on_preview />
            <PreviewPanel preview=preview stop=stop_preview />
            {match ctl {
                Some(c) => view! {
                    <SoundMap preview=preview routes=c.net_routes save=c.on_set_net_routes />
                    <RouteList status=status led=c.led_project routes=c.net_routes save=c.on_set_net_routes monitors=monitors />
                    {move || c.net_routes_error.get().map(|e| view! { <p role="alert" class="blockers foot">{tr_msg(&e)}</p> })}
                }.into_any(),
                None => view! { <p class="muted" data-testid="ndi-no-project">{tr("Ouvrez un projet pour choisir la source de chaque \u{e9}cran.")}</p> }.into_any(),
            }}
            <p>{tr("Une source annonc\u{e9}e n\u{2019}est pas forc\u{e9}ment lisible : l\u{2019}aper\u{e7}u demande NDI install\u{e9} sur cet ordinateur.")}</p>
            <p data-testid="ndi-legal">
                <a href="https://ndi.video" target="_blank" rel="noreferrer">"ndi.video"</a>
                " \u{b7} NDI\u{ae} is a registered trademark of Vizrt NDI AB"
            </p>
        </div>
    }
}
