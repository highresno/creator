//! `cargo xtask libs` builds the one library we do not write ourselves: FFmpeg, for reading and writing video formats.
//! Pinned to one commit, only the formats we use, without the GPL parts, and linked into the app: nothing to install.

use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCE: &str = "https://github.com/FFmpeg/FFmpeg";
/// Release 9.1. A new commit or another list below: raise the number in `.cargo/config.toml`.
const COMMIT: &str = "74e4393595cf2b5857f0da925c4e0dd74ea306e5";

/// What pictures stored as PNG are packed with. Release 1.3.1.
const ZLIB: &str = "https://github.com/madler/zlib";
const ZLIB_COMMIT: &str = "51b7f2abdade71cd9bb0e7a373ef2610ec6f9daf";

/// How to ask an NVIDIA card to pack and unpack films. Only headers: the driver has the rest. Release 12.1.14.0, which
/// asks for a driver from 2023 or later.
const NVIDIA: &str = "https://github.com/FFmpeg/nv-codec-headers";
const NVIDIA_COMMIT: &str = "1889e62e2d35ff7aa9baca2bceb14f053785e6f1";

const ZLIB_PARTS: [(&str, &str); 11] = [
    ("adler32.c", "adler32.o"),
    ("compress.c", "compress.o"),
    ("crc32.c", "crc32.o"),
    ("deflate.c", "deflate.o"),
    ("infback.c", "infback.o"),
    ("inffast.c", "inffast.o"),
    ("inflate.c", "inflate.o"),
    ("inftrees.c", "inftrees.o"),
    ("trees.c", "trees.o"),
    ("uncompr.c", "uncompr.o"),
    ("zutil.c", "zutil.o"),
];

pub const LINUX: &str = "x86_64-unknown-linux-gnu";
pub const WINDOWS: &str = "x86_64-pc-windows-gnu";

const DECODERS: &str = "prores,h264,hevc,dnxhd,cfhd,mjpeg,mpeg4,mpeg2video,vp8,vp9,qtrle,v210,rawvideo,png,\
    av1_cuvid,\
    aac,mp3float,ac3,eac3,flac,alac,opus,vorbis,\
    pcm_s16le,pcm_s16be,pcm_s24le,pcm_s24be,pcm_s32le,pcm_s32be,pcm_f32le,pcm_f32be,pcm_f64le,pcm_u8,pcm_s8,pcm_bluray";
const DEMUXERS: &str = "mov,mxf,matroska,mpegts,avi,wav,w64,aiff,caf,mp3,aac,flac,ogg";
const PARSERS: &str = "h264,hevc,av1,mpegaudio,aac,ac3,flac,opus,vorbis,mpeg4video,mpegvideo,mjpeg,vp8,vp9,dnxhd";
/// `mpeg4` is for the tests alone: a computer without an NVIDIA card makes the same kind of file with it.
const ENCODERS: &str = "prores_ks,h264_nvenc,hevc_nvenc,av1_nvenc,mpeg4,aac,pcm_s24le,pcm_s16le,pcm_f32le";
const MUXERS: &str = "mov,mp4,wav";
/// `extract_extradata` and `vp9_superframe_split` are what the demuxers and decoders above ask for by themselves.
const FILTERS: &str = "extract_extradata,vp9_superframe_split,aac_adtstoasc,h264_mp4toannexb,hevc_mp4toannexb";

/// Builds what is missing for this system. Does nothing when it is there.
pub fn ensure(target: &str) -> bool {
    match build(target) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("FFmpeg for {target}: {e}");
            false
        }
    }
}

