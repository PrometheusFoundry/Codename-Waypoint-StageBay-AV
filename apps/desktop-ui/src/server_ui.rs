//! Media servers on the Cues page (ADR-0014, slice S): pure list editing for
//! the server panel and for cues that drive servers. No clock, no network, no
//! window: the panel itself calls `servernet` through the show runner.

use cablepath_app_dto::showcontrol as sc;
use cablepath_app_dto::{BrowseElementDto, CueDto, CueListDto, ItemOutcomeDto, ServerDto};
use cablepath_showctl::servers::{Action, Item, ServerKind};

/// Smallest `srv-N` not used by a server of the list.
pub fn next_server_id(l: &CueListDto) -> String {
    let n = l
        .servers
        .iter()
        .filter_map(|s| s.id.strip_prefix("srv-")?.parse::<u32>().ok())
        .max()
        .unwrap_or(0)
        + 1;
    format!("srv-{n}")
}

/// A new server of `kind` with the usual port and this machine as host.
pub fn new_server(l: &CueListDto, kind: ServerKind) -> ServerDto {
    let label = match kind {
        ServerKind::Smode => "Smode",
        ServerKind::SmodeOsc => "Smode OSC",
        ServerKind::Resolume => "Resolume",
        ServerKind::ArtNet => "Art-Net",
        ServerKind::Osc => "OSC",
        ServerKind::Simulation => "Simulation",
    };
    let same = l.servers.iter().filter(|s| s.kind == kind.id()).count() + 1;
    ServerDto {
        id: next_server_id(l),
        kind: kind.id().into(),
        name: format!("{label} {same}"),
        host: if kind == ServerKind::Simulation {
            String::new()
        } else {
            "127.0.0.1".into()
        },
        port: i64::from(kind.default_port()),
        osc_port: if kind == ServerKind::Resolume {
            i64::from(ServerKind::RESOLUME_OSC_PORT)
        } else {
            0
        },
        universe: 0,
        elements: "[]".into(),
    }
}

/// What must hold before a server is saved: a known kind, a name, an IPv4
/// address on the local network (the same rule the network side applies).
pub fn check_server(s: &ServerDto) -> Result<(), String> {
    let kind = ServerKind::from_id(&s.kind).ok_or("type de serveur inconnu")?;
    if s.name.trim().is_empty() {
        return Err("Donnez un nom au serveur.".into());
    }
    if kind != ServerKind::Simulation {
        let host = s.host.trim();
        let ip: std::net::Ipv4Addr = if host.is_empty() {
            std::net::Ipv4Addr::LOCALHOST
        } else {
            host.parse()
                .map_err(|_| "Entrez une adresse IPv4 (pas de nom d\u{2019}h\u{f4}te).")?
        };
        if !cablepath_showctl::dmx::is_local(ip) || ip.is_broadcast() {
            return Err("L\u{2019}adresse doit \u{ea}tre sur le r\u{e9}seau local.".into());
        }
    }
    if !(0..=65_535).contains(&s.port) || !(0..=65_535).contains(&s.osc_port) {
        return Err("Un port va de 0 \u{e0} 65535.".into());
    }
    Ok(())
}

/// The action for an element dragged or clicked into a cue.
pub fn item_for(server: &str, e: &BrowseElementDto, action: Action) -> Item {
    Item {
        server: server.into(),
        element: e.element.clone(),
        action,
    }
}

/// Put an item into the list: onto cue `cue_id` when it is a server cue, else
/// into a new server cue named after the element. A known clip length becomes
/// the cue's length (what Link and the remaining time use). Returns the cue id.
pub fn add_item(
    l: &mut CueListDto,
    cue_id: Option<i64>,
    item: Item,
    duration_s: Option<f64>,
) -> Option<i64> {
    let ms = duration_s
        .filter(|d| d.is_finite() && *d > 0.0)
        .map(|d| (d * 1000.0).round() as i64);
    if let Some(id) = cue_id
        && let Some(c) = l.cues.iter_mut().find(|c| c.id == id && c.kind == "server")
    {
        let mut items = sc::server_items(&c.payload).unwrap_or_default();
        items.push(item);
        c.payload = sc::server_payload(&items);
        c.duration_ms = c.duration_ms.max(ms.unwrap_or(0));
        return Some(id);
    }
    let id = crate::cue_ui::next_cue_id(l);
    let mut c: CueDto = crate::cue_ui::new_cue(l, "server");
    c.name = item.element.label.clone();
    c.duration_ms = ms.unwrap_or(0);
    c.payload = sc::server_payload(&[item]);
    l.cues.push(c);
    Some(id)
}

/// Take a rename or move the server reported back into the cue, so the cue
/// keeps following the element. Returns whether anything changed.
pub fn adopt_follow(l: &mut CueListDto, cue_id: i64, outcomes: &[ItemOutcomeDto]) -> bool {
    let Some(c) = l.cues.iter_mut().find(|c| c.id == cue_id) else {
        return false;
    };
    let Ok(mut items) = sc::server_items(&c.payload) else {
        return false;
    };
    let mut changed = false;
    for o in outcomes {
        if let (Some(f), Some(it)) = (&o.followed, items.get_mut(o.index))
            && it.element != *f
        {
            it.element = f.clone();
            changed = true;
        }
    }
    if changed {
        c.payload = sc::server_payload(&items);
    }
    changed
}

/// Ids of cues whose element a server reported gone (NOT FOUND), to mark them.
pub fn not_found(cue_id: i64, outcomes: &[ItemOutcomeDto]) -> Option<i64> {
    outcomes
        .iter()
        .any(|o| o.status == "not_found")
        .then_some(cue_id)
}

/// Remove a server and every action that used it. Cues left with no action
/// are removed too (an empty server cue would be refused at save).
pub fn remove_server(l: &mut CueListDto, id: &str) {
    l.servers.retain(|s| s.id != id);
    for c in l.cues.iter_mut().filter(|c| c.kind == "server") {
        if let Ok(mut items) = sc::server_items(&c.payload) {
            items.retain(|i| i.server != id);
            c.payload = sc::server_payload(&items);
        }
    }
    l.cues.retain(|c| {
        c.kind != "server" || sc::server_items(&c.payload).is_ok_and(|i| !i.is_empty())
    });
}
