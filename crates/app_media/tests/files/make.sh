#!/bin/sh
# Makes the small films the tests read. Only needed when one is added; the films themselves are in git.
# Needs an ffmpeg with x264 and x265. Each picture has its own number in it: 8 blocks at the top, white for a 1.
set -e
cd "$(dirname "$0")"
W=192; H=112
pictures() { # number of pictures, rate
    python3 - "$1" $W $H <<'PY' | ffmpeg -v error -f rawvideo -pix_fmt gray -s ${W}x$H -r "$2" -i - -c:v rawvideo -pix_fmt gray -y /tmp/pictures.avi
import sys
n, w, h = map(int, sys.argv[1:])
for i in range(n):
    top = b"".join(bytes([235 if i >> b & 1 else 16]) * (w // 8) for b in range(8))
    row = bytes((x + i) % 160 + 40 for x in range(w))
    sys.stdout.buffer.write(top * 32 + row * (h - 32))
PY
}
# AAC without its made-up noise (pns), which is another noise after each jump.
# A tick of 10 ms at each whole second, on a quiet tone: left and right differ.
TICK="aevalsrc='if(lt(mod(t,1),0.01),0.8,0.1*sin(2*PI*220*t))|if(lt(mod(t,1),0.01),-0.8,0.1*sin(2*PI*330*t))':s=48000:d=3.2"
AVC10="-c:v libx264 -preset medium -pix_fmt yuv422p10le -crf 24 -colorspace bt709 -color_primaries bt709 -color_trc bt709"

pictures 80 25
# As XAVC S: long groups with B pictures and open ends, sound uncompressed.
ffmpeg -v error -y -i /tmp/pictures.avi -f lavfi -i "$TICK" $AVC10 -x264-params "keyint=24:min-keyint=24:bframes=2:open-gop=1:scenecut=0" -c:a pcm_s16be -shortest h264_groups.mov
# As XAVC HS: HEVC 4:2:2 10-bit.
ffmpeg -v error -y -i /tmp/pictures.avi -f lavfi -i "$TICK" -c:v libx265 -pix_fmt yuv422p10le -crf 26 -x265-params "log-level=none:keyint=24:min-keyint=24:open-gop=1:bframes=3" -tag:v hvc1 -c:a aac -aac_pns 0 -b:a 96k -shortest hevc_groups.mp4
# As XAVC I in MXF, a stream for each microphone.
ffmpeg -v error -y -i /tmp/pictures.avi -f lavfi -i "$TICK" -filter_complex "[1:a]channelsplit[l][r]" -map 0:v -map "[l]" -map "[r]" $AVC10 -x264-params "keyint=1:bframes=0" -c:a pcm_s24le -t 3.2 h264_intra.mxf
# A stream that starts at another time than 0, with sound that starts before the pictures.
ffmpeg -v error -y -itsoffset 0.48 -i /tmp/pictures.avi -f lavfi -i "$TICK" -c:v libx264 -pix_fmt yuv420p -crf 26 -g 24 -c:a aac -aac_pns 0 -b:a 96k late_pictures.ts
# Matroska counts in milliseconds.
ffmpeg -v error -y -i h264_groups.mov -c:v copy -c:a flac milliseconds.mkv
# A phone held upright: 8-bit 4:2:0, turned by the player.
ffmpeg -v error -y -i /tmp/pictures.avi -frames:v 10 -c:v libx264 -pix_fmt yuv420p -crf 20 /tmp/lying.mp4
ffmpeg -v error -y -display_rotation 90 -i /tmp/lying.mp4 -c copy upright_phone.mp4

# Full range, as from old cameras and many phones.
ffmpeg -v error -y -i /tmp/pictures.avi -frames:v 12 -c:v mjpeg -pix_fmt yuvj422p -q:v 3 full_range.mov
# Sound that goes on after the pictures, in a file that only says how long the whole is.
ffmpeg -v error -y -i /tmp/lying.mp4 -f lavfi -i "$TICK" -map 0:v -map 1:a -c:v copy -c:a flac -map_metadata -1 -fflags +bitexact -f matroska - | cat > long_sound.mkv
ffmpeg -v error -y -f lavfi -i "$TICK" -c:a libopus -b:a 32k voice.ogg

# A loud second and then almost nothing, in as many bits as each needs, and no word of how long it is.
ffmpeg -v error -y -f lavfi -i "aevalsrc='if(lt(t,1),random(0)-0.5,if(lt(mod(t,1),0.01),0.8,0))':s=44100:d=8" -c:a libmp3lame -q:a 4 -write_xing 0 -id3v2_version 0 no_length.mp3
# Half clear, as pictures to lay over others: PNG in a MOV, and VP9, whose alpha is a film of its own beside the picture.
CLEAR="color=red@0.5:s=64x36:r=25:d=0.4,format=rgba"
ffmpeg -v error -y -f lavfi -i "$CLEAR" -c:v png png_in.mov
ffmpeg -v error -y -f lavfi -i "$CLEAR" -c:v libvpx-vp9 -pix_fmt yuva420p -auto-alt-ref 0 clear.webm

pictures 60 24000/1001
ffmpeg -v error -y -i /tmp/pictures.avi $AVC10 -x264-params "keyint=48:bframes=2" film_rate.mp4
pictures 60 30
# A phone that skips pictures when it is dark: numbers 10-19 and 33 are not there.
ffmpeg -v error -y -i /tmp/pictures.avi -vf "select='not(between(n,10,19)+eq(n,33))'" -fps_mode vfr -c:v libx264 -pix_fmt yuv420p -crf 26 -g 24 uneven.mp4
ls -la
