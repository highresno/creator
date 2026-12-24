//! The file the Claude app installs: a zip with a list of what is in it and the bridge. Its form is described at
//! github.com/anthropics/mcpb. Nothing in it is squeezed, so no library is needed to write it.

use super::connect::{name_in_lists, name_on_screen};
use app_line::for_ai::VERSION;
use serde_json::json;
use std::path::Path;

const SIGN: &[u8] = include_bytes!("../../icon/app.png");

/// `folder` = what the bridge shares with the app.
pub(super) fn bundle(bridge: &[u8], folder: &Path) -> Vec<u8> {
    let program = if cfg!(windows) { "server/app_bridge.exe" } else { "server/app_bridge" };
    let manifest = json!({
        "manifest_version": "0.3",
        "name": name_in_lists(),
        "display_name": name_on_screen(),
        "version": format!("{VERSION}.0.0"),
        "description": format!("Work in {} on this computer: read, change, look at and export the open project.", name_on_screen()),
        "author": { "name": name_on_screen() },
        "icon": "icon.png",
        "server": {
            "type": "binary",
            "entry_point": program,
            "mcp_config": { "command": format!("${{__dirname}}/{program}"), "args": [folder], "env": {} },
        },
        "tools_generated": true,
        "compatibility": { "platforms": [if cfg!(windows) { "win32" } else { "linux" }] },
    });
    zip(&[("manifest.json", manifest.to_string().as_bytes()), ("icon.png", SIGN), (program, bridge)])
}

/// Names and bytes, as they are.
fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let (mut out, mut list) = (Vec::new(), Vec::new());
    for (name, bytes) in files {
        let starts = out.len() as u32;
        let size = bytes.len() as u32;
        // Version 2.0, no flags, not squeezed, no time, 1 January 1980. Then what must fit the bytes.
        let mut about = Vec::new();
        [20_u16, 0, 0, 0, 0x21].into_iter().for_each(|n| about.extend(n.to_le_bytes()));
        [crc32fast::hash(bytes), size, size].into_iter().for_each(|n| about.extend(n.to_le_bytes()));
        about.extend((name.len() as u16).to_le_bytes());
        about.extend([0; 2]);
        out.extend(b"PK\x03\x04");
        out.extend(&about);
        out.extend(name.as_bytes());
        out.extend(*bytes);
        // Made by Unix, so that the program may be run there.
        list.extend(b"PK\x01\x02\x14\x03");
        list.extend(&about);
        list.extend([0; 6]);
        list.extend((0o100_755_u32 << 16).to_le_bytes());
        list.extend(starts.to_le_bytes());
        list.extend(name.as_bytes());
    }
    let (count, starts) = (files.len() as u16, out.len() as u32);
    out.extend(&list);
    out.extend(b"PK\x05\x06\0\0\0\0");
    [count, count].into_iter().for_each(|n| out.extend(n.to_le_bytes()));
    [list.len() as u32, starts].into_iter().for_each(|n| out.extend(n.to_le_bytes()));
    out.extend([0; 2]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_stands_where_the_list_says() {
        let whole = zip(&[("a.txt", b"first"), ("b/c.txt", b"")]);
        let number = |at: usize| u32::from_le_bytes([whole[at], whole[at + 1], whole[at + 2], whole[at + 3]]) as usize;
        let end = whole.len() - 22;
        assert_eq!((&whole[end..end + 4], whole[end + 10]), (&b"PK\x05\x06"[..], 2));
        let list = number(end + 16);
        assert_eq!((&whole[list..list + 4], list + number(end + 12)), (&b"PK\x01\x02"[..], end));
        // The first has 46 bytes about it before its name.
        let (first, second) = (number(list + 42), number(list + 46 + 5 + 42));
        assert_eq!((first, &whole[30..35], &whole[35..40]), (0, &b"a.txt"[..], &b"first"[..]));
        assert_eq!(&whole[second + 30..second + 37], b"b/c.txt");
        assert_eq!(number(14), crc32fast::hash(b"first") as usize);
    }
}
