//! The events of a model, their relationships and the build order.

use crate::definition::Definition;
use crate::error::ModelError;
use crate::history::{FoldPlaceholder, HistoryEvent, IntrusionEvent};
use crate::recipe::{AbutEntry, CutEntry, Feature, RegionEntry, UnconformityType};

/// The kind of an event.
#[derive(Debug, Clone, PartialEq)]
pub enum EventKind {
    /// A foliation.
    Foliation,
    /// A fault.
    Fault,
    /// A domain fault.
    DomainFault,
    /// A fold frame.
    FoldFrame,
    /// A folded foliation.
    FoldedFoliation,
    /// A folded fold frame.
    FoldedFoldFrame,
    /// An unconformity.
    Unconformity,
    /// A fold placeholder of the history. The model does not build it.
    Fold,
    /// An intrusion placeholder of the history. The model does not build it.
    Intrusion,
}

/// One geological event of a model.
#[derive(Debug, Clone, PartialEq)]
pub struct Event {
    /// The feature name. For an unconformity, the name of the base feature.
    pub name: String,
    /// The kind of the event.
    pub kind: EventKind,
    /// The value of the base feature. Unconformity only.
    pub value: Option<f64>,
    /// The type of the contact. `None` is a cut with no match.
    pub contact: Option<UnconformityType>,
    /// The feature has a `frame` block.
    pub frame_block: bool,
}

/// A link from one event to a different event.
#[derive(Debug, Clone, PartialEq)]
pub enum Relationship {
    /// A fault displaces the target.
    FaultActs { target: String, fault: String },
    /// The target abuts a fault.
    Abut { target: String, entry: AbutEntry },
    /// The target is a splay of the host.
    Splay { target: String, host: String },
    /// A fold frame folds the target.
    Folds { target: String, frame: String },
    /// A cut of the target.
    Cut { target: String, entry: CutEntry },
    /// A region of the target.
    Region { target: String, entry: RegionEntry },
    /// The feature is the base of an unconformity.
    UnconformityBase {
        feature: String,
        value: f64,
        kind: UnconformityType,
    },
}

/// Make the event of an unconformity.
fn unconformity(feature: &str, value: f64, contact: Option<UnconformityType>) -> Event {
    Event {
        name: feature.to_string(),
        kind: EventKind::Unconformity,
        value: Some(value),
        contact,
        frame_block: false,
    }
}

impl Definition {
    /// Return the events of the model.
    ///
    /// There is one event for each feature, then one for each fold and
    /// intrusion placeholder of the history, then one for each distinct pair of
    /// base feature and value of the `unconformities` list and of the cuts.
    pub fn events(&self) -> Vec<Event> {
        let features = || self.recipe.model.features.iter().flatten();
        let mut events: Vec<Event> = features()
            .map(|f| Event {
                name: f.name().to_string(),
                kind: match f {
                    Feature::Foliation(_) => EventKind::Foliation,
                    Feature::Fault(_) => EventKind::Fault,
                    Feature::DomainFault(_) => EventKind::DomainFault,
                    Feature::FoldFrame(_) => EventKind::FoldFrame,
                    Feature::FoldedFoliation(_) => EventKind::FoldedFoliation,
                    Feature::FoldedFoldFrame(_) => EventKind::FoldedFoldFrame,
                    Feature::Intrusion(_) => EventKind::Intrusion,
                },
                value: None,
                contact: None,
                frame_block: matches!(f, Feature::Foliation(e) if e.frame.is_some()),
            })
            .collect();
        // The placeholders keep the order of the history.
        events.extend(self.source.model.history.iter().filter_map(|event| {
            let (name, kind) = match event {
                HistoryEvent::Fold(FoldPlaceholder { name, .. }) => (name, EventKind::Fold),
                HistoryEvent::Intrusion(IntrusionEvent { name, .. }) => {
                    (name, EventKind::Intrusion)
                }
                _ => return None,
            };
            Some(Event {
                name: name.clone(),
                kind,
                value: None,
                contact: None,
                frame_block: false,
            })
        }));
        // The list is first, so that a matched cut keeps the type of the list.
        let listed = self.recipe.model.unconformities.iter().flatten();
        let cuts = features().flat_map(|f| f.cuts_and_regions().0);
        let contacts = listed
            .map(|u| unconformity(&u.feature, u.value, Some(u.kind)))
            .chain(cuts.map(|c| unconformity(&c.feature, c.value, None)));
        for contact in contacts {
            let known = events.iter().any(|e| {
                e.kind == EventKind::Unconformity
                    && e.name == contact.name
                    && e.value == contact.value
            });
            if !known {
                events.push(contact);
            }
        }
        events
    }

    /// Return the relationships of the model. Only the recipe states them.
    pub fn relationships(&self) -> Vec<Relationship> {
        let mut out = Vec::new();
        for feature in self.recipe.model.features.iter().flatten() {
            let target = || feature.name().to_string();
            let (faults, frame) = feature.faults_and_frame();
            out.extend(faults.iter().map(|fault| Relationship::FaultActs {
                target: target(),
                fault: fault.clone(),
            }));
            if let Feature::Fault(e) = feature {
                out.extend(e.abuts.iter().flatten().map(|entry| Relationship::Abut {
                    target: target(),
                    entry: entry.clone(),
                }));
                out.extend(e.splays.iter().flatten().map(|host| Relationship::Splay {
                    target: target(),
                    host: host.clone(),
                }));
            }
            out.extend(frame.map(|frame| Relationship::Folds {
                target: target(),
                frame: frame.to_string(),
            }));
            let (cuts, regions) = feature.cuts_and_regions();
            out.extend(cuts.iter().map(|entry| Relationship::Cut {
                target: target(),
                entry: entry.clone(),
            }));
            out.extend(regions.iter().map(|entry| Relationship::Region {
                target: target(),
                entry: entry.clone(),
            }));
        }
        let listed = self.recipe.model.unconformities.iter().flatten();
        out.extend(listed.map(|u| Relationship::UnconformityBase {
            feature: u.feature.clone(),
            value: u.value,
            kind: u.kind,
        }));
        out
    }

    /// Return the feature names in the order of the build.
    pub fn build_order(&self) -> Result<Vec<String>, ModelError> {
        self.recipe.build_order()
    }
}
