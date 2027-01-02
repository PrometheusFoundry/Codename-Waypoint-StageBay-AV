//! Equipment catalog of the Gear page: one browsable list of what can be added to the project,
//! the device models of the built-in library and the fixture types imported from GDTF files,
//! with a search box and a kind filter. One click adds the entry as a device with a fresh id.
//! Only StageBay's own library and the project's imports are listed: no outside catalog is
//! copied or fetched.

use crate::i18n::tr;
use cablepath_app_dto::equipment::EquipmentTypeDto;
use cablepath_gear::Gear;
use cablepath_library::{Category, gear_link};
use leptos::prelude::*;
use std::collections::BTreeMap;

/// Kind key of an imported equipment type in the filter.
pub const EQUIPMENT: &str = "equipment";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Library model id, or the equipment type id.
    pub id: String,
    pub library: bool,
    pub manufacturer: String,
    pub name: String,
    /// `cat_key` of the library category, or `EQUIPMENT`.
    pub kind: &'static str,
    /// Department key (one of `DEPARTMENTS`): from the kind, or the inventory guess.
    pub dept: &'static str,
    /// Fixed ports of a library model; 0 for an imported fixture type (no port list in GDTF).
    pub ports: usize,
}

pub fn cat_key(c: Category) -> &'static str {
    match c {
        Category::Source => "source",
        Category::Camera => "camera",
        Category::Switcher => "switcher",
        Category::Processor => "processor",
        Category::MediaServer => "media_server",
        Category::Display => "display",
        Category::Projector => "projector",
        Category::LedProcessor => "led_processor",
        Category::Network => "network",
        Category::Converter => "converter",
        Category::Recorder => "recorder",
        Category::Generic => "generic",
        Category::LedIntegration => "led_integration",
        Category::LedPanel => "led_panel",
        Category::Control => "control",
        Category::Matrix => "matrix",
        Category::Sync => "sync",
        Category::FrameSync => "frame_sync",
        Category::Distribution => "distribution",
        Category::Audio => "audio",
        Category::Extender => "extender",
        Category::Screen => "screen",
        Category::Kvm => "kvm",
        Category::Power => "power",
        Category::Lighting => "lighting",
        Category::CameraControl => "camera_control",
        Category::RackAccessory => "rack_accessory",
    }
}

pub fn kind_label(k: &str) -> &'static str {
    match k {
        "source" => tr("Source"),
        "camera" => tr("Cam\u{e9}ra"),
        "switcher" => tr("M\u{e9}langeur vid\u{e9}o"),
        "processor" => tr("Processeur"),
        "media_server" => tr("Serveur m\u{e9}dia"),
        "display" => tr("Afficheur"),
        "projector" => tr("Projecteur vid\u{e9}o"),
        "led_processor" => tr("Processeur LED"),
        "network" => tr("R\u{e9}seau"),
        "converter" => tr("Convertisseur"),
        "recorder" => tr("Enregistreur"),
        "generic" => tr("G\u{e9}n\u{e9}rique"),
        "led_integration" => tr("Int\u{e9}gration LED"),
        "led_panel" => tr("Panneau LED"),
        "control" => tr("Contr\u{f4}le"),
        "matrix" => tr("Matrice"),
        "sync" => tr("Synchro"),
        "frame_sync" => tr("Frame sync"),
        "distribution" => tr("Distribution"),
        "audio" => tr("Audio"),
        "extender" => tr("Extender"),
        "screen" => tr("\u{c9}cran de projection"),
        "kvm" => tr("KVM"),
        "power" => tr("Alimentation"),
        "lighting" => tr("\u{c9}clairage"),
        "camera_control" => tr("Contr\u{f4}le cam\u{e9}ra"),
        "rack_accessory" => tr("Accessoire rack"),
        _ => tr("Projecteurs import\u{e9}s (GDTF)"),
    }
}

/// Department keys in palette order.
pub const DEPARTMENTS: [&str; 8] = [
    "video", "led", "audio", "lighting", "network", "power", "control", "other",
];

/// The department of an entry kind (a `cat_key` or `EQUIPMENT`). There is no rigging
/// department yet: the library holds no rigging hardware, only the rigging calculator.
pub fn dept_of(kind: &str) -> &'static str {
    match kind {
        "source" | "camera" | "switcher" | "processor" | "media_server" | "display"
        | "projector" | "converter" | "recorder" | "matrix" | "frame_sync" | "distribution"
        | "extender" | "screen" | "kvm" => "video",
        "led_processor" | "led_integration" | "led_panel" => "led",
        "audio" => "audio",
        "lighting" | EQUIPMENT => "lighting",
        "network" => "network",
        "power" => "power",
        "control" | "sync" | "camera_control" => "control",
        _ => "other",
    }
}

pub fn dept_label(d: &str) -> &'static str {
    match d {
        "video" => tr("Vid\u{e9}o"),
        "led" => tr("LED"),
        "audio" => tr("Audio"),
        "lighting" => tr("\u{c9}clairage"),
        "network" => tr("R\u{e9}seau"),
        "power" => tr("Alimentation"),
        "control" => tr("Contr\u{f4}le et synchro"),
        _ => tr("Autres"),
    }
}

