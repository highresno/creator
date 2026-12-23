# The shared building blocks

Look here before you build. A new shared part gets a row in the same commit.

| For | Use | Where |
| --- | --- | --- |
| A value of any kind, in any panel | `Address` + `Project::value` / `Edit::change_value` | `crates/app_project/src/edit.rs` |
| Something that goes on for a while (drag, scrub, colour picker) | `Store::begin_drag`, `drag`, `end_drag`, `cancel_drag` | `crates/app_project/src/store.rs` |
| The picked layers an action works on | `App::targets`, `App::target_values` | `crates/app_commands/src/app.rs` |
| Greying something out | `Registry::why_not` | `crates/app_commands/src/registry.rs` |
| Numbered names | `Name::next` | `crates/app_project/src/name.rs` |
| Text on screen | `app_labels::text`, `app_labels::name` | `crates/app_labels/src/lib.rs` |
| Typed time and timecode | `parse_time`, `format_timecode` | `crates/app_time/src/timecode.rs` |
| Time in another frame rate | `Fps::convert` | `crates/app_time/src/lib.rs` |
