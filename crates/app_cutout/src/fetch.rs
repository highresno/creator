//! What has to be fetched the first time: the models and the library that runs them. Each is named by exactly the
//! version that was tried, and checked against what it was then. Nothing of it is in the app or in its repository.

use crate::fault::CutoutFault;
use crate::order::Edge;
use app_update::{FetchFault, fetch_file, quiet, sha256};
use std::path::Path;

struct Part {
    /// Only for this kind of edge. `None` = nothing works without it.
    only: Option<Edge>,
    from: &'static str,
    path: &'static str,
    /// Of what is fetched.
    sum: &'static str,
    bytes: u64,
    /// The name it gets here.
    file: &'static str,
    /// It is a package, and only this file in it is wanted.
    package: bool,
}

const FOLLOW: &str = "https://huggingface.co/diffusionstudio/sam2.1-base-plus-video-onnx-fp16/resolve/386b83e09a774fe2782d86fd1b8cb5aaf718aa9d/";
const HAIR: &str =
    "https://huggingface.co/kurzemnieks/matanyone2-onnx/resolve/4161494ce230fb6a7b271057e1f32c72f39a50b1/";
const SOFT: &str =
    "https://huggingface.co/leafwork-pbr/vitmatte-s-onnx/resolve/18ab5027fe725ef8f6616e1518075ea2f5ff88e4/";
const PACKAGES: &str = "https://api.nuget.org/v3-flatcontainer/";

const fn model(
    only: Option<Edge>,
    from: &'static str,
    (path, file): (&'static str, &'static str),
    sum: &'static str,
    bytes: u64,
) -> Part {
    Part { only, from, path, sum, bytes, file, package: false }
}

/// For the graphics card on Windows.
const RUNTIME: [Part; 2] = [
    Part {
        only: None,
        from: PACKAGES,
        path: "microsoft.ml.onnxruntime.directml/1.24.4/microsoft.ml.onnxruntime.directml.1.24.4.nupkg",
        sum: "57e9f11b73437bef7a309496135d4c1f96b1a8e9ddba60013fa27bfc1d788681",
        bytes: 12_458_649,
        file: "runtimes/win-x64/native/onnxruntime.dll",
        package: true,
    },
    Part {
        only: None,
        from: PACKAGES,
        path: "microsoft.ai.directml/1.15.4/microsoft.ai.directml.1.15.4.nupkg",
        sum: "4e7cb7ddce8cf837a7a75dc029209b520ca0101470fcdf275c1f49736a3615b9",
        bytes: 202_292_617,
        file: "bin/x64-win/DirectML.dll",
        package: true,
    },
];

const MODELS: [Part; 12] = [
    model(
        None,
        FOLLOW,
        ("constants.json", "constants.json"),
        "56f2a2e17741a630099113314e8a0b722fc04e48956320c02401c603acf0d3fb",
        9857,
    ),
    model(
        None,
        FOLLOW,
        ("onnx/vision_encoder.onnx", "vision_encoder.onnx"),
        "3cdc1e01c96f31e356b63a569676087deb1e85b08ef79d2edb8aec1fe9be19fc",
        155_490_079,
    ),
    model(
        None,
        FOLLOW,
        ("onnx/mask_decoder.onnx", "mask_decoder.onnx"),
        "874459f8436730bc8f9c8808263a6d8c8065437da6858726a10c373b873b8c6f",
        8_910_345,
    ),
    model(
        None,
        FOLLOW,
        ("onnx/memory_encoder.onnx", "memory_encoder.onnx"),
        "9fad9ee8c08629033bc72a8ef0cce91fb5389a4a6c18a8ea733e685cc57c839f",
        2_807_648,
    ),
    model(
        None,
        FOLLOW,
        ("onnx/memory_attention.onnx", "memory_attention.onnx"),
        "457232835ef18b7c658a3c8af9dffb4578ac4af433249840886f3ff399c15742",
        16_169_156,
    ),
    model(
        None,
        FOLLOW,
        ("onnx/pointer_tpos.onnx", "pointer_tpos.onnx"),
        "0f308871196f4312a4aec65ce62f99cb341cd4e7516fbf7bc13bc8d4d111bc14",
        34_228,
    ),
    model(
        Some(Edge::Hair),
        HAIR,
        ("onnx/ma2_encode.onnx", "ma2_encode.onnx"),
        "22e94e6146b743b6863b248dd8245ee52071f168e41350bfc9f823c4258671fa",
        37_637_855,
    ),
    model(
        Some(Edge::Hair),
        HAIR,
        ("onnx/ma2_mask_encode.onnx", "ma2_mask_encode.onnx"),
        "da5759f81ab79990386227ca67cf55376be3696d82fa7c909bbc5bbdb12af850",
        36_479_474,
    ),
    model(
        Some(Edge::Hair),
        HAIR,
        ("onnx/ma2_affinity.onnx", "ma2_affinity.onnx"),
        "4418d0766a0f8ab08d2686d232f47a2ad76e683bba266e6e4234747eecc4ad33",
        3102,
    ),
    model(
        Some(Edge::Hair),
        HAIR,
        ("onnx/ma2_read_tail.onnx", "ma2_read_tail.onnx"),
        "a02626ee686fb641e367a432d2d5c65b85921c3ee058a1d864bab8a20ad9873d",
        48_418_782,
    ),
    model(
        Some(Edge::Hair),
        HAIR,
        ("onnx/ma2_decode.onnx", "ma2_decode.onnx"),
        "c702b0227ad0fa0e8aef81e2aee5776d04fcfcc85c5ca4dac0abc1c53a016005",
        19_394_887,
    ),
    model(
        Some(Edge::Soft),
        SOFT,
        ("vitmatte_s.onnx", "vitmatte_s.onnx"),
        "f24c6e68f7f98e89c3e4ea6ae663e3a931c0b845f07380fa3f0661991f210393",
        114_497_358,
    ),
];

