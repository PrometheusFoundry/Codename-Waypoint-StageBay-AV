//! Label template editor for the LED wall page: duplicate a built-in template, then edit its size,
//! background and elements (position, text, font, colours). Built-in templates are never changed.
//! Custom templates live in `LedProject::label_templates`; sizes are typed in millimetres.

use crate::i18n::tr;
use crate::ledwall_ui::edit;
use crate::project_ui::ProjectCtl;
use cablepath_ledwall::LedProject;
use cablepath_ledwall::labels::{
    self, LabelAlign, LabelColor, LabelElement, LabelShape, LabelTemplate,
};
use cablepath_ledwall::lengths::CableMedium;
use leptos::prelude::*;

fn fmt_mm(um: i64) -> String {
    let t = format!("{:.2}", um as f64 / 1000.0);
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn parse_mm(s: &str) -> Option<i64> {
    s.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && v.abs() < 5_000.0)
        .map(|v| (v * 1000.0).round() as i64)
}

fn shape_name(s: LabelShape) -> String {
    match s {
        LabelShape::Rect => tr("Rectangle"),
        LabelShape::Ellipse => tr("Ellipse"),
        LabelShape::Text => tr("Texte"),
        LabelShape::Image => tr("Image"),
        LabelShape::Line => tr("Ligne"),
        LabelShape::Logo => tr("Logo"),
    }
    .to_string()
}

fn kind_label(i: usize) -> String {
    match i {
        0 => tr("Aucune"),
        1 => tr("Fixe"),
        2 => tr("Couleur du mur"),
        3 => tr("Seconde couleur du mur"),
        4 => tr("Couleur du circuit"),
        5 => tr("Couleur de la source"),
        6 => tr("Phase"),
        7 => tr("C\u{153}ur de fibre"),
        _ => tr("Contraste"),
    }
    .to_string()
}

fn hex_of(c: &LabelColor) -> String {
    match c {
        LabelColor::Fixed(h) => h.clone(),
        _ => "000000".into(),
    }
}

/// Reads the picture chosen in a file field and hands it on; a file a label cannot hold is
/// refused with a sentence.
fn read_picture(
    ev: leptos::ev::Event,
    note: RwSignal<Option<String>>,
    then: impl FnOnce(Vec<u8>) + 'static,
) {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        use leptos::wasm_bindgen::JsCast;
        let input = event_target::<leptos::web_sys::HtmlInputElement>(&ev);
        let file = input.files().and_then(|f| f.get(0));
        // Cleared so that choosing the same file again is a change.
        input.set_value("");
        let Some(file) = file else { return };
        let refused = |e: labels::ImageError| {
            Some(match e {
                labels::ImageError::NotPng => {
                    tr("Image refus\u{e9}e : seuls les fichiers PNG sont accept\u{e9}s.")
                        .to_string()
                }
                labels::ImageError::TooLarge => {
                    tr("Image refus\u{e9}e : 256 Ko et 1 000 000 de pixels au maximum.").to_string()
                }
            })
        };
        if file.size() > labels::MAX_IMAGE_BYTES as f64 {
            note.set(refused(labels::ImageError::TooLarge));
            return;
        }
        let file: leptos::web_sys::Blob = file.unchecked_into();
        leptos::task::spawn_local(async move {
            let Ok(buffer) = wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await else {
                note.set(Some(
                    tr("Fichier illisible par la fen\u{ea}tre.").to_string(),
                ));
                return;
            };
            let bytes = js_sys::Uint8Array::new(&buffer).to_vec();
            match labels::check_image(&bytes) {
                Ok(_) => {
                    note.set(None);
                    then(bytes);
                }
                Err(e) => note.set(refused(e)),
            }
        });
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    {
        let _ = (ev, note, then);
    }
}

