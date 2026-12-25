//! Video & LED, Resources view: checks, one card per processor (meters and the port grid),
//! inputs, walls with weight and power, and the power service. Laid out after ledwalltool's
//! Resources screen (MIT, samandrsn/ledwalltool). Every number comes from the planner report.

use crate::i18n::{decimal, tr};
use cablepath_ledwall::analysis::{Level, Report};
use cablepath_ledwall::labels::{self, Lang};
use cablepath_ledwall::text;
use cablepath_ledwall::{LedProject, Processor};
use leptos::prelude::*;

fn meter(label: String, value: String, pct: f64) -> impl IntoView {
    let cls = if pct > 1.0 {
        "led-meter bad"
    } else if pct > 0.85 {
        "led-meter warn"
    } else {
        "led-meter"
    };
    let shown = format!("{value}  ({:.0} %)", pct * 100.0);
    view! {
        <div class=cls>
            <div class="led-meter-head"><span class="muted">{label}</span><span class="mono">{shown}</span></div>
            <div class="led-meter-bar"><i style:width=format!("{:.1}%", pct.min(1.0) * 100.0)></i></div>
        </div>
    }
}

fn ratio(a: f64, b: f64) -> f64 {
    if b > 0.0 { a / b } else { 0.0 }
}

fn processor_card(
    p: &LedProject,
    rep: &Report,
    pr: &Processor,
    lang: Lang,
) -> Option<impl IntoView> {
    let r = rep.processors.get(&pr.id)?;
    let spec = &pr.spec;
    let over = r.ports_needed > r.ports_available
        || r.pixels_used > spec.max_pixels
        || r.ports.values().any(|l| l.pixels > r.port_capacity);
    let bad = rep
        .findings
        .iter()
        .any(|f| f.level == Level::Error && f.processor == Some(pr.id));
    let mut meters: Vec<AnyView> = vec![
        meter(
            tr("Ports").to_string(),
            format!("{} / {}", r.ports_needed, r.ports_available),
            ratio(f64::from(r.ports_needed), f64::from(r.ports_available)),
        )
        .into_any(),
    ];
    if spec.uses_distros() {
        meters.push(
            meter(
                format!("{} ({})", tr("Distributeurs"), spec.distributor_name),
                format!("{} / {}", r.distros_needed, r.distros_used.max(1)),
                ratio(
                    f64::from(r.distros_needed),
                    f64::from(r.distros_used.max(1)),
                ),
            )
            .into_any(),
        );
    }
    meters.push(
        meter(
            tr("Charge en pixels (MP)").to_string(),
            decimal(format!(
                "{:.2} / {:.2}",
                r.pixels_used as f64 / 1e6,
                spec.max_pixels as f64 / 1e6
            )),
            ratio(r.pixels_used as f64, spec.max_pixels as f64),
        )
        .into_any(),
    );
    meters.push(
        meter(
            tr("Largeur d\u{2019}entr\u{e9}e utilis\u{e9}e").to_string(),
            format!("{} / {}", r.canvas_used_w, pr.input_w),
            ratio(r.canvas_used_w as f64, f64::from(pr.input_w)),
        )
        .into_any(),
    );
    meters.push(
        meter(
            tr("Hauteur d\u{2019}entr\u{e9}e utilis\u{e9}e").to_string(),
            format!("{} / {}", r.canvas_used_h, pr.input_h),
            ratio(r.canvas_used_h as f64, f64::from(pr.input_h)),
        )
        .into_any(),
    );
    let n = r.ports_available.max(r.ports_needed);
    let per_row = if spec.uses_distros() {
        spec.ports_per_distributor.max(1)
    } else {
        n.clamp(4, 10)
    };
    let cells = (0..n)
        .map(|i| {
            let load = r.ports.get(&i);
            let pct = ratio(load.map_or(0, |l| l.pixels) as f64, r.port_capacity.max(1) as f64);
            let bad_cell = pct > 1.0 || i >= r.ports_available;
            let cls = if bad_cell {
                "led-port bad"
            } else if load.is_none() {
                "led-port free"
            } else {
                "led-port"
            };
            let tip = load.map_or_else(
                || tr("Libre").to_string(),
                |l| format!("{} {} \u{b7} {} px", l.panels, tr("panneaux"), l.pixels),
            );
            let val = load.map_or("\u{2014}".to_string(), |_| format!("{:.0} %", pct * 100.0));
            view! { <div class=cls title=tip><b>{pr.port_label(i)}</b><span>{val}</span><i style:width=format!("{:.0}%", pct.min(1.0) * 100.0)></i></div> }
        })
        .collect_view();
    let note = format!(
        "{} {}\u{d7}{} ({} {}\u{d7}{}) \u{b7} {} px/{}{}",
        tr("Entr\u{e9}e"),
        pr.input_w,
        pr.input_h,
        tr("max"),
        spec.max_input_w,
        spec.max_input_h,
        decimal(format!("{}", r.port_capacity)),
        tr("port"),
        if pr.backup {
            format!(" \u{b7} {}", tr("secours actif"))
        } else {
            String::new()
        }
    );
    let fits = if over {
        cablepath_ledwall::analysis::models_that_fit(rep, pr.id)
    } else {
        Vec::new()
    };
    let hint = over.then(|| {
        if fits.is_empty() {
            view! { <p class="led-hint warn" data-testid="led-fit-none">{tr("Aucun mod\u{e8}le seul ne convient : r\u{e9}partissez les murs sur plusieurs processeurs.")}</p> }.into_any()
        } else {
            view! { <p class="led-hint warn" data-testid="led-fit-some">{format!("{} {}", tr("Conviendrait sur :"), fits.join(", "))}</p> }.into_any()
        }
    });
    let hint2 = (!over && bad).then(|| {
        view! { <p class="led-hint warn">{tr("Probl\u{e8}me de placement sur la toile : voyez la Carte processeur.")}</p> }
    });
    let _ = (p, lang);
    Some(view! {
        <section class="led-card" data-testid=format!("led-res-proc-{}", pr.id)>
            <header><b>{pr.name.clone()}</b>{bad.then(|| view! { <span class="chip bad mini">{tr("Erreur")}</span> })}<span class="grow"></span><span class="muted">{format!("{} {}", spec.vendor, spec.name)}</span></header>
            {meters.into_iter().collect_view()}
            <p class="muted small">{note}</p>
            <div class="led-ports" style=format!("grid-template-columns: repeat({per_row}, minmax(0, 1fr))")>{cells}</div>
            {hint}{hint2}
        </section>
    })
}