impl Part {
    /// Without the folders it had where it came from.
    fn name(&self) -> &'static str {
        self.file.rsplit('/').next().unwrap_or(self.file)
    }
}

/// What is to be done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Needs {
    /// Something is followed, and gets this kind of edge.
    Cutout(Edge),
    /// Only the edge of something that is cut out already.
    Matte,
}

impl Needs {
    fn model(self, part: &Part) -> bool {
        match self {
            Self::Cutout(edge) => part.only.is_none_or(|only| only == edge),
            Self::Matte => part.only == Some(Edge::Soft),
        }
    }
}

/// Fetches what this and is not here. `tell` hears how many bytes have come and how many there are,
/// and says no when nobody waits any more.
pub(crate) fn all_for(
    what: Needs,
    (runtime, models): (&Path, &Path),
    tell: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<(), CutoutFault> {
    let library = RUNTIME.iter().filter(|_| cfg!(windows)).map(|part| (runtime, part));
    let missing: Vec<_> = library
        .chain(MODELS.iter().filter(|part| what.model(part)).map(|part| (models, part)))
        // It gets its name only when it is whole and right.
        .filter(|(folder, part)| !folder.join(part.name()).is_file())
        .collect();
    let all = missing.iter().map(|(_, part)| part.bytes).sum();
    let mut done = 0;
    for (folder, part) in missing {
        std::fs::create_dir_all(folder).map_err(|e| CutoutFault::disk(folder, &e))?;
        fetch(part, folder, &mut |bytes| tell(done + bytes, all))?;
        done += part.bytes;
    }
    Ok(())
}

fn fetch(part: &Part, folder: &Path, tell: &mut dyn FnMut(u64) -> bool) -> Result<(), CutoutFault> {
    let (file, coming) = (folder.join(part.name()), folder.join(format!("{}.part", part.name())));
    fetch_file(&format!("{}{}", part.from, part.path), &coming, &mut *tell).map_err(|why| match why {
        FetchFault::Canceled => CutoutFault::Canceled,
        FetchFault::Offline => CutoutFault::Offline,
        // It does not come by waiting.
        FetchFault::NotThere => CutoutFault::Damaged(part.path.to_owned()),
        FetchFault::Disk => {
            let _ = std::fs::remove_file(&coming);
            CutoutFault::Disk(coming.display().to_string())
        }
    })?;
    let sum = sha256(&coming).map_err(|e| CutoutFault::disk(&coming, &e))?;
    if sum != part.sum {
        let _ = std::fs::remove_file(&coming);
        return Err(CutoutFault::Damaged(part.path.to_owned()));
    }
    if !part.package {
        return std::fs::rename(&coming, &file).map_err(|e| CutoutFault::disk(&file, &e));
    }
    // Part of Windows, and it reads such packages.
    let unpacked = folder.join("unpacked");
    std::fs::create_dir_all(&unpacked).map_err(|e| CutoutFault::disk(&unpacked, &e))?;
    let ended = quiet("tar").arg("-xf").arg(&coming).arg("-C").arg(&unpacked).arg(part.file).status();
    let is_out = ended.is_ok_and(|status| status.success());
    let moved = is_out.then(|| std::fs::rename(unpacked.join(part.file), &file));
    let _ = std::fs::remove_dir_all(&unpacked);
    let _ = std::fs::remove_file(&coming);
    match moved {
        Some(Ok(())) => Ok(()),
        Some(Err(why)) => Err(CutoutFault::disk(&file, &why)),
        None => Err(CutoutFault::Damaged(part.path.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_is_named_by_one_version_and_checked() {
        for part in RUNTIME.iter().chain(&MODELS) {
            assert!(part.sum.len() == 64 && part.sum.bytes().all(|b| b.is_ascii_hexdigit()), "{}", part.path);
            assert!(part.from.starts_with("https://") && !part.from.contains("/main/") && part.bytes > 0);
        }
        let mut names: Vec<_> = RUNTIME.iter().chain(&MODELS).map(Part::name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 14);
    }

    #[test]
    fn what_is_here_is_not_fetched_again() {
        let folder = tempfile::tempdir().unwrap();
        for part in RUNTIME.iter().chain(&MODELS).filter(|p| p.only != Some(Edge::Soft)) {
            std::fs::write(folder.path().join(part.name()), "").unwrap();
        }
        let places = (folder.path(), folder.path());
        let quiet = |what| all_for(what, places, &mut |_, _| panic!("it fetches"));
        assert_eq!(quiet(Needs::Cutout(Edge::Hair)), Ok(()));
        std::fs::remove_file(folder.path().join("ma2_decode.onnx")).unwrap();
        std::fs::write(folder.path().join("vitmatte_s.onnx"), "").unwrap();
        assert_eq!(quiet(Needs::Matte), Ok(()), "it needs nothing that follows");
    }
}
