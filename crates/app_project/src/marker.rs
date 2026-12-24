use crate::{GroupId, LayerId, MarkerId, Name};
use app_time::Frame;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// A mark in time, on a comp or on a layer. Counted in frames of the comp in both places, as keys are: one on a layer
/// moves with the layer and stays on its picture when the layer is trimmed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marker {
    pub id: MarkerId,
    pub frame: Frame,
    /// 0 = a point in time.
    #[serde(default)]
    pub length: Frame,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<Name>,
    /// Code name of one of the label colours, none = the accent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Arc<str>>,
}

impl Marker {
    pub fn end(&self) -> Frame {
        self.frame + self.length
    }
}

/// A saved choice of layers in one comp. Nothing moves because of it, and a layer may be in several.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerGroup {
    pub id: GroupId,
    pub name: Name,
    #[serde(default)]
    pub layers: Vec<LayerId>,
}
