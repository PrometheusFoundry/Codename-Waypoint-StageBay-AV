//! Label sheet choices for the PDF export, with a layout preview.
//!
//! Layout idea (settings beside a paper preview) from LED Wall Tool's export
//! sheet. The preview is drawn from the sheet geometry only; it never shows a
//! length.

use crate::i18n::tr;
use cablepath_labels::{PRESETS, first_page_usage, preset};
use leptos::prelude::*;

/// What the user picked. `start_slot` is 0-based inside the app and shown 1-based.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LabelOpts {
    pub sheet_id: String,
    pub copies: u32,
    pub start_slot: u32,
}

impl Default for LabelOpts {
    fn default() -> Self {
        LabelOpts {
            sheet_id: "avery-5160".into(),
            copies: 1,
            start_slot: 0,
        }
    }
}

/// Sheet, copies and first free label, with a page preview.
#[component]
pub fn LabelSheetForm(opts: RwSignal<LabelOpts>, count: Signal<usize>) -> impl IntoView {
    let sheet_options = PRESETS
        .iter()
        .map(|s| view! { <option value=s.id>{s.name}</option> })
        .collect_view();
    let preview = move || {
        let o = opts.get();
        let sheet = preset(&o.sheet_id)?;
        let labels = (count.get() as u32).saturating_mul(o.copies);
        let (pages, used) = first_page_usage(sheet, labels, o.start_slot);
        // Page in 1/100 inch so the SVG needs no scaling arithmetic.
        let h = |v: f64| (v * 100.0).round();
        let rects = (0..sheet.per_page())
            .map(|i| {
                let f = sheet.frame(i);
                let class = if used[i as usize] {
                    "lbl-slot used"
                } else {
                    "lbl-slot"
                };
                view! { <rect class=class x=h(f.x) y=h(f.y) width=h(f.w) height=h(f.h) rx="6" /> }
            })
            .collect_view();
        Some(view! {
            <div class="lbl-preview">
                <svg viewBox=format!("0 0 {} {}", h(sheet.page_w), h(sheet.page_h)) role="img"
                    aria-label=tr("Aper\u{e7}u de la premi\u{e8}re page") data-testid="labels-preview">
                    <rect class="lbl-page" x="0" y="0" width=h(sheet.page_w) height=h(sheet.page_h) />
                    {rects}
                </svg>
                <p class="muted small" data-testid="labels-summary">
                    {format!("{labels}{} \u{b7} {pages}{} \u{b7} {}{}", tr(" \u{e9}tiquette(s)"), tr(" page(s)"), sheet.per_page(), tr(" par page"))}
                </p>
            </div>
        })
    };
    view! {
        <div class="lbl-form" data-testid="labels-form">
            <div class="lbl-fields">
                <label>
                    <span class="rd-label">{tr("Planche")}</span>
                    <select class="field" data-testid="labels-sheet" prop:value=move || opts.get().sheet_id
                        on:change=move |ev| opts.update(|o| { o.sheet_id = event_target_value(&ev); o.start_slot = 0; })>
                        {sheet_options}
                    </select>
                </label>
                <label>
                    <span class="rd-label">{tr("Copies par c\u{e2}ble")}</span>
                    <input class="field mono" type="number" min="1" max="99" data-testid="labels-copies"
                        prop:value=move || opts.get().copies.to_string()
                        on:input=move |ev| opts.update(|o| o.copies = event_target_value(&ev).parse().unwrap_or(1).clamp(1, 99)) />
                </label>
                <label>
                    <span class="rd-label">{tr("Premi\u{e8}re \u{e9}tiquette libre")}</span>
                    <input class="field mono" type="number" min="1" data-testid="labels-start"
                        prop:value=move || (opts.get().start_slot + 1).to_string()
                        on:input=move |ev| opts.update(|o| {
                            let per = preset(&o.sheet_id).map_or(1, |s| s.per_page());
                            o.start_slot = event_target_value(&ev).parse::<u32>().unwrap_or(1).clamp(1, per) - 1;
                        }) />
                </label>
            </div>
            {preview}
        </div>
    }
}