fn build(target: &str) -> Result<(), String> {
    let place = place(target)?;
    if place.join("lib/pkgconfig/libavutil.pc").exists() {
        return Ok(());
    }
    println!("> building FFmpeg for {target}, once (a few minutes)");
    let work = place.with_extension("work");
    let source = work.join("source");
    let _ = std::fs::remove_dir_all(&work);
    fetch(&source, SOURCE, COMMIT)?;
    let zlib = zlib(&work, target)?;

    let nvidia = nvidia(&work)?;

    // Installed beside its place and then moved, so a build that was cut off is never taken for a finished one.
    let done = work.join("done");
    let options = options(target, &place, &zlib, &nvidia);
    run(&source, "./configure", &options.iter().map(String::as_str).collect::<Vec<_>>())?;
    check_parts(&source)?;
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    run(&source, "make", &["--quiet", &format!("-j{cores}")])?;
    run(&source, "make", &["--quiet", "install", &format!("DESTDIR={}", done.display())])?;
    let built = done.join(place.strip_prefix("/").unwrap_or(&place));
    // Into the library that needs it: then whoever links that one has it, and nobody has to know.
    let codec = built.join("lib/libavcodec.a").display().to_string();
    run(&zlib, &format!("{}ar", tools(target)), &[&["rs", codec.as_str()][..], &ZLIB_PARTS.map(|p| p.1)].concat())?;
    for name in ["libavcodec", "libavformat", "libavutil"] {
        let recipe = built.join(format!("lib/pkgconfig/{name}.pc"));
        let words = std::fs::read_to_string(&recipe).map_err(|e| format!("{}: {e}", recipe.display()))?;
        std::fs::write(&recipe, words.replace(" -lz", "")).map_err(|e| format!("{}: {e}", recipe.display()))?;
    }
    // Asks for a header that comes with newer Windows kits only. We do not use it.
    let _ = std::fs::remove_file(built.join("include/libavutil/hwcontext_d3d12va.h"));
    std::fs::rename(&built, &place).map_err(|e| format!("{}: {e}", built.display()))?;
    std::fs::remove_dir_all(&work).map_err(|e| e.to_string())
}

/// For his PC, which has none of the tools that build it: `target/library-<recipe>.tar.gz`.
pub fn pack() -> bool {
    let done = place(WINDOWS).and_then(|place| {
        let recipe = place.parent().and_then(Path::file_name).ok_or("the recipe has no name")?.to_string_lossy();
        let work = Path::new("target").join("library");
        let _ = std::fs::remove_dir_all(&work);
        std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
        run(Path::new("."), "cp", &["-r", &place.display().to_string(), &work.join("all").display().to_string()])?;
        // Where the bindings are told the folder and not the recipe, they leave out the library that the first one needs.
        let script = "create both.a\naddlib libavcodec.a\naddlib libswresample.a\nsave\nend\n";
        let lib = work.join("all/lib");
        std::fs::write(lib.join("join"), script).map_err(|e| e.to_string())?;
        run(&lib, "sh", &["-c", &format!("{}ar -M < join && mv both.a libavcodec.a && rm join", tools(WINDOWS))])?;
        let packed = format!("target/library-{recipe}.tar.gz");
        run(Path::new("."), "tar", &["-czf", &packed, "-C", &work.join("all").display().to_string(), "."])?;
        println!("packed: {packed}");
        Ok(())
    });
    done.inspect_err(|e: &String| eprintln!("the library could not be packed: {e}")).is_ok()
}

fn fetch(into: &Path, from: &str, commit: &str) -> Result<(), String> {
    std::fs::create_dir_all(into).map_err(|e| e.to_string())?;
    run(into, "git", &["init", "--quiet"])?;
    run(into, "git", &["fetch", "--quiet", "--depth", "1", from, commit])?;
    run(into, "git", &["-c", "advice.detachedHead=false", "checkout", "--quiet", "FETCH_HEAD"])
}

/// Its own recipe is another for each system, and it is only a handful of files.
fn zlib(work: &Path, target: &str) -> Result<PathBuf, String> {
    let folder = work.join("zlib");
    fetch(&folder, ZLIB, ZLIB_COMMIT)?;
    let files = ZLIB_PARTS.map(|p| p.0);
    run(&folder, &format!("{}gcc", tools(target)), &[&["-O3", "-fPIC", "-DHAVE_UNISTD_H", "-c"][..], &files].concat())?;
    // For FFmpeg to try, when it finds out what there is.
    run(&folder, &format!("{}ar", tools(target)), &[&["rcs", "libz.a"][..], &ZLIB_PARTS.map(|p| p.1)].concat())?;
    Ok(folder)
}