/// One colour control: a kind menu and, for a fixed colour, a hex field.
fn color_ctl(
    label: String,
    id: String,
    cur: LabelColor,
    on: impl Fn(LabelColor) + Copy + 'static,
) -> impl IntoView {
    let kind = cur.kind_index();
    let hex = hex_of(&cur);
    let opts = (0..LabelColor::KIND_NAMES.len())
        .map(|i| view! { <option value=i.to_string() selected=i == kind>{kind_label(i)}</option> })
        .collect_view();
    let hex2 = hex.clone();
    view! {
        <div class="concept-row"><span class="grow">{label}</span>
            <select class="field" data-testid=format!("{id}-kind")
                on:change=move |e| { if let Ok(i) = event_target_value(&e).parse::<usize>() { on(LabelColor::from_kind(i, &hex2)); } }>{opts}</select>
            {(kind == 1).then(|| view! {
                <input class="field mono" maxlength="6" data-testid=format!("{id}-hex") prop:value=hex.clone()
                    on:change=move |e| on(LabelColor::from_kind(1, &event_target_value(&e))) />
            })}
        </div>
    }
}

fn upd(
    ctl: ProjectCtl,
    parsed: Memo<Option<Result<LedProject, String>>>,
    ti: usize,
    f: impl FnOnce(&mut LabelTemplate),
) {
    edit(ctl, parsed, |p| {
        if let Some(t) = p.label_templates.get_mut(ti) {
            f(t);
        }
    });
}

fn upd_el(
    ctl: ProjectCtl,
    parsed: Memo<Option<Result<LedProject, String>>>,
    ti: usize,
    ei: usize,
    f: impl FnOnce(&mut LabelElement),
) {
    upd(ctl, parsed, ti, |t| {
        if let Some(e) = t.elements.get_mut(ei) {
            f(e);
        }
    });
}

