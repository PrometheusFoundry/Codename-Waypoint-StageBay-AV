//! Lighting plan: the patch seen from above, one cell per metre (X to the right, Y up).
//! A fixture is placed by choosing it and clicking a cell (its centre), or by typing X and Y in
//! the inspector. Groups colour the dots and can be moved together. Positions are whole
//! millimetres as typed or clicked; nothing is converted or read from a drawing.

use crate::i18n::tr;
use crate::lighting_ui::{hue, select, selected};
use cablepath_app_dto::CueListDto;
use cablepath_app_dto::plot::{CELL_MM, extent, groups, place, placed, shift_group};
use leptos::prelude::*;

/// Pixels per cell in the drawing's own coordinates.
const PX: i64 = 40;

fn why(e: &'static str) -> &'static str {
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
) -> impl IntoView {
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    let group = RwSignal::new(String::new());
    let dx = RwSignal::new("0".to_string());
    let dy = RwSignal::new("0".to_string());
    move || {
        pick.track();
        let l = list.get();
        let e = extent(&l);
        let sel = selected();
        let names = groups(&l);
        let hue_of = {
            let names = names.clone();
            move |g: &str| names.iter().position(|n| n == g).map(|i| hue(i + 1))
        };
        let (w, h) = (e.cols * PX, e.rows * PX);
        let cells = (0..e.rows)
            .flat_map(|r| (0..e.cols).map(move |c| (c, r)))
            .map(|(c, r)| {
                // Row 0 of the drawing is the top: the highest Y.
                let row = e.rows - 1 - r;
                view! {
                    <rect class="lt-pcell" x=c * PX y=r * PX width=PX height=PX
                        on:click=move |_| {
                            let id = selected();
                            if id.is_empty() {
                                err.set(Some(tr("Choisissez d\u{2019}abord un projecteur dans la liste.").into()));
                                return;
                            }
                            let mut l = list.get_untracked();
                            let (x, y) = e.centre_mm(c, row);
                            match place(&mut l, &id, Some((x, y))) {
                                Ok(()) => {
                                    err.set(None);
                                    on_save.run(l);
                                }
                                Err(m) => err.set(Some(why(m).into())),
                            }
                        } />
                }
            })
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
                let fill = hue_of(&f.group).map_or("hsl(0, 0%, 60%)".to_string(), |h| {
                    format!("hsl({h}, 60%, 55%)")
                });
                let on = f.id == sel;
                view! {
                    <g class="lt-dot" class:lt-dot-on=on data-testid="lt-dot"
                        on:click=move |_| { select(&id); pick.update(|n| *n += 1); }>
                        <circle cx=cx cy=cy r="7" fill=fill />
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
            .map(|g| view! { <option value=g.clone()>{g.clone()}</option> })
            .collect_view();
        let shift = move |_| {
            let (Ok(a), Ok(b)) = (
                dx.get_untracked().trim().parse::<i64>(),
                dy.get_untracked().trim().parse::<i64>(),
            ) else {
                err.set(Some(
                    tr("D\u{e9}calage illisible (millim\u{e8}tres entiers).").into(),
                ));
                return;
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
            let id = selected();
            let mut l = list.get_untracked();
            if place(&mut l, &id, None).is_ok() {
                err.set(None);
                on_save.run(l);
            }
        };
        view! {
            <div class="lt-plot" data-testid="lt-plot">
                <div class="row">
                    <label class="field">{tr("Groupe")}
                        <select data-testid="lt-shift-group" on:change=move |ev| group.set(event_target_value(&ev))>
                            <option value="">{"\u{2014}"}</option>
                            {group_opts}
                        </select>
                    </label>
                    <label class="field">{tr("D\u{e9}calage X (mm)")}
                        <input data-testid="lt-shift-x" prop:value=move || dx.get() on:input=move |ev| dx.set(event_target_value(&ev)) />
                    </label>
                    <label class="field">{tr("D\u{e9}calage Y (mm)")}
                        <input data-testid="lt-shift-y" prop:value=move || dy.get() on:input=move |ev| dy.set(event_target_value(&ev)) />
                    </label>
                    <button type="button" class="btn" data-testid="lt-shift" disabled=move || busy.get() on:click=shift>{tr("D\u{e9}caler le groupe")}</button>
                    <button type="button" class="btn" data-testid="lt-unplace" disabled=move || busy.get() on:click=remove>{tr("Retirer du plan")}</button>
                </div>
                {move || err.get().map(|m| view! { <p class="bad-text small" data-testid="lt-plot-error">{m}</p> })}
                <p class="muted small">{tr("1 case = 1 m. X vers la droite, Y vers le haut. Choisissez un projecteur, puis cliquez une case.")}</p>
                <svg class="lt-plot-svg" viewBox=format!("0 0 {w} {h}") data-testid="lt-plot-svg">
                    {cells}
                    <line class="lt-axis" x1=ox y1="0" x2=ox y2=h />
                    <line class="lt-axis" x1="0" y1=oy x2=w y2=oy />
                    {dots}
                </svg>
                {(n_unplaced > 0).then(|| view! {
                    <div class="lt-unplaced-box">
                        <span class="muted small" data-testid="lt-unplaced-count">{n_unplaced}{tr(" projecteur(s) pas encore plac\u{e9}(s) :")}</span>
                        {unplaced_view}
                    </div>
                })}
            </div>
        }
    }
}
