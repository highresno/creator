use crate::{CompId, EffectId, LayerId, ParamKey};
use serde::{Deserialize, Serialize};

/// The thing a parameter sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    Layer { comp: CompId, layer: LayerId },
    Effect { comp: CompId, layer: LayerId, effect: EffectId },
}

impl Owner {
    pub fn comp(self) -> CompId {
        match self {
            Self::Layer { comp, .. } | Self::Effect { comp, .. } => comp,
        }
    }

    pub fn layer(self) -> LayerId {
        match self {
            Self::Layer { layer, .. } | Self::Effect { layer, .. } => layer,
        }
    }
}

/// Where a value is: the ONE way to point at a value, for fields, keys, drivers, expressions and undo.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Address {
    pub owner: Owner,
    pub param: ParamKey,
}

impl Address {
    pub fn new(owner: Owner, param: &str) -> Self {
        Self { owner, param: ParamKey::new(param) }
    }
}