/// Circuit voltages shown in the circuits-needed table (StageBay choice; the upstream list is not in its public source).
const CIRCUIT_VOLTS: [u32; 3] = [120, 208, 230];

fn amps(watts: u64, volts: f64, three_phase: bool) -> String {
    let div = if three_phase {
        volts * 3f64.sqrt()
    } else {
        volts
    };
    decimal(format!("{:.1} A", watts as f64 / div))
}

pub fn resources_view(p: &LedProject, rep: &Report) -> impl IntoView {
    let lang = match crate::i18n::current() {
        crate::i18n::Lang::Fr => Lang::Fr,
        crate::i18n::Lang::En => Lang::En,
    };
    let units = p.settings.units;
    let volts = f64::from(p.settings.volts.max(1));
    let checks = if rep.findings.is_empty() {
        view! { <p class="chip ok" data-testid="led-res-ok">{tr("Tous les murs sont reli\u{e9}s et aucune capacit\u{e9} n\u{2019}est d\u{e9}pass\u{e9}e.")}</p> }.into_any()
    } else {
        let items = rep
            .findings
            .iter()
            .map(|f| {
                let cls = match f.level {
                    Level::Error => "chip bad mini",
                    Level::Warning => "chip warn mini",
                    Level::Info => "chip mini",
                };
                view! { <li><span class=cls>{text::level_name(f.level, lang)}</span><span class="grow">{text::finding_text(f, p, lang)}</span></li> }
            })
            .collect_view();
        view! { <ul class="cw-list led-findings" data-testid="led-res-findings">{items}</ul> }
            .into_any()
    };
    let cards = p
        .processors
        .iter()
        .filter_map(|pr| processor_card(p, rep, pr, lang))
        .collect_view();
    let inputs = (!p.servers.is_empty()).then(|| {
        let cards = p
            .servers
            .iter()
            .filter_map(|s| rep.servers.get(&s.id).map(|r| (s, r)))
            .map(|(s, r)| {
                let rows = s
                    .outputs
                    .iter()
                    .enumerate()
                    .map(|(k, o)| {
                        let driven = r
                            .feeds
                            .get(&k)
                            .map(|ids| {
                                ids.iter()
                                    .filter_map(|id| p.processors.iter().find(|x| x.id == *id))
                                    .map(|x| x.name.clone())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            })
                            .filter(|t| !t.is_empty())
                            .unwrap_or_else(|| "\u{2014}".into());
                        view! { <tr><td>{format!("{} {}", tr("Sortie"), k + 1)}</td><td class="mono">{format!("{}\u{d7}{} @ {}", o.w, o.h, decimal(format!("{}", f64::from(o.hz_mhz) / 1000.0)))}</td><td>{driven}</td></tr> }
                    })
                    .collect_view();
                let used = r.feeds.len();
                view! {
                    <section class="led-card">
                        <header><b>{s.name.clone()}</b></header>
                        {meter(tr("Sorties utilis\u{e9}es").to_string(), format!("{} / {}", used, s.outputs.len()), ratio(used as f64, s.outputs.len() as f64))}
                        <table class="table"><tbody>{rows}</tbody></table>
                        <p class="muted small mono">{format!("{} {}\u{d7}{}", tr("Bureau en mosa\u{ef}que"), r.canvas_w, r.canvas_h)}</p>
                    </section>
                }
            })
            .collect_view();
        view! { <h3>{tr("Entr\u{e9}es")}</h3><div class="led-cards">{cards}</div> }
    });
    let rows = p
        .walls
        .iter()
        .enumerate()
        .filter_map(|(i, w)| rep.walls.get(&i).map(|wr| (w, wr)))
        .map(|(w, wr)| {
            let procs = w
                .processor_ids()
                .iter()
                .filter_map(|id| p.processors.iter().find(|x| x.id == *id))
                .map(|x| x.name.clone())
                .collect::<Vec<_>>()
                .join(" + ");
            view! { <tr>
                <td class="l">{w.name.clone()}</td><td class="l">{wr.spec.name.clone()}</td>
                <td class="mono">{format!("{}\u{d7}{} ({})", w.cols, w.rows, wr.panel_count)}</td>
                <td class="mono">{format!("{} \u{d7} {}", labels::length_text(wr.width.um(), units), labels::length_text(wr.height.um(), units))}</td>
                <td class="mono">{format!("{}\u{d7}{}", wr.res_w, wr.res_h)}</td>
                <td class="mono">{decimal(format!("{:.1} kg", wr.grams as f64 / 1000.0))}</td>
                <td class="mono">{decimal(format!("{:.2}", wr.w_max as f64 / 1000.0))}</td>
                <td class="mono">{decimal(format!("{:.2}", wr.w_avg as f64 / 1000.0))}</td>
                <td class="mono">{amps(wr.w_max, volts, false)}</td>
                <td class="mono">{wr.power_runs.len()}</td><td class="mono">{wr.data_runs.len()}</td>
                <td class="l">{if procs.is_empty() { "\u{2014}".to_string() } else { procs }}</td>
            </tr> }
        })
        .collect_view();
    let circuit_rows = p
        .walls
        .iter()
        .enumerate()
        .filter_map(|(i, w)| rep.walls.get(&i).map(|wr| (w, wr)))
        .map(|(w, wr)| {
            let cells = CIRCUIT_VOLTS
                .iter()
                .map(|v| {
                    let cap = cablepath_ledwall::analysis::circuit_capacity(p, &wr.spec, Some(*v), false);
                    view! { <td class="mono">{wr.panel_count.div_ceil(cap as u32)}</td> }
                })
                .collect_view();
            view! { <tr><td class="l">{w.name.clone()}</td>{cells}</tr> }
        })
        .collect_view();
    let t = &rep.totals;
    let services: [(&str, f64, bool); 5] = [
        ("120 V 1\u{3a6}", 120.0, false),
        ("208 V 1\u{3a6}", 208.0, false),
        ("208 V 3\u{3a6}", 208.0, true),
        ("230 V 1\u{3a6}", 230.0, false),
        ("400 V 3\u{3a6}", 400.0, true),
    ];
    let service_rows = services
        .iter()
        .map(|(n, v, ph)| view! { <tr><td class="l">{*n}</td><td class="mono">{amps(t.w_max, *v, *ph)}</td><td class="mono muted">{amps(t.w_avg, *v, *ph)}</td></tr> })
        .collect_view();
    let phases = p.settings.three_phase.then(|| {
        let lines = ["L1", "L2", "L3"]
            .iter()
            .map(|l| {
                let ma = t.line_milliamps.get(*l).copied().unwrap_or(0);
                view! { <tr><td class="l">{*l}</td><td class="mono">{decimal(format!("{:.1} A", ma as f64 / 1000.0))}</td></tr> }
            })
            .collect_view();
        view! { <section class="led-card"><header><b>{tr("\u{c9}quilibre des phases (max)")}</b></header><table class="table"><tbody>{lines}</tbody></table></section> }
    });
    view! {
        <div class="led-resources" data-testid="led-resources">
            <h3>{tr("V\u{e9}rifications")}</h3>{checks}
            <h3>{tr("Processeurs et distribution")}</h3><div class="led-cards">{cards}</div>
            {inputs}
            <h3>{tr("Murs : poids et puissance")}</h3>
            <div class="led-scroll"><table class="table led-wide" data-testid="led-res-walls"><thead><tr>
                <th class="l">{tr("Mur")}</th><th class="l">{tr("Panneau")}</th><th>{tr("Disposition")}</th><th>{tr("Taille")}</th><th>{tr("R\u{e9}s.")}</th><th>{tr("Poids")}</th><th>"kW max"</th><th>"kW typ"</th><th>{format!("A @ {} V", p.settings.volts)}</th><th>{tr("Circuits")}</th><th>{tr("Ports")}</th><th class="l">{tr("Processeur")}</th>
            </tr></thead><tbody>{rows}</tbody><tfoot><tr>
                <td class="l"><b>{tr("Total")}</b></td><td></td><td class="mono">{t.panels}</td><td></td>
                <td class="mono">{decimal(format!("{:.2} MP", t.pixels as f64 / 1e6))}</td>
                <td class="mono">{decimal(format!("{:.1} kg", t.grams as f64 / 1000.0))}</td>
                <td class="mono">{decimal(format!("{:.2}", t.w_max as f64 / 1000.0))}</td>
                <td class="mono">{decimal(format!("{:.2}", t.w_avg as f64 / 1000.0))}</td>
                <td class="mono">{amps(t.w_max, volts, false)}</td>
                <td class="mono">{t.circuits}</td><td class="mono">{t.data_runs}</td><td></td>
            </tr></tfoot></table></div>
            <h3>{tr("Circuits n\u{e9}cessaires")}</h3>
            <section class="led-card" data-testid="led-circuits">
                <header><b>{format!("{} A @ {} %", p.settings.breaker_amps, p.settings.derate_pct)}</b></header>
                <table class="table"><thead><tr><th class="l">{tr("Mur")}</th>{CIRCUIT_VOLTS.iter().map(|v| view! { <th>{format!("{v} V")}</th> }).collect_view()}</tr></thead>
                <tbody>{circuit_rows}</tbody></table>
            </section>
            <h3>{tr("Alimentation du site")}</h3>
            <div class="led-cards">
                <section class="led-card"><header><b>{tr("Amp\u{e8}res : max / typique")}</b></header><table class="table"><tbody>{service_rows}</tbody></table></section>
                {phases}
            </div>
        </div>
    }
}
