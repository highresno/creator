//! What an AI is told about the tools, in the form MCP has for it.

use serde_json::{Value as Json, json};

pub const INSTRUCTIONS: &str = include_str!("guide.md");
const CHANGES: &str = include_str!("changes.md");

fn tool(name: &str, title: &str, about: &str, only_reads: bool, needed: &[&str], fields: Json) -> Json {
    json!({
        "name": name,
        "title": title,
        "description": about,
        "inputSchema": { "type": "object", "properties": fields, "required": needed },
        // It can all be taken back, a film never takes the place of another, and nothing leaves this computer.
        "annotations": { "readOnlyHint": only_reads, "destructiveHint": false, "openWorldHint": false },
    })
}

fn text(about: &str) -> Json {
    json!({ "type": "string", "description": about })
}

fn texts(about: &str) -> Json {
    json!({ "type": "array", "items": { "type": "string" }, "description": about })
}

fn number(about: &str) -> Json {
    json!({ "type": "integer", "description": about })
}

fn time(about: &str) -> Json {
    json!({ "type": ["integer", "string"], "description": about })
}

fn comp() -> Json {
    text("Such as comp:1. Left out = the one you are in.")
}

/// All of them.
pub fn tools() -> Vec<Json> {
    [to_see(), to_do()].concat()
}

fn to_see() -> Vec<Json> {
    let of_request = number("The number begin gave, to see from where you work.");
    vec![
        tool(
            "status",
            "See what is going on",
            "Which comp he is in, what he has picked, the last step, and what goes on.",
            true,
            &[],
            json!({}),
        ),
        tool(
            "read",
            "Read the project",
            "Reads things by their reference. Without things: a list of all comps, files, graphs and bins. A comp gives its tracks and layers, a layer its values, keyframes, effects and box in the picture, a graph its nodes and wires.",
            true,
            &[],
            json!({
                "things": texts("Such as [\"comp:1\"] or [\"layer:12\", \"part:31\"]."),
                "at": time("The frame to read values at. Left out = where the playhead is."),
                "all_values": { "type": "boolean", "description": "Also the values that are as new, with their ranges and choices." },
                "comp": comp(),
                "request": of_request,
            }),
        ),
        tool(
            "find",
            "Look for what the app can do",
            "Finds effects, shapes, nodes, text animation, layer kinds, commands and fonts by words. A command says why it can not run now.",
            true,
            &[],
            json!({
                "words": { "type": "string" },
                "in": { "type": "string", "enum": crate::find::LISTS, "description": "One list. Without words it is given whole." },
                "request": of_request,
            }),
        ),
        tool(
            "look",
            "Look at the picture",
            "Gives frames as pictures, made by the engine that makes the film. What is see-through lies on a checkerboard.",
            true,
            &[],
            json!({
                "frames": { "type": "array", "items": { "type": ["integer", "string"] }, "maxItems": 8, "description": "Left out = where the playhead is." },
                "layers": texts("These layers alone."),
                "size": number("The longest side in pixels, 960 when left out. Larger for small details."),
                "comp": comp(),
                "request": of_request,
            }),
        ),
    ]
}

fn to_do() -> Vec<Json> {
    let request = number("The number begin gave.");
    vec![
        tool(
            "begin",
            "Begin a request",
            "Begins one thing he has asked for, and gives its number. All that is done in it is one step for him to take back.",
            false,
            &["name"],
            json!({ "name": text("What he asked for, in his language, in a few words. He sees it.") }),
        ),
        tool(
            "change",
            "Change the project",
            CHANGES,
            false,
            &["request", "changes"],
            json!({
                "request": request,
                "comp": comp(),
                "changes": { "type": "array", "items": { "type": "object", "properties": { "do": { "type": "string" } }, "required": ["do"] } },
                "check": { "type": "boolean", "description": "Only say if it would work." },
            }),
        ),
        tool(
            "run",
            "Run a command",
            "Runs a command of the app on what is named in on, as he does from the search. Look for commands with find.",
            false,
            &["request", "command"],
            json!({
                "request": request,
                "command": text("Such as layer.split_all."),
                "on": texts("What is picked first: layers, parts, markers, tracks, media, a comp or a graph. Left out = what is picked already."),
                "at": time("The frame the playhead goes to first."),
                "value": text("For a command about one value: layer:12/opacity."),
                "keys": {
                    "type": "array",
                    "description": "Keyframes that are picked first.",
                    "items": { "type": "object", "properties": { "value": { "type": "string" }, "at": { "type": "array", "items": {} } }, "required": ["value"] },
                },
                "number": { "type": "number", "description": "A number for the command, as after its name in the search." },
                "comp": comp(),
            }),
        ),
        tool(
            "export",
            "Make a film",
            "Makes a film file, or says how far it has come. It never takes the place of a film that is there. He can stop it in the app.",
            false,
            &["do"],
            json!({
                "do": { "type": "string", "enum": ["start", "state", "stop"] },
                "request": number("The number begin gave. For start."),
                "comp": comp(),
                "outputs": texts("Output nodes to make instead of a comp."),
                "format": text("state says which there are. Left out = what he used last."),
                "transparent": { "type": "boolean" },
                "size": { "type": "integer", "enum": [100, 50, 25], "description": "percent of the comp, 100 when left out" },
                "name": text("The name of the file. Left out = the name of the comp."),
                "folder": text("A folder that is there. Left out = the one he used last."),
            }),
        ),
        tool(
            "undo",
            "Take back your own work",
            "Takes back the last of what this request has done, as long as he has done nothing himself after it.",
            false,
            &["request"],
            json!({ "request": request }),
        ),
        tool(
            "finish",
            "End the request",
            "Says that this request is done. He gets a line about it, with a button that takes it back.",
            false,
            &["request"],
            json!({ "request": request }),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_field_that_is_needed_is_described() {
        for tool in tools() {
            let fields = &tool["inputSchema"];
            for needed in fields["required"].as_array().unwrap() {
                assert!(fields["properties"].get(needed.as_str().unwrap()).is_some(), "{tool}");
            }
        }
    }
}
