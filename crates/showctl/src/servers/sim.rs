//! The simulation server: answers from a list and records what it was sent.
//! For rehearsal without a network, and for tests of the cue engine.

use super::{Browse, Item, Order, ServerKind, orders};

#[derive(Clone, Debug, Default)]
pub struct Simulation {
    pub browse: Browse,
    pub online: bool,
    /// Every order accepted, in order.
    pub sent: Vec<Order>,
    /// Reasons of items that produced nothing, in order.
    pub refused: Vec<String>,
}

impl Simulation {
    pub fn new(browse: Browse) -> Self {
        Self {
            browse,
            online: true,
            ..Self::default()
        }
    }

    /// Run one item as the real server would be asked to. Returns what it did.
    pub fn run(&mut self, item: &Item) -> Result<usize, String> {
        if !self.online {
            let why = "serveur hors ligne".to_string();
            self.refused.push(why.clone());
            return Err(why);
        }
        match orders(ServerKind::Simulation, item, &self.browse) {
            Ok(o) => {
                let n = o.len();
                self.sent.extend(o);
                Ok(n)
            }
            Err(e) => {
                self.refused.push(e.clone());
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::servers::{Action, Element, ElementKind, ElementRef};

    fn item(uuid: &str) -> Item {
        Item {
            server: "sim".into(),
            element: ElementRef {
                kind: ElementKind::Clip,
                uuid: uuid.into(),
                label: "A".into(),
                parent: String::new(),
            },
            action: Action::On,
        }
    }

    #[test]
    fn records_orders_and_refusals() {
        let mut s = Simulation::new(Browse {
            elements: vec![Element::new(ElementKind::Clip, "1", "A")],
        });
        assert_eq!(s.run(&item("1")), Ok(1));
        assert!(s.run(&item("2")).unwrap_err().starts_with("INTROUVABLE"));
        s.online = false;
        assert!(s.run(&item("1")).is_err());
        assert_eq!((s.sent.len(), s.refused.len()), (1, 2));
    }
}