/// The entries of `all` matching `query` and `dept` (empty = all), grouped by department in
/// palette order; empty departments are left out.
pub fn grouped<'a>(all: &'a [Entry], query: &str, dept: &str) -> Vec<(&'static str, Vec<&'a Entry>)> {
    let shown = filter(all, query, "");
    DEPARTMENTS
        .iter()
        .filter(|d| dept.is_empty() || dept == **d)
        .filter_map(|d| {
            let rows: Vec<&Entry> = shown.iter().copied().filter(|e| e.dept == *d).collect();
            (!rows.is_empty()).then_some((*d, rows))
        })
        .collect()
}

/// Every entry: the library models, then the imported fixture types.
pub fn entries(equipment: &[EquipmentTypeDto]) -> Vec<Entry> {
    let mut out: Vec<Entry> = gear_link::models()
        .into_iter()
        .map(|m| Entry {
            id: m.id,
            library: true,
            manufacturer: m.manufacturer,
            name: m.name,
            kind: cat_key(m.category),
            dept: dept_of(cat_key(m.category)),
            ports: m.ports.len(),
        })
        .collect();
    out.extend(equipment.iter().map(|t| Entry {
        id: t.id.clone(),
        library: false,
        manufacturer: t.manufacturer.clone(),
        name: t.name.clone(),
        kind: EQUIPMENT,
        dept: DEPARTMENTS
            .iter()
            .copied()
            .find(|d| *d == t.department)
            .unwrap_or_else(|| dept_of(EQUIPMENT)),
        ports: 0,
    }));
    out
}

/// Entries whose manufacturer or name contains `query` (ignoring case) and that are of `kind`
/// (empty = every kind). Order is kept.
pub fn filter<'a>(all: &'a [Entry], query: &str, kind: &str) -> Vec<&'a Entry> {
    let q = query.trim().to_lowercase();
    all.iter()
        .filter(|e| kind.is_empty() || e.kind == kind)
        .filter(|e| {
            q.is_empty()
                || e.manufacturer.to_lowercase().contains(&q)
                || e.name.to_lowercase().contains(&q)
        })
        .collect()
}

/// A device id not yet used in `gear`: letters and digits of the name (at most 8, upper case),
/// then `-1`, `-2`, ...
pub fn fresh_id(gear: &Gear, name: &str) -> String {
    let base: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(8)
        .collect::<String>()
        .to_uppercase();
    let base = if base.is_empty() {
        "DEV".to_string()
    } else {
        base
    };
    (1..)
        .map(|n| format!("{base}-{n}"))
        .find(|id| gear.item(id).is_none())
        .expect("an unused id exists")
}

/// Add an entry to the gear document as a device with a fresh id; returns that id. A library
/// model brings its ports; an imported fixture type is added without ports (GDTF has none to
/// give), with its maker and name filled in.
pub fn add(gear: &mut Gear, e: &Entry) -> Result<String, String> {
    let id = fresh_id(gear, &e.name);
    if e.library {
        // A model that ships with cards is added as shipped; cards can still be changed in the
        // "Ajouter un appareil" form before placing.
        let cards = gear_link::models()
            .iter()
            .find(|m| m.id == e.id)
            .map(|m| cablepath_library::default_config(m).cards)
            .unwrap_or_default();
        gear_link::place_device(gear, &id, &e.name, &e.id, cards, None)?;
    } else {
        gear.add_item(&id, &e.name)?;
        if let Some(i) = gear.items.iter_mut().find(|i| i.id == id) {
            i.mfr = e.manufacturer.clone();
            i.model = e.name.clone();
        }
    }
    Ok(id)
}

#[component]
pub fn GearCatalog(
    equipment: Signal<Vec<EquipmentTypeDto>>,
    on_add: Callback<Entry>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let kind = RwSignal::new(String::new());
    view! {
        <div class="concept-rows" data-testid="gear-catalog">
            <input class="field" placeholder=tr("Chercher dans le catalogue") aria-label=tr("Chercher dans le catalogue")
                data-testid="gear-cat-search" prop:value=move || query.get() on:input=move |e| query.set(event_target_value(&e)) />
            {move || {
                let all = entries(&equipment.get());
                let mut kinds: Vec<&'static str> = all.iter().map(|e| e.kind).collect();
                kinds.sort_unstable();
                kinds.dedup();
                let shown = filter(&all, &query.get(), &kind.get()).into_iter().cloned().collect::<Vec<_>>();
                let n = shown.len();
                view! {
                    <select class="field" aria-label=tr("Type") data-testid="gear-cat-kind"
                        on:change=move |e| kind.set(event_target_value(&e))>
                        <option value="">{tr("Tous les types")}</option>
                        {kinds.into_iter().map(|k| view! { <option value=k>{kind_label(k)}</option> }).collect_view()}
                    </select>
                    <p class="muted small" data-testid="gear-cat-count">{n}{tr(" entr\u{e9}e(s)")}</p>
                    <ul class="list-plain gear-catalog-list">
                        {shown.into_iter().map(|e| {
                            let label = if e.manufacturer.is_empty() { e.name.clone() } else { format!("{} \u{b7} {}", e.manufacturer, e.name) };
                            let ports = if e.library { format!("{} {}", e.ports, tr("ports")) } else { tr("sans port").to_string() };
                            let add = e.clone();
                            view! {
                                <li class="row" data-testid="gear-cat-row">
                                    <span class="grow">{label}<span class="muted small">{kind_label(e.kind)}{" \u{b7} "}{ports}</span></span>
                                    <button type="button" class="btn compact" data-testid="gear-cat-add"
                                        on:click=move |_| on_add.run(add.clone())>{tr("Ajouter")}</button>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }
            }}
        </div>
    }
}
