//! `cargo xtask libs` builds the one library we do not write ourselves: FFmpeg, for reading and writing video formats.
//! Pinned to one commit, only the formats we use, without the GPL parts, and linked into the app: nothing to install.

use std::path::{Path, PathBuf};
use std::process::Command;

const SOURCE: &str = "https://github.com/FFmpeg/FFmpeg";
/// Release 9.1. A new commit or another list below: raise the number in `.cargo/config.toml`.
const COMMIT: &str = "74e4393595cf2b5857f0da925c4e0dd74ea306e5";

pub const LINUX: &str = "x86_64-unknown-linux-gnu";
pub const WINDOWS: &str = "x86_64-pc-windows-gnu";

const DECODERS: &str = "prores,h264,hevc,dnxhd,cfhd,mjpeg,mpeg4,mpeg2video,vp8,vp9,qtrle,v210,rawvideo,\
    aac,mp3float,ac3,eac3,flac,alac,opus,vorbis,\
    pcm_s16le,pcm_s16be,pcm_s24le,pcm_s24be,pcm_s32le,pcm_s32be,pcm_f32le,pcm_f32be,pcm_f64le,pcm_u8,pcm_s8,pcm_bluray";
const DEMUXERS: &str = "mov,mxf,matroska,mpegts,avi,wav,w64,aiff,caf,mp3,aac,flac,ogg";
const PARSERS: &str = "h264,hevc,mpegaudio,aac,ac3,flac,opus,vorbis,mpeg4video,mpegvideo,mjpeg,vp8,vp9,dnxhd";
const ENCODERS: &str = "prores_ks,pcm_s24le,pcm_s16le,pcm_f32le";
const MUXERS: &str = "mov,wav";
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
    std::fs::create_dir_all(&source).map_err(|e| e.to_string())?;
    run(&source, "git", &["init", "--quiet"])?;
    run(&source, "git", &["fetch", "--quiet", "--depth", "1", SOURCE, COMMIT])?;
    run(&source, "git", &["-c", "advice.detachedHead=false", "checkout", "--quiet", "FETCH_HEAD"])?;

    // Installed beside its place and then moved, so a build that was cut off is never taken for a finished one.
    let done = work.join("done");
    let options = options(target, &place);
    run(&source, "./configure", &options.iter().map(String::as_str).collect::<Vec<_>>())?;
    check_parts(&source)?;
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get());
    run(&source, "make", &["--quiet", &format!("-j{cores}")])?;
    run(&source, "make", &["--quiet", "install", &format!("DESTDIR={}", done.display())])?;
    let built = done.join(place.strip_prefix("/").unwrap_or(&place));
    // Asks for a header that comes with newer Windows kits only. We do not use it.
    let _ = std::fs::remove_file(built.join("include/libavutil/hwcontext_d3d12va.h"));
    std::fs::rename(&built, &place).map_err(|e| format!("{}: {e}", built.display()))?;
    std::fs::remove_dir_all(&work).map_err(|e| e.to_string())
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

fn options(target: &str, place: &Path) -> Vec<String> {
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
    ]
    .map(str::to_owned)
    .to_vec();
    out.push(format!("--prefix={}", place.display()));
    let lists = [("decoder", DECODERS), ("demuxer", DEMUXERS), ("parser", PARSERS), ("encoder", ENCODERS)];
    for (kind, names) in lists.into_iter().chain([("muxer", MUXERS), ("bsf", FILTERS)]) {
        out.push(format!("--enable-{kind}={names}"));
    }
    if target == WINDOWS {
        let cross =
            ["--target-os=mingw32", "--arch=x86_64", "--cross-prefix=x86_64-w64-mingw32-", "--enable-w32threads"];
        out.extend(cross.map(str::to_owned));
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
