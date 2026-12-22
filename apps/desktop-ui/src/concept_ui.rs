//! Workspaces from the master UI prompt that have no engine behind them yet
//! (Video & LED, Media Server, Audio, Network, Documentation) and the System
//! Design shell. Each has its own layout (lists left, working area centre,
//! inspector right, tabs below) with labelled "à venir" panels. No numbers,
//! devices or signals are drawn: nothing here pretends to be data.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use crate::workspace_state::Section;
use leptos::prelude::*;

fn concept_pane(
    title: &'static str,
    class: &'static str,
    items: Vec<&'static str>,
) -> impl IntoView {
    let rows = items
        .into_iter()
        .map(|i| view! { <li><span class="grow">{i}</span><span class="chip concept mini">{tr("\u{e0} venir")}</span></li> })
        .collect_view();
    view! {
        <section class=format!("cw-pane {class}") aria-label=title>
            <div class="pane-head"><h2>{title}</h2></div>
            <ul class="cw-list">{rows}</ul>
        </section>
    }
}

fn centre_pane(title: &'static str, note: &'static str) -> impl IntoView {
    view! {
        <section class="cw-pane cw-centre" aria-label=title>
            <div class="pane-head"><h2>{title}</h2><span class="chip concept mini">{tr("Concept \u{b7} non construit")}</span></div>
            <div class="cw-canvas"><p class="muted">{note}</p></div>
        </section>
    }
}

fn tabs_pane(tabs: Vec<&'static str>) -> impl IntoView {
    let t = tabs
        .into_iter()
        .enumerate()
        .map(|(i, l)| view! { <button type="button" class="cw-tab" aria-pressed=if i == 0 { "true" } else { "false" } disabled=true>{l}</button> })
        .collect_view();
    view! { <div class="cw-tabs" role="tablist">{t}</div> }
}

/// The layout of one concept workspace.
#[component]
pub fn ConceptWorkspace(section: Section) -> impl IntoView {
    let (testid, left, centre, right, tabs) = match section {
        Section::VideoLed => (
            "section-videoled",
            concept_pane(
                tr("\u{c9}quipement et \u{e9}crans"),
                "cw-left",
                vec![
                    tr("Murs LED"),
                    tr("Processeurs"),
                    tr("Projecteurs"),
                    tr("Canevas"),
                ],
            ),
            centre_pane(
                tr("Visualisation"),
                tr("Conception du mur LED, cartographie des pixels et projection : \u{e0} venir."),
            ),
            concept_pane(
                tr("Inspecteur"),
                "cw-right",
                vec![
                    tr("Panneau LED"),
                    tr("Pas de pixel"),
                    tr("Processeur"),
                    tr("Sorties"),
                ],
            ),
            vec![tr("\u{c9}crans"), tr("Cartographie"), tr("Sorties")],
        ),
        Section::MediaServer => (
            "section-mediaserver",
            concept_pane(
                tr("Biblioth\u{e8}que de m\u{e9}dias"),
                "cw-left",
                vec![
                    tr("Vid\u{e9}os"),
                    tr("Images"),
                    tr("Audio"),
                    tr("Contenu LED"),
                ],
            ),
            centre_pane(
                tr("Composition"),
                tr("Lecture et composition visuelle : \u{e0} venir."),
            ),
            concept_pane(
                tr("Inspecteur"),
                "cw-right",
                vec![tr("Clip"), tr("Calque"), tr("Effets")],
            ),
            vec![
                tr("M\u{e9}dias"),
                tr("Effets"),
                tr("Calques"),
                tr("Composition"),
                tr("Mappage"),
                tr("Sorties"),
            ],
        ),
        Section::Audio => (
            "section-audio",
            concept_pane(
                tr("Console"),
                "cw-left",
                vec![
                    tr("Connexion \u{e0} la console"),
                    tr("Sc\u{e8}nes"),
                    tr("Groupes DCA"),
                ],
            ),
            centre_pane(
                tr("Tranches de console"),
                tr("Faders, mutes, solos et indicateurs : \u{e0} venir."),
            ),
            concept_pane(
                tr("Inspecteur"),
                "cw-right",
                vec![
                    tr("\u{c9}galiseur"),
                    tr("Dynamique"),
                    tr("Envois"),
                    tr("Bus"),
                ],
            ),
            vec![tr("Mixeur"), tr("Indicateurs"), tr("RTA")],
        ),
        Section::Network => (
            "section-network",
            concept_pane(
                tr("Appareils r\u{e9}seau"),
                "cw-left",
                vec![tr("Commutateurs"), tr("Interfaces Dante"), tr("Serveurs")],
            ),
            centre_pane(
                tr("Topologie"),
                tr("Plan d'adressage et topologie du r\u{e9}seau : \u{e0} venir."),
            ),
            concept_pane(
                tr("Inspecteur"),
                "cw-right",
                vec![tr("Adresse IP"), tr("VLAN"), tr("Ports")],
            ),
            vec![tr("Appareils"), tr("Adresses"), tr("\u{c9}tat")],
        ),
        _ => (
            "section-documentation",
            concept_pane(
                tr("Documents"),
                "cw-left",
                vec![tr("Plans"), tr("Fiches techniques"), tr("Rapports")],
            ),
            centre_pane(
                tr("Aper\u{e7}u"),
                tr("Documents et mod\u{e8}les : \u{e0} venir. Exports actuels : Livraison."),
            ),
            concept_pane(
                tr("Propri\u{e9}t\u{e9}s"),
                "cw-right",
                vec![tr("Titre"), tr("R\u{e9}vision"), tr("Format")],
            ),
            vec![tr("Documents"), tr("Mod\u{e8}les")],
        ),
    };
    view! {
        <div class="concept-ws" data-testid=testid>
            {left}{centre}{right}
            <div class="cw-bottom">{tabs_pane(tabs)}</div>
        </div>
    }
}

/// System Design: the signal-flow editor that already exists (devices, links,
/// limits) when a project is open; otherwise a labelled placeholder.
#[component]
pub fn SystemDesign(ctl: Option<ProjectCtl>) -> impl IntoView {
    view! {
        <div class="page" data-testid="section-systemdesign">
            <div class="page-head"><h2>{tr("Conception du syst\u{e8}me")}</h2></div>
            {match ctl {
                Some(ctl) => view! { <crate::signal_ui::SignalFlowCard ctl=ctl /> }.into_any(),
                None => view! { <crate::components::NeedProject text=tr("Ouvrez un projet pour concevoir son flux de signal.") testid="sd-no-project" /> }.into_any(),
            }}
        </div>
    }
}
