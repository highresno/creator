//! Values in a comp that are set by who shows it: the text of a title, the colour of a sign, the film in a frame. The
//! value lies where it always has, in the comp, and is what everybody starts with. A layer that shows the comp has one
//! of its own for each of them.

use crate::schema::{Choices, DefaultValue, ParamSpec, Shown};
use crate::{
    Address, Comp, CompId, Layer, LayerId, LayerKind, MediaId, Name, ParamKey, Project, Prop, Thing, ThingKind, Value,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Stands for the file a layer shows. It is no value on the layer itself, for the layer is made of it; only who shows
/// the comp can put another one there.
pub const SOURCE_FILE: &str = "source_file";

/// One value that is set from outside.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompInput {
    /// `input.<number>`: never used again in this project.
    pub key: ParamKey,
    pub name: Name,
    /// The value in the comp.
    pub of: Address,
}

impl Comp {
    pub fn input(&self, key: &str) -> Option<&CompInput> {
        self.inputs.iter().find(|i| i.key.as_str() == key)
    }

    /// The input that sets this value, when it is one that is set from outside.
    pub fn input_of(&self, at: &Address) -> Option<&CompInput> {
        self.inputs.iter().find(|i| i.of == *at)
    }
}

impl Layer {
    /// The comp it shows.
    pub fn shown_comp(&self) -> Option<CompId> {
        if let LayerKind::Comp { comp } = self.kind { Some(comp) } else { None }
    }

    /// The files it shows: its own, and those it puts into the comp it shows.
    pub fn files(&self) -> Vec<MediaId> {
        let given = self.params.iter().filter_map(|(_, p)| match p.base {
            Value::Ref(Some(Thing::Media(media))) => Some(media),
            _ => None,
        });
        self.kind.media().into_iter().chain(given).collect()
    }
}

impl Project {
    /// The layers that show a comp.
    pub fn shown_by(&self, comp: CompId) -> Vec<LayerId> {
        let layers = self.comps().flat_map(|c| c.layers());
        layers.filter(|l| l.shown_comp() == Some(comp)).map(|l| l.id).collect()
    }

    /// Can who shows the comp set this value? Not what points at something in it, nor what is drawn by hand.
    pub fn can_be_set_outside(&self, at: &Address) -> bool {
        if self.comp_of(at.owner).is_none() {
            return false;
        }
        if at.param.as_str() == SOURCE_FILE {
            return self.start_of(at).is_some();
        }
        // The engine asks what lies in space, and what an effect is, once for all who show the comp.
        let is_plain = self.spec(at).is_some_and(|s| !s.hidden && !s.setting);
        let is_fine = |value: &Value| {
            !matches!(
                value,
                Value::Ref(_)
                    | Value::Path(_)
                    | Value::Drawing(_)
                    | Value::Hints(_)
                    | Value::Trace(_)
                    | Value::Survey(_)
                    | Value::Tags(_)
            )
        };
        is_plain && at.param.as_str() != crate::schema::IN_SPACE && self.start_of(at).as_ref().is_some_and(is_fine)
    }

    /// What everybody who shows the comp starts with: the value as it is there, the first of its keyframes.
    pub fn start_of(&self, at: &Address) -> Option<Value> {
        if at.param.as_str() == SOURCE_FILE {
            let Thing::Layer(layer) = at.owner else { return None };
            return self.layer(layer)?.kind.media().map(|m| Value::Ref(Some(Thing::Media(m))));
        }
        let prop = self.prop(at)?;
        Some(prop.keys.first().map_or(&prop.base, |k| &k.value).clone())
    }

    /// The description of the value on who shows the comp: like the one in it, under its own name.
    pub fn input_spec_of(&self, input: &CompInput) -> Option<ParamSpec> {
        let start = self.start_of(&input.of)?;
        let name = Some(input.name.clone());
        let key = input.key.as_str().to_owned().into();
        if let Value::Ref(_) = start {
            let nothing = ParamSpec::new("", DefaultValue::Ref(ThingKind::Media));
            return Some(ParamSpec { key, name, ..nothing.not_keyable() });
        }
        let like = self.spec(&input.of)?.into_owned();
        let choices = match &like.choices {
            Choices::Fixed(codes) => {
                let word = |code: &&str| Name::Word(format!("enum.{}.{code}", like.key).into());
                Choices::Own(codes.iter().map(|c| (ParamKey::new(c), word(c))).collect::<Vec<_>>().into())
            }
            own => own.clone(),
        };
        let (shown, counts) = (Shown::Always, Shown::Always);
        let default = DefaultValue::Own(start);
        Some(ParamSpec { key, name, default, choices, shown, counts, linked_by: None, apart: false, ..like })
    }

    /// The values a layer has from the comp it shows.
    pub fn comp_specs(&self, layer: &Layer) -> Vec<ParamSpec> {
        let comp = layer.shown_comp().and_then(|c| self.comp(c));
        comp.into_iter().flat_map(|c| &c.inputs).filter_map(|i| self.input_spec_of(i)).collect()
    }

    /// Where a layer says what a value in the comp it shows is, and whether it says anything: until it does the comp's own
    /// counts, with its keyframes and all.
    pub(crate) fn said_outside(&self, by: &Layer, at: &Address) -> Option<(Address, bool)> {
        let input = self.comp(by.shown_comp()?)?.input_of(at)?;
        let is_own = *by.params.get(input.key.as_str())? != Prop::fixed(self.start_of(at)?);
        Some((Address { owner: Thing::Layer(by.id), param: input.key.clone() }, is_own))
    }
}

/// The layers a comp is seen through, the innermost first: a comp may lie in a comp that lies in a comp.
#[derive(Debug, PartialEq, Eq, Hash)]
pub(crate) struct Through {
    pub layer: LayerId,
    pub out: Way,
}

/// `None` = the comp is seen by itself.
pub(crate) type Way = Option<Arc<Through>>;
