//! Bottom tabs of the Cable Path workspace besides the cable schedule: pull
//! sheet lines, cable groups and statistics. Counts and ids only: every length
//! stays a core value and nothing here adds lengths up.

use crate::components::{RouteEntry, shows_resolved};
use crate::i18n::tr;
use leptos::prelude::*;

/// Which table the bottom panel shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BottomTab {
    /// Cables as clips against a length ruler (see `tracks_ui`).
    #[default]
    Tracks,
    Schedule,
    PullSheets,
    Groups,
    Statistics,
    /// Cables needed per department and category (ADR-0015).
    Needs,
}

impl BottomTab {
    pub const ALL: [BottomTab; 6] = [
        BottomTab::Tracks,
        BottomTab::Schedule,
        BottomTab::PullSheets,
        BottomTab::Groups,
        BottomTab::Statistics,
        BottomTab::Needs,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BottomTab::Tracks => tr("Pistes"),
            BottomTab::Schedule => tr("Takeoff c\u{e2}bles"),
            BottomTab::PullSheets => tr("Feuilles de tirage"),
            BottomTab::Groups => tr("Groupes de c\u{e2}bles"),
            BottomTab::Statistics => tr("Statistiques"),
            BottomTab::Needs => tr("Besoins en c\u{e2}bles"),
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            BottomTab::Tracks => "tracks",
            BottomTab::Schedule => "schedule",
            BottomTab::PullSheets => "pullsheets",
            BottomTab::Groups => "groups",
            BottomTab::Statistics => "stats",
            BottomTab::Needs => "needs",
        }
    }
}

/// Name shown for a cable without a family.
pub const NO_TYPE: &str = "Sans type";

/// Display name of a group: the "no type" bucket is translated, a cable type
/// is shown as typed.
pub(crate) fn group_label(name: &str) -> String {
    if name == NO_TYPE {
        tr(NO_TYPE).to_string()
    } else {
        name.to_string()
    }
}

/// One cable type with its counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TypeGroup {
    pub name: String,
    /// Route ids and whether each shows a resolved length.
    pub cables: Vec<(String, bool)>,
}

impl TypeGroup {
    pub fn resolved(&self) -> usize {
        self.cables.iter().filter(|(_, ok)| *ok).count()
    }
}

/// Cables grouped by family, families in alphabetical order, "Sans type"
/// last, cables in their list order.
pub fn group_by_type(entries: &[RouteEntry]) -> Vec<TypeGroup> {
    let mut groups: Vec<TypeGroup> = Vec::new();
    for e in entries {
        let name = e.cable_type.clone().unwrap_or_else(|| NO_TYPE.to_string());
        let item = (e.route_id.clone(), shows_resolved(&e.result));
        match groups.iter_mut().find(|g| g.name == name) {
            Some(g) => g.cables.push(item),
            None => groups.push(TypeGroup {
                name,
                cables: vec![item],
            }),
        }
    }
    groups.sort_by(|a, b| {
        (a.name == NO_TYPE, a.name.to_lowercase()).cmp(&(b.name == NO_TYPE, b.name.to_lowercase()))
    });
    groups
}

/// Pull sheet lines: entries that carry the sheet's own length text or are not
/// traced yet.
pub fn sheet_lines(entries: &[RouteEntry]) -> Vec<&RouteEntry> {
    entries
        .iter()
        .filter(|e| e.sheet_length.is_some() || !e.traced)
        .collect()
}

#[component]
pub fn PullSheetsTab(entries: Vec<RouteEntry>) -> impl IntoView {
    let lines = sheet_lines(&entries);
    if lines.is_empty() {
        return view! { <p class="muted small tk-empty" data-testid="tab-pullsheets-empty">{tr("Aucune ligne de feuille de tirage dans ce projet.")}</p> }.into_any();
    }
    let rows = lines
        .into_iter()
        .map(|e| {
            view! {
                <tr data-testid="sheet-line">
                    <td class="mono">{e.route_id.clone()}</td>
                    <td>{e.label.clone()}</td>
                    <td class="mono">{e.sheet_length.clone().unwrap_or_else(|| "\u{2014}".into())}</td>
                    <td>{if e.traced { tr("Trac\u{e9}") } else { tr("Non trac\u{e9}") }}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <table class="table" data-testid="tab-pullsheets">
            <thead><tr><th>{tr("ID")}</th><th>{tr("Libell\u{e9}")}</th><th>{tr("Longueur de la feuille")}</th><th>{tr("\u{c9}tat")}</th></tr></thead>
            <tbody>{rows}</tbody>
        </table>
    }
    .into_any()
}

#[component]
pub fn GroupsTab(entries: Vec<RouteEntry>) -> impl IntoView {
    let groups = group_by_type(&entries);
    if groups.is_empty() {
        return view! { <p class="muted small tk-empty">{tr("Aucun c\u{e2}ble.")}</p> }.into_any();
    }
    let items = groups
        .into_iter()
        .map(|g| {
            let ids = g
                .cables
                .iter()
                .map(|(id, _)| id.clone())
                .collect::<Vec<_>>()
                .join(", ");
            view! {
                <tr data-testid="group-row">
                    <td>{group_label(&g.name)}</td>
                    <td class="mono">{g.cables.len()}</td>
                    <td class="mono muted">{ids}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <table class="table" data-testid="tab-groups">
            <thead><tr><th>{tr("Type de c\u{e2}ble")}</th><th>{tr("C\u{e2}bles")}</th><th>{tr("ID")}</th></tr></thead>
            <tbody>{items}</tbody>
        </table>
    }
    .into_any()
}

#[component]
pub fn StatsTab(entries: Vec<RouteEntry>) -> impl IntoView {
    let groups = group_by_type(&entries);
    let traced = |g: &TypeGroup| {
        entries
            .iter()
            .filter(|e| e.traced && g.cables.iter().any(|(id, _)| *id == e.route_id))
            .count()
    };
    let total: usize = groups.iter().map(|g| g.cables.len()).sum();
    let resolved: usize = groups.iter().map(TypeGroup::resolved).sum();
    let rows = groups
        .iter()
        .map(|g| {
            view! {
                <tr data-testid="stat-row">
                    <td>{group_label(&g.name)}</td>
                    <td class="mono">{g.cables.len()}</td>
                    <td class="mono">{g.resolved()}</td>
                    <td class="mono">{g.cables.len() - g.resolved()}</td>
                    <td class="mono">{traced(g)}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <table class="table" data-testid="tab-stats">
            <thead><tr><th>{tr("Type de c\u{e2}ble")}</th><th>{tr("C\u{e2}bles")}</th><th>{tr("R\u{e9}solus")}</th><th>{tr("Non r\u{e9}solus")}</th><th>{tr("Trac\u{e9}s")}</th></tr></thead>
            <tbody>{rows}</tbody>
            <tfoot><tr data-testid="stat-total"><td>{tr("Total")}</td><td class="mono">{total}</td><td class="mono">{resolved}</td><td class="mono">{total - resolved}</td><td></td></tr></tfoot>
        </table>
    }
    .into_any()
}
