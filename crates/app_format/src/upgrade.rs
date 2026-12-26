//! Old files, one step at a time. A step turns format N into N + 1 and is never changed after it has been used.

use crate::FileError;
use serde_json::Value;

/// The format this version writes.
pub const FORMAT: u64 = 4;

type Step = fn(&mut Value) -> Result<(), FileError>;

/// `STEPS[0]` turns format 1 into 2, and so on.
const STEPS: &[Step] = &[handles_in_shares, crate::chains::one_node_for_each_part, paint_is_an_effect];

/// Brings the `project` part of a file up to `FORMAT`.
pub fn upgrade(project: &mut Value, from: u64) -> Result<(), FileError> {
    run(project, from, FORMAT, STEPS)
}

fn run(project: &mut Value, from: u64, to: u64, steps: &[Step]) -> Result<(), FileError> {
    if from > to {
        return Err(FileError::TooNew { what: format!("format {from}") });
    }
    for format in from..to {
        let step = usize::try_from(format).ok().and_then(|f| f.checked_sub(1)).and_then(|i| steps.get(i));
        step.ok_or_else(|| FileError::Unreadable(format!("no way up from format {format}")))?(project)?;
    }
    Ok(())
}

/// 1 -> 2. The handles of a key were counted in the numbers of its value, and are now shares of the change to the
/// neighbour. Between two equal values there is no share that bends the line; no version could make such a handle.
fn handles_in_shares(part: &mut Value) -> Result<(), FileError> {
    match part {
        Value::Object(fields) => {
            if let Some(Value::Array(keys)) = fields.get_mut("keys") {
                let values: Vec<Vec<f64>> = keys.iter().map(numbers).collect();
                for (i, key) in keys.iter_mut().enumerate() {
                    let mine = values.get(i);
                    share(key.get_mut("after"), mine, values.get(i + 1));
                    share(key.get_mut("before"), mine, i.checked_sub(1).and_then(|i| values.get(i)));
                }
            }
            fields.values_mut().try_for_each(handles_in_shares)
        }
        Value::Array(all) => all.iter_mut().try_for_each(handles_in_shares),
        _ => Ok(()),
    }
}

/// The numbers of the value of a key. None for a path and such, where the handles were shares already.
fn numbers(key: &Value) -> Vec<f64> {
    let Some(value) = key.get("value") else { return Vec::new() };
    let several = ["pair", "color"].iter().find_map(|kind| value.get(kind)?.as_array());
    let one = value.get("number").and_then(Value::as_f64);
    several.map_or_else(|| one.into_iter().collect(), |all| all.iter().filter_map(Value::as_f64).collect())
}

fn share(handles: Option<&mut Value>, mine: Option<&Vec<f64>>, next: Option<&Vec<f64>>) {
    let Some(handles) = handles.and_then(Value::as_array_mut) else { return };
    let (mine, next) = (mine.map_or(&[][..], Vec::as_slice), next.map_or(&[][..], Vec::as_slice));
    for (i, handle) in handles.iter_mut().enumerate() {
        let Some((old, slot)) = handle.get("value").and_then(Value::as_f64).zip(handle.get_mut("value")) else {
            continue;
        };
        // A path has no numbers. There an arriving handle pointed back with a number below 0.
        let change = mine.get(i).map_or(1.0_f64.copysign(old), |a| next.get(i).map_or(0.0, |b| b - a));
        *slot = Value::from(if change == 0.0 { 0.0 } else { old / change });
    }
}

/// 3 -> 4. A paint layer held its own drawing. Now a Paint effect shows one. What was painted before is let go: Magnus
/// had only tried the app out by then, and asked that nothing be done for old projects.
fn paint_is_an_effect(project: &mut Value) -> Result<(), FileError> {
    let comps = project.get_mut("comps").and_then(Value::as_object_mut);
    let layers = comps.into_iter().flat_map(|c| c.values_mut()).filter_map(|c| c.get_mut("layers")?.as_object_mut());
    for layer in layers.flat_map(|l| l.values_mut()) {
        if layer.pointer("/kind/type").is_some_and(|k| k == "paint")
            && let Some(params) = layer.get_mut("params").and_then(Value::as_object_mut)
        {
            ["start", "end", "drawing"].iter().for_each(|key| drop(params.remove(*key)));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_handle_counted_in_pixels_becomes_a_share_of_the_way() {
        let handle = |value: f64| json!({ "time": 0.4, "value": value });
        let key = |x: f64, before: [f64; 2], after: [f64; 2]| {
            let two = |v: [f64; 2]| v.map(handle).to_vec();
            json!({ "value": { "pair": [x, 5.0] }, "before": two(before), "after": two(after) })
        };
        let mut file = json!({ "deep": [{ "base": 0, "keys": [
            key(100.0, [9.0, 9.0], [50.0, 3.0]),
            key(300.0, [-20.0, 0.0], [0.0, 0.0]),
        ] }] });
        handles_in_shares(&mut file).unwrap();
        let keys = &file["deep"][0]["keys"];
        let value = |key: usize, side: &str, i: usize| keys[key][side][i]["value"].as_f64().unwrap();
        // 50 of the 200 on the way out; 20 of them before it arrives.
        assert_eq!([value(0, "after", 0), value(1, "before", 0)], [0.25, 0.1]);
        assert_eq!([value(0, "after", 1), value(0, "before", 0)], [0.0, 0.0], "there is no way there");
        assert_eq!(keys[0]["after"][0]["time"], json!(0.4));
        let mut path =
            json!({ "keys": [{ "value": { "path": {} }, "after": [handle(0.2)], "before": [handle(-0.3)] }] });
        handles_in_shares(&mut path).unwrap();
        assert_eq!(path["keys"][0]["after"][0]["value"], json!(0.2));
        assert_eq!(path["keys"][0]["before"][0]["value"], json!(0.3));
    }

    #[test]
    fn a_paint_layer_lets_go_of_what_it_held_itself() {
        let one = json!({ "base": { "number": 1.0 } });
        let layer =
            |kind: &str| json!({ "kind": { "type": kind }, "params": { "start": one, "drawing": one, "scale": one } });
        let mut file = json!({ "comps": { "1": { "layers": { "2": layer("paint"), "3": layer("solid") } } } });
        paint_is_an_effect(&mut file).unwrap();
        let layers = &file["comps"]["1"]["layers"];
        assert_eq!(layers["2"]["params"], json!({ "scale": one }));
        assert_eq!(layers["3"], layer("solid"));
    }

    #[test]
    fn every_format_has_a_way_up() {
        assert_eq!(STEPS.len() as u64, FORMAT - 1);
    }

    #[test]
    fn steps_run_in_order_from_where_the_file_is() {
        let one: Step = |v| {
            *v = Value::from(v.as_u64().unwrap_or(0) * 10 + 1);
            Ok(())
        };
        let two: Step = |v| {
            *v = Value::from(v.as_u64().unwrap_or(0) * 10 + 2);
            Ok(())
        };
        let mut value = Value::from(0);
        run(&mut value, 1, 3, &[one, two]).unwrap();
        assert_eq!(value, Value::from(12));
        run(&mut value, 2, 3, &[one, two]).unwrap();
        assert_eq!(value, Value::from(122));
        assert!(matches!(run(&mut value, 9, 3, &[one, two]), Err(FileError::TooNew { .. })));
        assert!(run(&mut value, 0, 3, &[one, two]).is_err());
    }
}
