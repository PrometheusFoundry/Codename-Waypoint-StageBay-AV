//! The System Design page: the signal-flow editor of the open project.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use leptos::prelude::*;

/// Devices, links and their limits when a project is open; otherwise the way to one.
#[component]
pub fn SystemDesign(ctl: Option<ProjectCtl>) -> impl IntoView {
    view! {
        <div class="page" data-testid="section-systemdesign">
            <div class="page-head"><h2>{tr("Conception du syst\u{e8}me")}</h2></div>
            {match ctl {
                Some(ctl) => view! { <crate::signal_ui::SignalFlow ctl=ctl /> }.into_any(),
                None => view! { <crate::components::NeedProject text=tr("Ouvrez un projet pour concevoir son flux de signal.") testid="sd-no-project" /> }.into_any(),
            }}
        </div>
    }
}
