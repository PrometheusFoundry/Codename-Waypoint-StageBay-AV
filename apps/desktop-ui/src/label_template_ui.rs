//! Cable label template editor (ADR-0022): three lines with `{field}`
//! placeholders, the first printed bold. The core checks the lines and
//! refuses an unknown field; this card shows the same problem live, with a
//! preview that uses field names only, never an invented length.

use leptos::prelude::*;

use crate::i18n::tr;

/// The fields a label line may use (same list as the core's).
pub const FIELDS: [&str; 10] = [
    "cable",
    "from",
    "to",
    "type",
    "connector",
    "length",
    "status",
    "notes",
    "department",
    "route_type",
];

/// What a new project prints (the core's default).
pub const DEFAULT_LINES: [&str; 3] = ["{cable}", "{from} > {to}", "{length}  {type}"];

/// The `{name}` placeholders of `line` that are not known fields.
pub fn unknown_fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else { break };
        let name = &after[..end];
        if !FIELDS.contains(&name) && !out.iter().any(|o| o == name) {
            out.push(name.to_string());
        }
        rest = &after[end + 1..];
    }
    out
}

/// A line as printed for a made-up cable: each field shows its own name in
/// brackets, so the preview never looks like real data or a length.
pub fn preview_line(line: &str) -> String {
    let mut out = line.to_string();
    for f in FIELDS {
        out = out.replace(&format!("{{{f}}}"), &format!("\u{2039}{f}\u{203a}"));
    }
    out
}

/// The form: three lines, field buttons (insert in the line being edited),
/// preview, reset and Apply.
#[component]
pub fn LabelTemplateForm(
    lines: RwSignal<Vec<String>>,
    saved: RwSignal<Vec<String>>,
    error: RwSignal<Option<String>>,
    #[prop(into)] busy: Signal<bool>,
    on_save: Callback<Vec<String>>,
) -> impl IntoView {
    let active = RwSignal::new(0usize);
    let set_line = move |i: usize, v: String| {
        lines.update(|l| {
            if let Some(x) = l.get_mut(i) {
                *x = v;
            }
        })
    };
    let rows = (0..3usize)
        .map(|i| {
            view! {
                <label>
                    <span class="rd-label">{if i == 0 { tr("Ligne 1 (en gras)") } else if i == 1 { tr("Ligne 2") } else { tr("Ligne 3") }}</span>
                    <input type="text" class="field compact mono" maxlength="80"
                        data-testid=format!("label-line-{}", i + 1)
                        disabled=move || busy.get()
                        prop:value=move || lines.with(|l| l.get(i).cloned().unwrap_or_default())
                        on:focus=move |_| active.set(i)
                        on:input=move |ev| set_line(i, event_target_value(&ev)) />
                </label>
                <p class="muted small mono" data-testid=format!("label-preview-{}", i + 1)>
                    {move || lines.with(|l| preview_line(l.get(i).map(String::as_str).unwrap_or("")))}
                </p>
            }
        })
        .collect_view();
    let chips = FIELDS
        .iter()
        .map(|f| {
            view! {
                <button type="button" class="btn compact mono" data-testid="label-field"
                    data-field=*f disabled=move || busy.get()
                    on:click=move |_| {
                        let i = active.get_untracked();
                        lines.update(|l| {
                            if let Some(x) = l.get_mut(i) {
                                x.push_str(&format!("{{{f}}}"));
                            }
                        });
                    }>{format!("{{{f}}}")}</button>
            }
        })
        .collect_view();
    let problems = move || {
        lines.with(|l| {
            let mut all: Vec<String> = Vec::new();
            for line in l {
                for u in unknown_fields(line) {
                    if !all.contains(&u) {
                        all.push(u);
                    }
                }
            }
            all
        })
    };
    let unchanged = move || lines.get() == saved.get();
    view! {
        <section class="card" aria-label=tr("Mod\u{e8}le d'\u{e9}tiquette") data-testid="label-template-card">
            <h3>{tr("Mod\u{e8}le d'\u{e9}tiquette")}</h3>
            <p class="muted small">{tr("Trois lignes par \u{e9}tiquette, 1 \u{e0} 80 caract\u{e8}res. Cliquez un champ pour l'ajouter \u{e0} la ligne en cours ; l'aper\u{e7}u montre les noms de champs, jamais de vraies longueurs.")}</p>
            <form class="slack-form" data-testid="label-template-form"
                on:submit=move |ev| { ev.prevent_default(); on_save.run(lines.get_untracked()); }>
                {rows}
                <div class="rd-row">{chips}</div>
                {move || {
                    let p = problems();
                    (!p.is_empty()).then(|| view! {
                        <p role="alert" class="blockers" data-testid="label-unknown">
                            {format!("{} : {}", tr("Champ inconnu"), p.join(", "))}
                        </p>
                    })
                }}
                <div class="rd-row">
                    <button type="submit" class="btn primary compact" data-testid="label-save"
                        disabled=move || busy.get() || unchanged() || !problems().is_empty()>
                        {tr("Appliquer")}</button>
                    <button type="button" class="btn compact" data-testid="label-reset"
                        disabled=move || busy.get()
                        on:click=move |_| lines.set(DEFAULT_LINES.iter().map(|s| s.to_string()).collect())>
                        {tr("Mod\u{e8}le par d\u{e9}faut")}</button>
                </div>
            </form>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="label-error">{e}</p> })}
        </section>
    }
}

/// The card wired to the desktop backend. `shared_busy` is the project-wide
/// busy flag: nothing is saved while a project opens or saves, and the
/// template is read again when that ends.
#[cfg(feature = "tauri")]
#[component]
pub fn LabelTemplateCard(#[prop(into)] shared_busy: Signal<bool>) -> impl IntoView {
    use crate::api::sf_call;
    let lines = RwSignal::new(
        DEFAULT_LINES
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>(),
    );
    let saved = RwSignal::new(lines.get_untracked());
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let own = RwSignal::new(true);
    Effect::new(move |_| {
        if shared_busy.get() {
            return;
        }
        own.set(true);
        leptos::task::spawn_local(async move {
            if let Ok(l) = sf_call::<Vec<String>>("ws_label_template", serde_json::json!({})).await
            {
                // An untouched draft follows the project; a typed one is kept.
                if lines.get_untracked() == saved.get_untracked() {
                    lines.set(l.clone());
                }
                saved.set(l);
            }
            own.set(false);
        });
    });
    let busy = Signal::derive(move || own.get() || shared_busy.get());
    let on_save = Callback::new(move |l: Vec<String>| {
        if shared_busy.get_untracked() {
            return;
        }
        own.set(true);
        leptos::task::spawn_local(async move {
            match sf_call::<Vec<String>>("ws_set_label_template", serde_json::json!({ "lines": l }))
                .await
            {
                Ok(done) => {
                    error.set(None);
                    lines.set(done.clone());
                    saved.set(done);
                }
                Err(e) => error.set(Some(e)),
            }
            own.set(false);
        });
    });
    view! { <LabelTemplateForm lines=lines saved=saved error=error busy=busy on_save=on_save /> }
}

/// Browser demo: no backend.
#[cfg(not(feature = "tauri"))]
#[component]
pub fn LabelTemplateCard(#[prop(into)] shared_busy: Signal<bool>) -> impl IntoView {
    let _ = shared_busy;
    ().into_view()
}
