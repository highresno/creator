//! Which colours a file says it has. The names are the code names of the prototype's one list of profiles.

use app_media_ffi::ffmpeg::util::color::{Primaries, TransferCharacteristic as Curve};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub(crate) fn of_tags(primaries: Primaries, curve: Curve) -> Option<&'static str> {
    Some(match (primaries, curve) {
        (_, Curve::SMPTE2084) => "rec2100_pq",
        (_, Curve::ARIB_STD_B67) => "rec2100_hlg",
        (_, Curve::Linear) => "linear",
        (Primaries::BT2020, _) => "rec2020",
        (Primaries::SMPTE431 | Primaries::SMPTE432, _) => "display_p3",
        (_, Curve::IEC61966_2_1) => "srgb",
        (Primaries::BT709, _) => "rec709",
        _ => return None,
    })
}

/// The same from the numbers in a PNG (H.273).
fn of_numbers(primaries: u8, curve: u8) -> Option<&'static str> {
    Some(match (primaries, curve) {
        (_, 16) => "rec2100_pq",
        (_, 18) => "rec2100_hlg",
        (_, 8) => "linear",
        (9, _) => "rec2020",
        (11 | 12, _) => "display_p3",
        (_, 13) => "srgb",
        (1, _) => "rec709",
        _ => return None,
    })
}

/// By its name, as pictures from cameras, phones and Photoshop carry it.
pub(crate) fn of_icc(icc: &[u8]) -> Option<&'static str> {
    // A table of 12 bytes for each part: its name, where it is and how long. `desc` is what the profile is called.
    let number = |at: usize| Some(u32::from_be_bytes(*icc.get(at..)?.first_chunk()?) as usize);
    let count = number(128)?.min(100);
    let entry = (0..count).map(|i| 132 + i * 12).find(|at| icc.get(*at..at + 4) == Some(b"desc"))?;
    let start = number(entry + 4)?;
    let name = icc.get(start..start.checked_add(number(entry + 8)?)?)?;
    // The name is in UTF-16 in newer profiles and in plain letters in older ones.
    let text: String = name.iter().filter(|b| **b != 0).map(|b| char::from(*b)).collect();
    let names = [
        ("Display P3", "display_p3"),
        ("P3 D65", "display_p3"),
        ("2020", "rec2020"),
        ("Adobe RGB", "adobe_rgb"),
        ("ProPhoto", "prophoto"),
        ("ROMM", "prophoto"),
        ("Linear", "linear"),
        ("linear", "linear"),
        ("sRGB", "srgb"),
    ];
    names.into_iter().find(|(name, _)| text.contains(name)).map(|(_, code)| code)
}

/// The `cICP` part of a PNG, which stands before its pixels.
pub(crate) fn of_png(start: &[u8]) -> Option<&'static str> {
    let at = start.windows(4).position(|w| w == b"cICP")? + 4;
    of_numbers(*start.get(at)?, *start.get(at + 1)?)
}

/// Sony writes the log format as text: inside an MP4, or beside an MXF as `<name>M01.XML`.
pub(crate) fn of_sony(path: &Path) -> Option<&'static str> {
    let inside = mp4_text(path);
    let beside = || {
        let name = path.file_stem()?.to_str()?;
        std::fs::read_to_string(path.with_file_name(format!("{name}M01.XML"))).ok()
    };
    sony_profile(&inside?).or_else(|| sony_profile(&beside()?))
}

fn sony_profile(text: &str) -> Option<&'static str> {
    let value = |name: &str| {
        let rest = text.split_once(name)?.1.split_once("value=\"")?.1;
        Some(rest.split_once('"')?.0.to_lowercase())
    };
    let curve = value("CaptureGammaEquation\"")?;
    let primaries = value("CaptureColorPrimaries\"").unwrap_or_default();
    match curve.as_str() {
        c if c.starts_with("s-log3") && (c.contains("cine") || primaries.contains("cine")) => Some("slog3_sgamut3cine"),
        c if c.starts_with("s-log3") => Some("slog3_sgamut3"),
        "rec2100-hlg" => Some("rec2100_hlg"),
        "rec2100-pq" => Some("rec2100_pq"),
        _ => None,
    }
}

