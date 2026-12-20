//! The report of the features that an edit affects.

use std::collections::BTreeMap;

use crate::definition::Definition;
use crate::error::ModelError;
use crate::relations::Relationship;

/// The effect of an edit on a feature.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// The feature needs a new solve.
    NewSolve,
    /// Only the extent of the feature changes.
    ExtentOnly,
}

/// The features that an edit affects.
#[derive(Debug, Clone, PartialEq)]
pub struct Impact {
    /// The name and the effect of each feature, in build order.
    pub features: Vec<(String, Effect)>,
}

/// Follow the relationships of `def` from the direct effects.
///
/// A feature that uses an affected fault or fold frame (fault, abut, splay,
/// fold) needs a new solve. A cut or region of a source that needs a new solve
/// changes only the extent of its target. A removed relationship is not in
/// `def`: its effect is in `direct`. The report is in build order.
pub(crate) fn propagate(
    def: &Definition,
    direct: Vec<(String, Effect)>,
) -> Result<Impact, ModelError> {
    let mut effects = BTreeMap::new();
    for (name, effect) in direct {
        raise(&mut effects, &name, effect);
    }
    let relationships = def.relationships();
    let mut changed = true;
    while changed {
        changed = false;
        for relationship in &relationships {
            // `uses`: the target needs the source to build.
            let (target, source, uses) = match relationship {
                Relationship::FaultActs { target, fault } => (target, fault, true),
                Relationship::Abut { target, entry } => (target, &entry.fault, true),
                Relationship::Splay { target, host } => (target, host, true),
                Relationship::Folds { target, frame } => (target, frame, true),
                Relationship::Cut { target, entry } => (target, &entry.feature, false),
                Relationship::Region { target, entry } => match &entry.feature {
                    Some(source) => (target, source, false),
                    None => continue,
                },
                // A link of a feature to itself.
                Relationship::UnconformityBase { .. } => continue,
            };
            // A used source is a fault or a fold frame, so a change of its
            // extent only also gives a new solve.
            let effect = match effects.get(source) {
                Some(_) if uses => Effect::NewSolve,
                Some(Effect::NewSolve) => Effect::ExtentOnly,
                _ => continue,
            };
            changed |= raise(&mut effects, target, effect);
        }
    }
    let features = def
        .build_order()?
        .into_iter()
        .filter_map(|name| effects.remove(&name).map(|effect| (name, effect)))
        .collect();
    Ok(Impact { features })
}

/// Give `name` the effect. `NewSolve` replaces `ExtentOnly`. Return true if
/// the effect of `name` changed.
fn raise(effects: &mut BTreeMap<String, Effect>, name: &str, effect: Effect) -> bool {
    let old = effects.get(name);
    if old == Some(&Effect::NewSolve) || old == Some(&effect) {
        return false;
    }
    effects.insert(name.to_string(), effect);
    true
}