/// Its headers, and a program that tells where they are.
fn nvidia(work: &Path) -> Result<PathBuf, String> {
    let folder = work.join("nvidia");
    fetch(&folder, NVIDIA, NVIDIA_COMMIT)?;
    let place = std::path::absolute(&folder).map_err(|e| e.to_string())?;
    run(&folder, "make", &["--quiet", "all", &format!("PREFIX={}", place.display())])?;
    let asks = place.join("where");
    let script = format!("#!/bin/sh\nPKG_CONFIG_PATH='{}' exec pkg-config \"$@\"\n", place.display());
    std::fs::write(&asks, script).map_err(|e| e.to_string())?;
    run(&folder, "chmod", &["+x", "where"])?;
    Ok(place)
}

/// Configure leaves out a part that needs something else that is turned off, and says nothing.
fn check_parts(source: &Path) -> Result<(), String> {
    let list = std::fs::read_to_string(source.join("config_components.h")).map_err(|e| e.to_string())?;
    let kinds = [("DECODER", DECODERS), ("DEMUXER", DEMUXERS), ("PARSER", PARSERS), ("ENCODER", ENCODERS)];
    for (kind, names) in kinds.into_iter().chain([("MUXER", MUXERS), ("BSF", FILTERS)]) {
        for name in names.split(',') {
            let line = format!("#define CONFIG_{}_{kind} 1", name.to_uppercase());
            if !list.lines().any(|l| l == line) {
                return Err(format!("the {} {name} was left out", kind.to_lowercase()));
            }
        }
    }
    Ok(())
}

/// `.cargo/config.toml` says where; the build script of the bindings reads the same line.
fn place(target: &str) -> Result<PathBuf, String> {
    let name = format!("PKG_CONFIG_PATH_{}", target.replace('-', "_"));
    let path = std::env::var(&name).map_err(|_| format!("{name} is not in .cargo/config.toml"))?;
    let place = Path::new(&path).ancestors().nth(2).ok_or("the path in .cargo/config.toml is too short")?;
    Ok(place.to_owned())
}

/// What stands before the names of the tools that build for this system.
fn tools(target: &str) -> &'static str {
    if target == WINDOWS { "x86_64-w64-mingw32-" } else { "" }
}

fn options(target: &str, place: &Path, zlib: &Path, nvidia: &Path) -> Vec<String> {
    let mut out: Vec<String> = [
        "--disable-everything",
        "--disable-autodetect",
        "--disable-programs",
        "--disable-doc",
        "--disable-debug",
        "--disable-network",
        "--disable-avdevice",
        "--disable-avfilter",
        "--enable-static",
        "--enable-pic",
        "--enable-protocol=file",
        "--enable-zlib",
        "--enable-ffnvcodec",
        "--enable-nvenc",
        "--enable-cuvid",
    ]
    .map(str::to_owned)
    .to_vec();
    out.push(format!("--prefix={}", place.display()));
    // It asks this program where the headers are, and for Windows it would look for one with another name.
    out.push(format!("--pkg-config={}", nvidia.join("where").display()));
    out.push(format!("--extra-cflags=-I{} -I{}", zlib.display(), nvidia.join("include").display()));
    out.push(format!("--extra-ldflags=-L{}", zlib.display()));
    let lists = [("decoder", DECODERS), ("demuxer", DEMUXERS), ("parser", PARSERS), ("encoder", ENCODERS)];
    for (kind, names) in lists.into_iter().chain([("muxer", MUXERS), ("bsf", FILTERS)]) {
        out.push(format!("--enable-{kind}={names}"));
    }
    if target == WINDOWS {
        out.extend(["--target-os=mingw32", "--arch=x86_64", "--enable-w32threads"].map(str::to_owned));
        out.push(format!("--cross-prefix={}", tools(target)));
    }
    out
}

fn run(folder: &Path, program: &str, args: &[&str]) -> Result<(), String> {
    match Command::new(program).args(args).current_dir(folder).stdout(std::process::Stdio::null()).status() {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("{program} failed ({status}); see above")),
        Err(e) => Err(format!("{program} can not be run: {e}. It needs git, make, gcc, nasm and clang")),
    }
}