/// The text in the `meta` boxes of an MP4. The pictures are jumped over. Empty when it is another kind of file.
fn mp4_text(path: &Path) -> Option<String> {
    const MOST: u64 = 4 << 20;
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    let mut text = String::new();
    let mut at = 0;
    for _ in 0..64 {
        let mut head = [0; 16];
        if at + 16 > length || file.seek(SeekFrom::Start(at)).is_err() || file.read_exact(&mut head).is_err() {
            break;
        }
        let [a, b, c, d, kind @ .., _, _, _, _, _, _, _, _] = head;
        let size = match u32::from_be_bytes([a, b, c, d]) {
            0 => length - at,
            1 => u64::from_be_bytes(head.last_chunk::<8>().copied().unwrap_or_default()),
            n => u64::from(n),
        };
        if size < 8 {
            break;
        }
        if &kind == b"meta" {
            let mut bytes = Vec::new();
            file.seek(SeekFrom::Start(at)).ok()?;
            file.by_ref().take(size.min(MOST)).read_to_end(&mut bytes).ok()?;
            text.push_str(&String::from_utf8_lossy(&bytes));
        }
        at = at.saturating_add(size);
    }
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_is_known_by_its_name_and_not_by_the_year_it_was_made() {
        let profile = |name: &str| {
            let (name, other) = (format!("desc    {name}"), "text    Copyright 2020");
            let mut icc = vec![0; 128];
            icc.extend(2_u32.to_be_bytes());
            for (kind, at, long) in [(b"cprt", 156, other.len()), (b"desc", 156 + other.len(), name.len())] {
                icc.extend(kind);
                icc.extend((at as u32).to_be_bytes());
                icc.extend((long as u32).to_be_bytes());
            }
            icc.extend(other.bytes().chain(name.bytes()));
            icc
        };
        assert_eq!(of_icc(&profile("sRGB IEC61966-2.1")), Some("srgb"));
        assert_eq!(of_icc(&profile("Rec. ITU-R BT.2020-1")), Some("rec2020"));
        assert_eq!(of_icc(&profile("Adobe RGB (1998)")), Some("adobe_rgb"));
        assert_eq!(of_icc(&profile("ProPhoto RGB")), Some("prophoto"));
        assert_eq!(of_icc(&profile("Camera RGB")), None);
        assert_eq!(of_icc(b"cut off"), None);
    }

    #[test]
    fn sony_log_is_found_in_its_text() {
        let xml = |curve: &str, primaries: &str| {
            format!(
                "<Item name=\"CaptureGammaEquation\" value=\"{curve}\"/>\
                 <Item name=\"CaptureColorPrimaries\" value=\"{primaries}\"/>"
            )
        };
        assert_eq!(sony_profile(&xml("s-log3-cine", "s-gamut3-cine")), Some("slog3_sgamut3cine"));
        assert_eq!(sony_profile(&xml("s-log3", "s-gamut3-cine")), Some("slog3_sgamut3cine"));
        assert_eq!(sony_profile(&xml("s-log3", "s-gamut3")), Some("slog3_sgamut3"));
        assert_eq!(sony_profile(&xml("rec2100-hlg", "rec2020")), Some("rec2100_hlg"));
        assert_eq!(sony_profile(&xml("rec709", "rec709")), None);
        assert_eq!(sony_profile("nothing"), None);
    }

    #[test]
    fn sony_text_is_read_inside_an_mp4_and_beside_an_mxf() {
        let dir = tempfile::tempdir().unwrap();
        let xml = "<Item name=\"CaptureGammaEquation\" value=\"s-log3-cine\"/>";
        let part = |kind: &[u8], body: &[u8]| {
            let size = u32::try_from(body.len() + 8).unwrap();
            [&size.to_be_bytes(), kind, body].concat()
        };
        let mp4 = dir.path().join("C0001.MP4");
        std::fs::write(
            &mp4,
            [part(b"ftyp", b"XAVC1234"), part(b"mdat", &[7; 99]), part(b"meta", xml.as_bytes())].concat(),
        )
        .unwrap();
        assert_eq!(of_sony(&mp4), Some("slog3_sgamut3cine"));

        let mxf = dir.path().join("A001.MXF");
        std::fs::write(&mxf, [6; 40]).unwrap();
        assert_eq!(of_sony(&mxf), None);
        std::fs::write(dir.path().join("A001M01.XML"), xml).unwrap();
        assert_eq!(of_sony(&mxf), Some("slog3_sgamut3cine"));
    }
}
