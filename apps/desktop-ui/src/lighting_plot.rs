//! Lighting plan: the patch seen from above, one cell per metre (X to the right, Y up).
//! A fixture is placed by choosing it and clicking a cell (its centre), or by typing X and Y in
//! the inspector. Groups colour the dots and can be moved together. Positions are whole
//! millimetres as typed or clicked; nothing is converted or read from a drawing.

use crate::format::UnitMode;
use crate::i18n::tr;
use crate::lighting_ui::{current, hue, select, whole_mm};
use cablepath_app_dto::CueListDto;
use cablepath_app_dto::plot::{CELL_MM, extent, groups, place, placed, shift_group};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos::web_sys::Element;

/// Pixels per cell in the drawing's own coordinates.
const PX: i64 = 40;

pub(crate) fn why(e: &'static str) -> &'static str {
    match e {
        "position hors limites (1 km au plus)" => tr("position hors limites (1 km au plus)"),
        "projecteur inconnu" => tr("projecteur inconnu"),
        _ => tr("choisissez un groupe"),
    }
}

#[component]
pub fn PlotView(
    list: RwSignal<CueListDto>,
    pick: RwSignal<u32>,
    on_save: Callback<CueListDto>,
    busy: RwSignal<bool>,
    #[prop(optional, into)] units: Signal<UnitMode>,
) -> impl IntoView {
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    let group = RwSignal::new(String::new());
    let dx = RwSignal::new(String::new());
    let dy = RwSignal::new(String::new());
    move || {
        pick.track();
        let l = list.get();
        let e = extent(&l);
        let sel = current(&l)
            .map(|i| l.fixtures[i].id.clone())
            .unwrap_or_default();
        let names = groups(&l);
        let hue_of = {
            let names = names.clone();
            move |g: &str| names.iter().position(|n| n == g).map(|i| hue(i + 1))
        };
        let (w, h) = (e.cols * PX, e.rows * PX);
        // One surface for all cells: a plot of 200 by 200 would be 40 000 elements.
        let on_cell = move |ev: leptos::ev::MouseEvent| {
            let Some(el) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            let b = el.get_bounding_client_rect();
            let part = |at: f64, from: f64, size: f64, n: i64| {
                (((at - from) / size.max(1.0) * n as f64) as i64).clamp(0, n - 1)
            };
            let col = part(f64::from(ev.client_x()), b.left(), b.width(), e.cols);
            // Row 0 of the drawing is the top: the highest Y.
            let row = e.rows - 1 - part(f64::from(ev.client_y()), b.top(), b.height(), e.rows);
            let mut l = list.get_untracked();
            let Some(id) = current(&l).map(|i| l.fixtures[i].id.clone()) else {
                return;
            };
            match place(&mut l, &id, Some(e.centre_mm(col, row))) {
                Ok(()) => {
                    err.set(None);
                    on_save.run(l);
                }
                Err(m) => err.set(Some(why(m).into())),
            }
        };
        let lines = (0..=e.cols)
            .map(|c| view! { <line class="lt-line" x1=c * PX x2=c * PX y1="0" y2=h /> }.into_any())
            .chain((0..=e.rows).map(|r| {
                view! { <line class="lt-line" x1="0" x2=w y1=r * PX y2=r * PX /> }.into_any()
            }))
            .collect_view();
        let dots = l
            .fixtures
            .iter()
            .filter_map(|f| placed(f).map(|p| (f, p)))
            .map(|(f, (x, y))| {
                let cx = (x as f64 / CELL_MM as f64 - e.min_col as f64) * PX as f64;
                let cy =
                    (e.rows as f64 - (y as f64 / CELL_MM as f64 - e.min_row as f64)) * PX as f64;
                let id = f.id.clone();
                let fill = hue_of(&f.group)
                    .map_or("var(--wall)".to_string(), |h| format!("hsl({h}, 45%, 55%)"));
                let on = f.id == sel;
                view! {
                    <g class="lt-dot" class:lt-dot-on=on data-testid="lt-dot"
                        on:click=move |_| { select(&id); pick.update(|n| *n += 1); }>
                        <circle cx=cx cy=cy r="7" style:fill=fill />
                        <text x=cx + 10.0 y=cy + 4.0>{f.name.clone()}</text>
                    </g>
                }
            })
            .collect_view();
        let (ox, oy) = ((-e.min_col * PX) as f64, ((e.rows + e.min_row) * PX) as f64);
        let unplaced: Vec<_> = l.fixtures.iter().filter(|f| placed(f).is_none()).collect();
        let unplaced_view = unplaced
            .iter()
            .map(|f| {
                let id = f.id.clone();
                let on = f.id == sel;
                view! {
                    <button type="button" class="btn compact" data-testid="lt-unplaced" aria-pressed=on.to_string()
                        on:click=move |_| { select(&id); pick.update(|n| *n += 1); }>{f.name.clone()}</button>
                }
            })
            .collect_view();
        let n_unplaced = unplaced.len();
        let group_opts = names
            .iter()
            .map(|g| view! { <option value=g.clone() selected=group.get_untracked() == *g>{g.clone()}</option> })
            .collect_view();
        let shift = move |_| {
            // An empty field does not move the group that way.
            let by = |t: RwSignal<String>| {
                t.with_untracked(|t| {
                    if t.trim().is_empty() {
                        Ok(0)
                    } else {
                        whole_mm(t)
                    }
                })
            };
            let (a, b) = match (by(dx), by(dy)) {
                (Ok(a), Ok(b)) => (a, b),
                (Err(m), _) | (_, Err(m)) => return err.set(Some(m)),
            };
            let mut l = list.get_untracked();
            match shift_group(&mut l, &group.get_untracked(), a, b) {
                Ok(_) => {
                    err.set(None);
                    on_save.run(l);
                }
                Err(m) => err.set(Some(why(m).into())),
            }
        };
        let remove = move |_| {
            let mut l = list.get_untracked();
            let Some(id) = current(&l).map(|i| l.fixtures[i].id.clone()) else {
                return;
            };
            if place(&mut l, &id, None).is_ok() {
                err.set(None);
                on_save.run(l);
            }
        };
        let hint = if units.get().is_imperial() {
            "3' 6\""
        } else {
            "1 m"
        };
        let on_plot = l
            .fixtures
            .iter()
            .any(|f| f.id == sel && placed(f).is_some());
        view! {
            <div class="lt-plot" data-testid="lt-plot" data-cells=format!("{}x{}", e.cols, e.rows)>
                <div class="lt-svg">
                    <svg viewBox=format!("0 0 {w} {h}") data-testid="lt-plot-svg">
                        {lines}
                        <line class="lt-axis" x1=ox y1="0" x2=ox y2=h />
                        <line class="lt-axis" x1="0" y1=oy x2=w y2=oy />
                        <rect class="lt-surface" x="0" y="0" width=w height=h data-testid="lt-surface" on:click=on_cell />
                        {dots}
                    </svg>
                </div>
                {move || err.get().map(|m| view! { <p class="blockers foot" role="alert" data-testid="lt-plot-error">{m}</p> })}
                <p class="muted">{tr("1 case = 1 m. X vers la droite, Y vers le haut. Choisissez un projecteur, puis cliquez une case.")}</p>
                {(n_unplaced > 0).then(|| view! {
                    <div class="lt-tools">
                        <span class="muted" data-testid="lt-unplaced-count">{n_unplaced}{tr(" projecteur(s) pas encore plac\u{e9}(s) :")}</span>
                        {unplaced_view}
                    </div>
                })}
                <div class="lt-tools">
                    <button type="button" class="btn" data-testid="lt-unplace" disabled=move || busy.get() || !on_plot on:click=remove>{tr("Retirer du plan")}</button>
                    {(!names.is_empty()).then(|| view! {
                        <span class="lt-tools">
                            <label>{tr("D\u{e9}caler le groupe")}<select class="field" data-testid="lt-shift-group" on:change=move |ev| group.set(event_target_value(&ev))>
                                <option value="">{"\u{2014}"}</option>
                                {group_opts}
                            </select></label>
                            <label>"X"<input class="field" data-testid="lt-shift-x" placeholder=hint prop:value=move || dx.get() on:input=move |ev| dx.set(event_target_value(&ev)) /></label>
                            <label>"Y"<input class="field" data-testid="lt-shift-y" placeholder=hint prop:value=move || dy.get() on:input=move |ev| dy.set(event_target_value(&ev)) /></label>
                            <button type="button" class="btn" data-testid="lt-shift" disabled=move || busy.get() || group.with(String::is_empty) on:click=shift>{tr("D\u{e9}caler")}</button>
                        </span>
                    })}
                </div>
            </div>
        }
    }
}