/// The editor for the template picked in the Labels tab (`tpl` indexes built-ins, then custom ones).
#[component]
pub fn LabelEditor(
    ctl: ProjectCtl,
    parsed: Memo<Option<Result<LedProject, String>>>,
    tpl: RwSignal<usize>,
    el: RwSignal<usize>,
) -> impl IntoView {
    let note = RwSignal::new(None::<String>);
    move || {
        crate::keep_focus::keep_focus();
        let Some(Ok(p)) = parsed.get() else {
            return ().into_any();
        };
        let all = {
            let mut v = labels::built_ins();
            v.extend(p.label_templates.iter().cloned());
            v
        };
        let nb = labels::built_ins().len();
        let idx = tpl.get().min(all.len().saturating_sub(1));
        let Some(cur) = all.get(idx).cloned() else {
            return ().into_any();
        };
        if idx < nb {
            // Built-ins stay as shipped: editing starts from a copy.
            let dup = move |_| {
                let src = cur.clone();
                edit(ctl, parsed, |p| {
                    let id = LabelTemplate::next_custom_id(&p.label_templates);
                    let name = format!("{} ({})", src.name, tr("copie"));
                    p.label_templates.push(src.duplicate(&id, &name));
                });
                if let Some(Ok(p)) = parsed.get_untracked() {
                    tpl.set(nb + p.label_templates.len());
                }
                el.set(0);
            };
            return view! {
                <div class="concept-row" data-testid="led-label-builtin">
                    <span class="grow muted small">{tr("Mod\u{e8}le int\u{e9}gr\u{e9} : non modifiable.")}</span>
                    <button type="button" class="btn" data-testid="led-label-dup" on:click=dup>{tr("Dupliquer pour modifier")}</button>
                </div> }
            .into_any();
        }
        let ti = idx - nb;
        let t = cur;
        let ei = el.get().min(t.elements.len().saturating_sub(1));
        let list = t
            .elements
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let label = format!("{}. {} {}", i + 1, shape_name(e.shape), e.text.chars().take(24).collect::<String>());
                view! { <button type="button" class="nav-row" data-testid=format!("led-lel-{i}") aria-current=(i == ei).then_some("true")
                    on:click=move |_| el.set(i)>{label}</button> }
            })
            .collect_view();
        let add = move |shape: LabelShape| {
            move |_| {
                let mut n = 0;
                upd(ctl, parsed, ti, |t| {
                    let (w, h) = (t.width, t.height);
                    let mut e = LabelElement::new(shape, w / 10, h / 10, w * 8 / 10, h * 3 / 10);
                    if shape == LabelShape::Text {
                        e.text = "{wall}".into();
                    }
                    if matches!(shape, LabelShape::Rect | LabelShape::Ellipse) {
                        e.fill = LabelColor::Screen;
                    }
                    if shape == LabelShape::Line {
                        e.stroke = LabelColor::black();
                    }
                    t.elements.push(e);
                    n = t.elements.len() - 1;
                });
                el.set(n);
            }
        };
        // Which cables the template prints; unticking the last one is ignored (none means all).
        let printed = labels::Filter::for_template(&t).media;
        let media = [
            CableMedium::Cat,
            CableMedium::Backfeed,
            CableMedium::Fiber,
            CableMedium::FiberBackup,
            CableMedium::Trunk,
            CableMedium::Power,
            CableMedium::Socapex,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, m)| {
            let on = printed.contains(&m);
            let mut next = printed.clone();
            view! { <label><input type="checkbox" data-testid=format!("led-lt-media-{i}") prop:checked=on
                on:change=move |ev| {
                    if event_target_checked(&ev) { next.insert(m); } else { next.remove(&m); }
                    let list: Vec<CableMedium> = next.iter().copied().collect();
                    upd(ctl, parsed, ti, |t| if !list.is_empty() { t.media = list; });
                } /> {labels::medium_name(m, crate::ledwall_ui::text_lang())}</label> }
        })
        .collect_view();
        let has_logo = p.label_logo.is_some();
        let add_picture = move |ev: leptos::ev::Event| {
            read_picture(ev, note, move |png| {
                let mut n = 0;
                upd(ctl, parsed, ti, |t| {
                    let (w, h) = (t.width, t.height);
                    let mut e = LabelElement::new(
                        LabelShape::Image,
                        w / 10,
                        h / 10,
                        w * 8 / 10,
                        h * 6 / 10,
                    );
                    e.image = Some(png);
                    t.elements.push(e);
                    n = t.elements.len() - 1;
                });
                el.set(n);
            })
        };
        let set_logo = move |ev: leptos::ev::Event| {
            read_picture(ev, note, move |png| {
                edit(ctl, parsed, |p| p.label_logo = Some(png))
            })
        };
        let name = t.name.clone();
        let bg = t.background.clone();
        let (w, h, copies) = (t.width, t.height, t.copies);
        let editor = t.elements.get(ei).cloned().map(|e| {
            let is_text = matches!(e.shape, LabelShape::Text | LabelShape::Logo);
            let is_picture = e.shape == LabelShape::Image;
            let mm_field = |key: &'static str, name: String, v: i64, set: fn(&mut LabelElement, i64)| {
                view! { <label class="concept-row"><span class="grow">{name}</span>
                    <input class="field" inputmode="decimal" data-testid=format!("led-le-{key}") prop:value=fmt_mm(v)
                        on:change=move |ev| { if let Some(n) = parse_mm(&event_target_value(&ev)) { upd_el(ctl, parsed, ti, ei, |e| set(e, n)); } } /></label> }
            };
            let align = [(LabelAlign::Left, tr("Gauche")), (LabelAlign::Center, tr("Centre")), (LabelAlign::Right, tr("Droite"))]
                .into_iter()
                .enumerate()
                .map(|(i, (a, n))| view! { <option value=i.to_string() selected=a == e.align>{n.to_string()}</option> })
                .collect_view();
            let (bold, mono, shrink) = (e.bold, e.mono, e.shrink);
            let text = e.text.clone();
            view! {
                <div class="concept-rows" data-testid="led-label-element">
                    {mm_field("x", tr("X (mm)").to_string(), e.x, |e, n| e.x = n)}
                    {mm_field("y", tr("Y (mm)").to_string(), e.y, |e, n| e.y = n)}
                    {mm_field("w", tr("Largeur (mm)").to_string(), e.w, |e, n| e.w = n.max(0))}
                    {mm_field("h", tr("Hauteur (mm)").to_string(), e.h, |e, n| e.h = n.max(0))}
                    <label class="concept-row"><span class="grow">{tr("Rotation (\u{b0})")}</span>
                        <input class="field" inputmode="decimal" data-testid="led-le-rot" prop:value=format!("{}", f64::from(e.rotation_mdeg) / 1000.0)
                            on:change=move |ev| { if let Ok(v) = event_target_value(&ev).trim().replace(',', ".").parse::<f64>() { let m = (v.clamp(-360.0, 360.0) * 1000.0).round() as i32; upd_el(ctl, parsed, ti, ei, |e| e.rotation_mdeg = m); } } /></label>
                    {is_text.then(|| view! {
                        <label class="concept-row"><span class="grow">{tr("Texte (champs : {wall}, {port}, {length}\u{2026})")}</span>
                            <input class="field mono" data-testid="led-le-text" prop:value=text.clone()
                                on:change=move |ev| { let v = event_target_value(&ev); upd_el(ctl, parsed, ti, ei, |e| e.text = v); } /></label>
                        <label class="concept-row"><span class="grow">{tr("Corps (pt)")}</span>
                            <input class="field" inputmode="decimal" data-testid="led-le-font" prop:value=format!("{}", f64::from(e.font_dpt) / 10.0)
                                on:change=move |ev| { if let Ok(v) = event_target_value(&ev).trim().replace(',', ".").parse::<f64>() { let d = (v.clamp(1.0, 400.0) * 10.0).round() as u32; upd_el(ctl, parsed, ti, ei, |e| e.font_dpt = d); } } /></label>
                        <div class="concept-row">
                            <label><input type="checkbox" data-testid="led-le-bold" prop:checked=bold on:change=move |ev| { let on = event_target_checked(&ev); upd_el(ctl, parsed, ti, ei, |e| e.bold = on); } /> {tr("Gras")}</label>
                            <label><input type="checkbox" data-testid="led-le-mono" prop:checked=mono on:change=move |ev| { let on = event_target_checked(&ev); upd_el(ctl, parsed, ti, ei, |e| e.mono = on); } /> {tr("Chasse fixe")}</label>
                            <label><input type="checkbox" data-testid="led-le-shrink" prop:checked=shrink on:change=move |ev| { let on = event_target_checked(&ev); upd_el(ctl, parsed, ti, ei, |e| e.shrink = on); } /> {tr("R\u{e9}duire pour tenir")}</label>
                        </div>
                        {color_ctl(tr("Couleur du texte").to_string(), "led-le-tcolor".into(), e.text_color.clone(), move |c| upd_el(ctl, parsed, ti, ei, |e| e.text_color = c))}
                    })}
                    {(is_text || is_picture).then(|| view! {
                        <label class="concept-row"><span class="grow">{tr("Alignement")}</span>
                            <select class="field" data-testid="led-le-align"
                                on:change=move |ev| { let a = match event_target_value(&ev).as_str() { "0" => LabelAlign::Left, "2" => LabelAlign::Right, _ => LabelAlign::Center }; upd_el(ctl, parsed, ti, ei, |e| e.align = a); }>{align}</select></label>
                    })}
                    {color_ctl(tr("Remplissage").to_string(), "led-le-fill".into(), e.fill.clone(), move |c| upd_el(ctl, parsed, ti, ei, |e| e.fill = c))}
                    {color_ctl(tr("Contour").to_string(), "led-le-stroke".into(), e.stroke.clone(), move |c| upd_el(ctl, parsed, ti, ei, |e| e.stroke = c))}
                    <div class="concept-row">
                        <button type="button" class="btn" data-testid="led-le-front" on:click=move |_| { let mut n = ei; upd(ctl, parsed, ti, |t| n = t.move_element(ei, true)); el.set(n); }>{tr("Avancer")}</button>
                        <button type="button" class="btn" data-testid="led-le-back" on:click=move |_| { let mut n = ei; upd(ctl, parsed, ti, |t| n = t.move_element(ei, false)); el.set(n); }>{tr("Reculer")}</button>
                        <button type="button" class="btn" data-testid="led-le-del" on:click=move |_| { upd(ctl, parsed, ti, |t| if ei < t.elements.len() { t.elements.remove(ei); }); el.set(ei.saturating_sub(1)); }>{tr("Retirer l\u{2019}\u{e9}l\u{e9}ment")}</button>
                    </div>
                </div>
            }
        });
        view! {
            <div class="concept-rows" data-testid="led-label-editor">
                <label class="concept-row"><span class="grow">{tr("Nom du mod\u{e8}le")}</span>
                    <input class="field" data-testid="led-lt-name" prop:value=name
                        on:change=move |ev| { let v = event_target_value(&ev); if !v.trim().is_empty() { upd(ctl, parsed, ti, |t| t.name = v.trim().to_string()); } } /></label>
                <div class="concept-row"><span class="grow">{tr("Taille de l\u{2019}\u{e9}tiquette (mm)")}</span>
                    <input class="field" inputmode="decimal" data-testid="led-lt-w" aria-label=tr("Largeur") prop:value=fmt_mm(w)
                        on:change=move |ev| { if let Some(n) = parse_mm(&event_target_value(&ev)).filter(|n| *n > 0) { upd(ctl, parsed, ti, |t| t.width = n); } } />
                    <input class="field" inputmode="decimal" data-testid="led-lt-h" aria-label=tr("Hauteur") prop:value=fmt_mm(h)
                        on:change=move |ev| { if let Some(n) = parse_mm(&event_target_value(&ev)).filter(|n| *n > 0) { upd(ctl, parsed, ti, |t| t.height = n); } } /></div>
                <label class="concept-row"><span class="grow">{tr("Copies par c\u{e2}ble")}</span>
                    <input class="field" inputmode="numeric" data-testid="led-lt-copies" prop:value=copies.to_string()
                        on:change=move |ev| { if let Ok(n) = event_target_value(&ev).trim().parse::<u32>() { upd(ctl, parsed, ti, |t| t.copies = n.clamp(1, 20)); } } /></label>
                <div class="concept-row" data-testid="led-lt-media"><span class="grow">{tr("C\u{e2}bles imprim\u{e9}s")}</span></div>
                <div class="concept-row led-media">{media}</div>
                <label class="concept-row"><span class="grow">{tr("Logo de l\u{2019}entreprise (PNG)")}</span>
                    <input type="file" accept="image/png" data-testid="led-lt-logo" on:change=set_logo /></label>
                {has_logo.then(|| view! {
                    <div class="concept-row"><span class="grow muted small">{tr("Un logo est enregistr\u{e9} dans le projet.")}</span>
                        <button type="button" class="btn" data-testid="led-lt-logo-del" on:click=move |_| edit(ctl, parsed, |p| p.label_logo = None)>{tr("Retirer le logo")}</button></div>
                })}
                {color_ctl(tr("Fond").to_string(), "led-lt-bg".into(), bg, move |c| upd(ctl, parsed, ti, |t| t.background = c))}
                <div class="led-els" data-testid="led-lel-list">{list}</div>
                <div class="concept-row">
                    <button type="button" class="btn" data-testid="led-le-add-text" on:click=add(LabelShape::Text)>{tr("+ Texte")}</button>
                    <button type="button" class="btn" data-testid="led-le-add-rect" on:click=add(LabelShape::Rect)>{tr("+ Rectangle")}</button>
                    <button type="button" class="btn" data-testid="led-le-add-ellipse" on:click=add(LabelShape::Ellipse)>{tr("+ Ellipse")}</button>
                    <button type="button" class="btn" data-testid="led-le-add-line" on:click=add(LabelShape::Line)>{tr("+ Ligne")}</button>
                    <button type="button" class="btn" data-testid="led-le-add-logo" on:click=add(LabelShape::Logo)>{tr("+ Logo")}</button>
                    <label class="btn">{tr("+ Image (PNG)")}<input type="file" accept="image/png" hidden data-testid="led-le-add-image" on:change=add_picture /></label>
                    <button type="button" class="btn" data-testid="led-lt-del"
                        on:click=move |_| { edit(ctl, parsed, |p| if ti < p.label_templates.len() { p.label_templates.remove(ti); }); tpl.set(0); el.set(0); }>{tr("Supprimer le mod\u{e8}le")}</button>
                </div>
                {move || note.get().map(|n| view! { <p role="alert" class="blockers" data-testid="led-lt-note">{n}</p> })}
                {editor}
            </div>
        }
        .into_any()
    }
}
