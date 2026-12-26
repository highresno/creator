//! 2 -> 3. An Output held everything about its film. Now each part is a node of its own, one after the other: how it is
//! packed, what it is called, and the folder it goes into. A Comp node has become a list of comps. The number a graph
//! has in his library has become a link that says more.

use crate::FileError;
use serde_json::{Map, Value, json};

/// From one node to the next beside it.
const APART: f64 = 260.0;
/// What Encode has taken over.
const PACKING: [&str; 7] =
    ["film_kind", "film_alpha", "color_profile", "film_rate", "film_range", "range_first", "range_last"];
const CANVAS: [&str; 3] = ["canvas_size", "canvas_size_linked", "frame_fit"];

type Fields = Map<String, Value>;

pub(crate) fn one_node_for_each_part(project: &mut Value) -> Result<(), FileError> {
    let mut next = project.get("next_id").and_then(Value::as_u64).unwrap_or(1);
    let graphs = project.get_mut("graphs").and_then(Value::as_object_mut);
    for graph in graphs.into_iter().flat_map(Map::values_mut).filter_map(Value::as_object_mut) {
        if let Some(number) = graph.remove("library") {
            graph.insert("asset".into(), json!({ "number": number }));
        }
        if graph.get("makes_files") == Some(&Value::Bool(true)) {
            split(graph, &mut next);
        }
    }
    project["next_id"] = next.into();
    Ok(())
}

fn split(graph: &mut Fields, next: &mut u64) {
    let nodes = graph.get_mut("items").and_then(|i| i.get_mut("node")).and_then(Value::as_array_mut);
    let nodes: Vec<Value> = nodes.map(std::mem::take).unwrap_or_default();
    let mut all = Vec::new();
    for mut node in nodes {
        let kind = node.get("kind").and_then(Value::as_str).unwrap_or_default().to_owned();
        match kind.as_str() {
            "comp_source" => comp_to_line(graph, &mut node, next),
            "file_output" => all.extend(before_the_folder(graph, &mut node, next)),
            _ => {}
        }
        all.push(node);
    }
    graph["items"]["node"] = Value::Array(all);
}

fn new_number(next: &mut u64) -> u64 {
    *next += 1;
    *next - 1
}

/// The object with this name in there, made when it is not there.
fn inside<'a>(fields: &'a mut Fields, name: &str) -> Option<&'a mut Fields> {
    fields.entry(name).or_insert_with(|| json!({})).as_object_mut()
}

fn comp_to_line(graph: &mut Fields, node: &mut Value, next: &mut u64) {
    let id = node.get("id").and_then(Value::as_u64).unwrap_or_default();
    let line = format!("source.{}", new_number(next));
    let Some(params) = node.as_object_mut().and_then(|n| inside(n, "params")) else { return };
    let comp = params.remove("comp").unwrap_or_else(|| json!({ "base": { "ref": null } }));
    params.insert(line.clone(), comp);
    if let Some(lists) = inside(graph, "lists") {
        let line = json!({ "key": line, "name": { "word": "port.source" }, "flow": "other" });
        lists.insert(id.to_string(), Value::Array(vec![line]));
    }
}

/// The nodes that now stand before the folder, wired to each other and to it. They begin where the Output was.
fn before_the_folder(graph: &mut Fields, node: &mut Value, next: &mut u64) -> Vec<Value> {
    let id = node.get("id").and_then(Value::as_u64).unwrap_or_default();
    let own_name = node.get("name").cloned();
    let Some(params) = node.as_object_mut().and_then(|n| inside(n, "params")) else { return Vec::new() };
    let mut take =
        |keys: &[&str]| -> Fields { keys.iter().filter_map(|k| Some(((*k).to_owned(), params.remove(*k)?))).collect() };
    let base =
        |fields: &Fields, key: &str, of: &str| fields.get(key)?.get("base")?.get(of)?.as_str().map(str::to_owned);
    let (size, canvas, name) = (take(&["film_size"]), take(&CANVAS), take(&["file_name"]));
    let mut packing = take(&PACKING);
    packing.extend(take(&["film_sound"]));

    let mut nodes = Vec::new();
    let mut add = |kind: &str, params: Fields, next: &mut u64| {
        let id = new_number(next);
        nodes.push(json!({ "id": id, "kind": kind, "enabled": true, "params": params }));
        id
    };
    let mut chain = Vec::new();
    if base(&size, "film_size", "choice").as_deref() == Some("own") {
        chain.push(add("resize", canvas, next));
    }
    chain.push(add("encode", packing, next));
    // A name he typed was the whole name. One he gave the node came after that of the comp.
    let typed = base(&name, "file_name", "text").filter(|n| !n.is_empty());
    let own = own_name.as_ref().and_then(|n| n.get("own")?.as_str().map(str::to_owned));
    let rules: Vec<Option<String>> = match (typed, own) {
        (Some(name), _) => vec![Some(name)],
        (None, Some(own)) => vec![None, Some(format!(" {own}"))],
        (None, None) => Vec::new(),
    };
    let mut lists = Vec::new();
    if !rules.is_empty() {
        let (mut params, mut lines) = (Fields::new(), Vec::new());
        for words in rules {
            let line = format!("rule.{}", new_number(next));
            let kind = if words.is_some() { "text" } else { "original" };
            params.insert(line.clone(), json!({ "base": { "choice": kind } }));
            if let Some(words) = words {
                params.insert(format!("{line}.words"), json!({ "base": { "text": words } }));
            }
            lines.push(json!({ "key": line, "name": { "word": "port.rule" }, "flow": "other" }));
        }
        let name = add("film_name", params, next);
        chain.push(name);
        lists.push((name.to_string(), Value::Array(lines)));
    }
    if let Some(all) = inside(graph, "lists") {
        all.extend(lists);
    }
    chain.push(id);
    place(graph, id, &chain);
    wire(graph, id, &chain);
    nodes
}

fn place(graph: &mut Fields, output: u64, chain: &[u64]) {
    let Some(places) = inside(graph, "places") else { return };
    let was = places.get(&output.to_string()).and_then(Value::as_array).cloned().unwrap_or_default();
    let at = |i: usize| was.get(i).and_then(Value::as_f64).unwrap_or_default();
    for (i, node) in chain.iter().enumerate() {
        places.insert(node.to_string(), json!([at(0) + APART * i as f64, at(1)]));
    }
}

fn wire(graph: &mut Fields, output: u64, chain: &[u64]) {
    let links = graph.entry("links").or_insert_with(|| json!([]));
    let Some(links) = links.as_array_mut() else { return };
    let first = chain.first().copied().unwrap_or(output);
    let is_in = |link: &Value| link["to"]["node"].as_u64() == Some(output) && link["to"]["key"] == json!("in");
    links.iter_mut().filter(|l| is_in(l)).for_each(|l| l["to"]["node"] = first.into());
    links.extend(
        chain
            .windows(2)
            .map(|pair| json!({ "from": { "node": pair[0], "key": "out" }, "to": { "node": pair[1], "key": "in" } })),
    );
}
