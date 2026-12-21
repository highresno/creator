// Clip bounds are comp frames [in, out). Source offsets are seconds.
// Keep source time independent of the clip's position on the timeline.
function sourceTime(layer, frame, fps) {
  return (layer.sourceStart ?? 0) + (frame - layer.in) / fps;
}

function clipState(layer) {
  return {...stateOf(layer), sourceStart: layer.sourceStart ?? 0, markers: mkList(layer)};
}

// Use the original snapshot throughout a drag so reversing direction is lossless.
function trimStart(layer, frame, before = clipState(layer)) {
  const delta = frame - before.in;
  layer.sourceStart = sourceTime(before, frame, comp.fps);
  layer.markers = before.markers.map(marker => ({...marker, f: marker.f - delta}));
  layer.in = frame;
}

function splitClip(left, right, frame, before) {
  const cut = frame - before.in;
  trimStart(right, frame, before);
  left.out = frame;
  left.markers = [];
  right.markers = [];
  for (const marker of before.markers) {
    if (marker.f >= cut) {
      right.markers.push({...marker, f: marker.f - cut});
      continue;
    }
    const tail = marker.f + (marker.d || 0) - cut;
    if (tail > 0) {
      left.markers.push({...marker, d: cut - marker.f});
      right.markers.push({...marker, id: mkId(), f: 0, d: tail});
    } else {
      left.markers.push(marker);
    }
  }
}

function copyVideo(layer, original) {
  const video = original.cloneNode(false);
  video.muted = original.muted;
  video.autoplay = false;
  layer.video = video;
  video.addEventListener('loadeddata', () => {
    upload(layer, video);
    dirty = true;
    if (layers.includes(layer)) vidSync();
  }, {once:true});
  video.load();
}
