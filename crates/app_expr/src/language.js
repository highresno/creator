// What the code he writes can say: JavaScript with the After Effects names. Runs once for each engine, before any code
// of his, and gives { run, words }. `h` is what Rust offers (host.rs). Nothing here may remember anything from one run
// to the next except through `start`, or the same frame could give another picture.
(h) => {
  "use strict";
  const { abs, floor, hypot, imul, max, min, round, pow, PI } = Math;
  const { isArray } = Array;
  const { defineProperty, freeze, getOwnPropertyDescriptor, getPrototypeOf, setPrototypeOf } = Object;
  const apply = Function.prototype.call.bind(Function.prototype.apply);
  const ownKeys = (o) => [...Object.getOwnPropertyNames(o), ...Object.getOwnPropertySymbols(o)];

  // ---------- this run ----------
  let left = Infinity; // steps that may still be taken; what is below, up to the first run, is free
  let steps = 0;
  let own, layer, comp, fps, frame, name; // whose value, on which layer, in which comp; frames count in the owner's rate
  let seed, timeless, rolls;

  function start(info) {
    [left, own, layer, comp, fps, frame, name] = info;
    steps = 0;
    seed = 0;
    timeless = false;
    rolls = 0;
  }
  const fail = (what, detail = "") => h.fail(what, String(detail));
  // In every loop and function of his (translate.rs puts it there).
  function tick() {
    if (--left < 0) h.stop();
    if ((++steps & 255) === 0 && left !== Infinity) h.clock();
  }
  function charge(work) {
    if (work > 0) left -= floor(work);
    tick();
  }

  // ---------- values that can also be asked things ----------
  // position, position[0], position.valueAtTime(1). They turn into plain values as soon as they are counted with.
  const seconds = (f) => f / fps;
  const frames = (t) => round(t * fps * 1e6) / 1e6;
  function ask(owner, key, f) {
    const [rest, value] = h.ask(owner, key, f, left);
    left = rest;
    return value;
  }

  class Prop {
    #owner;
    #key;
    constructor(owner, key) {
      this.#owner = owner;
      this.#key = key;
    }
    #at(f) {
      return ask(this.#owner, this.#key, f);
    }
    #keys() {
      charge(20);
      return h.keys(this.#owner, this.#key);
    }
    #keyAt(keys, i) {
      return freeze({ time: seconds(keys[i]), index: i + 1, value: this.#at(keys[i]) });
    }
    get value() {
      return this.#at(frame);
    }
    get name() {
      return h.param_name(this.#owner, this.#key);
    }
    valueAtTime(t) {
      return this.#at(frames(number(t)));
    }
    velocityAtTime(t) {
      const half = 0.5 / fps;
      const a = this.#at(frames(number(t) - half));
      const b = this.#at(frames(number(t) + half));
      return each(a, (v, i) => (part(b, i) - v) / (2 * half));
    }
    get velocity() {
      return this.velocityAtTime(seconds(frame));
    }
    speedAtTime(t) {
      return size(this.velocityAtTime(t));
    }
    get speed() {
      return this.speedAtTime(seconds(frame));
    }
    get numKeys() {
      return this.#keys().length;
    }
    key(i) {
      const keys = this.#keys();
      i = number(i);
      if (!(i >= 1 && i <= keys.length)) fail("no_key", i);
      return this.#keyAt(keys, floor(i) - 1);
    }
    nearestKey(t) {
      const keys = this.#keys();
      const f = frames(number(t));
      if (!keys.length) fail("no_keys");
      let best = 0;
      for (let i = 1; i < keys.length; i++) if (abs(keys[i] - f) < abs(keys[best] - f)) best = i;
      return this.#keyAt(keys, best);
    }
    wiggle(freq = 1, amp = 0, octaves = 1, mult = 0.5, t = seconds(frame)) {
      [freq, amp, octaves, mult, t] = [freq, amp, octaves, mult, t].map(plain);
      const base = this.#at(frames(t));
      const start = hash(this.#owner + this.#key + "~" + seed);
      const count = floor(min(max(octaves, 1), 10));
      charge(count * 4);
      return each(base, (v, i) => {
        let sum = 0;
        let size = 1;
        let speed = freq;
        for (let o = 0; o < count; o++) {
          sum += noiseAt(t * speed + o * 17.3, start + i * 7919 + o * 104729) * size;
          size *= mult;
          speed *= 2;
        }
        return v + sum * (isArray(amp) ? amp[i] || 0 : amp);
      });
    }
    #loop(type, out, range) {
      type = String(plain(type)).toLowerCase();
      if (!["cycle", "pingpong", "offset", "continue"].includes(type)) fail("no_loop", type);
      const at = (f) => this.#at(f);
      const keys = this.#keys();
      if (keys.length < 2) return at(frame);
      const [a, b] = range(keys);
      if (b <= a || (out ? frame <= b : frame >= a)) return at(frame);
      const length = b - a;
      const past = out ? frame - b : a - frame;
      const rounds = floor(past / length);
      const rest = past - rounds * length;
      if (type === "continue") {
        const [edge, inside] = out ? [at(b), at(b - 1)] : [at(a), at(a + 1)];
        return each(edge, (v, i) => v + (v - part(inside, i)) * past);
      }
      if (type === "pingpong") return at((rounds % 2 === 0) === out ? b - rest : a + rest);
      const value = at(out ? a + rest : b - rest);
      if (type === "cycle") return value;
      const [first, last] = [at(a), at(b)];
      const times = (rounds + 1) * (out ? 1 : -1);
      return each(value, (v, i) => v + (part(last, i) - part(first, i)) * times);
    }
    loopOut(type = "cycle", count = 0) {
      count = floor(number(count));
      return this.#loop(type, true, (k) => [count > 0 ? k[max(0, k.length - 1 - count)] : k[0], k[k.length - 1]]);
    }
    loopIn(type = "cycle", count = 0) {
      count = floor(number(count));
      return this.#loop(type, false, (k) => [k[0], count > 0 ? k[min(k.length - 1, count)] : k[k.length - 1]]);
    }
    loopOutDuration(type = "cycle", length = 0) {
      const f = number(length) * fps;
      return this.#loop(type, true, (k) => [f > 0 ? k[k.length - 1] - f : k[0], k[k.length - 1]]);
    }
    loopInDuration(type = "cycle", length = 0) {
      const f = number(length) * fps;
      return this.#loop(type, false, (k) => [k[0], f > 0 ? k[0] + f : k[k.length - 1]]);
    }
    valueOf() {
      return this.value;
    }
    toString() {
      return String(this.value);
    }
    toJSON() {
      return this.value;
    }
  }
  class NumberProp extends Prop {
    get 0() {
      return this.value;
    }
    toFixed(n) {
      return this.value.toFixed(n);
    }
  }
  // Has all that a list has: map, length, [0], for ... of.
  class ListProp extends Prop {
    get length() {
      return this.value.length;
    }
    get [Symbol.isConcatSpreadable]() {
      return true;
    }
  }
  for (let i = 0; i < 4; i++) {
    defineProperty(ListProp.prototype, i, {
      get() {
        return this.value[i];
      },
    });
  }
  class TextProp extends Prop {
    get length() {
      return this.value.length;
    }
  }
  const PROPS = { number: NumberProp, list: ListProp, text: TextProp };

  const plain = (v) => (v instanceof Prop ? v.value : v);
  const number = (v) => {
    v = plain(v);
    return isArray(v) ? NaN : Number(v);
  };
  const each = (v, f) => (isArray(v) ? v.map(f) : f(v, 0));
  const part = (v, i) => (isArray(v) ? v[i] : v);

  // ---------- counting: + - * / % ** the After Effects way, [1, 2] + [3, 4] ----------
  const FILL = { "*": 1, "/": 1, "**": 1 };
  function count(op, one) {
    const go = (a, b) => {
      if (typeof a === "number" && typeof b === "number") return one(a, b);
      a = plain(a);
      b = plain(b);
      const lists = [isArray(a), isArray(b)];
      if (op === "+" && (typeof a === "string" || typeof b === "string" || !(lists[0] || lists[1]))) return a + b;
      if (lists[0] || lists[1]) {
        const n = max(lists[0] ? a.length : 0, lists[1] ? b.length : 0);
        charge(n);
        const out = [];
        const fill = FILL[op] ?? 0;
        for (let i = 0; i < n; i++) out.push(go(lists[0] ? (a[i] ?? 0) : a, lists[1] ? (b[i] ?? fill) : b));
        return out;
      }
      return one(Number(a), Number(b));
    };
    return go;
  }
  const add = count("+", (a, b) => a + b);
  const sub = count("-", (a, b) => a - b);
  const mul = count("*", (a, b) => a * b);
  const div = count("/", (a, b) => a / b);
  const rem = count("%", (a, b) => a % b);
  const power = count("**", (a, b) => a ** b);
  const put = (o, key, op, v) => (o[key] = op(o[key], v));

  // ---------- numbers that look like chance ----------
  function hash(text) {
    let n = 2166136261;
    for (let i = 0; i < text.length; i++) n = imul(n ^ text.charCodeAt(i), 16777619);
    return n >>> 0;
  }
  function chance(n) {
    n = imul(n ^ (n >>> 15), 2246822519);
    n = imul(n ^ (n >>> 13), 3266489917);
    return ((n ^ (n >>> 16)) >>> 0) / 4294967296;
  }
  function noiseAt(x, from) {
    const i = floor(x);
    const u = x - i;
    const value = (k) => chance((from + imul(k, 374761393)) | 0) * 2 - 1;
    const s = u * u * u * (u * (u * 6 - 15) + 10);
    return value(i) + (value(i + 1) - value(i)) * s;
  }
  function roll() {
    const at = timeless ? 0 : round(frame * 100);
    return chance((hash(name + "~" + seed) + imul(at, 2654435761) + imul(++rolls, 40503)) | 0);
  }
  function between(from, to, next) {
    from = plain(from);
    to = plain(to);
    if (from === undefined) return next();
    if (to === undefined) [from, to] = [each(from, () => 0), from];
    const long = isArray(to) && !isArray(from) ? to.map(() => from) : from;
    return each(long, (v, i) => v + (part(to, i) - v) * next());
  }

  // ---------- helpers ----------
  function size(a, b) {
    a = plain(a);
    if (b !== undefined) a = sub(a, b);
    return isArray(a) ? hypot(...a) : abs(a);
  }
  function eased(curve) {
    return (t, a, b, c, d) => {
      [t, a, b, c, d] = [t, a, b, c, d].map(plain);
      if (c === undefined) [a, b, c, d] = [0, 1, a, b];
      const u = b === a ? (t < a ? 0 : 1) : min(max((t - a) / (b - a), 0), 1);
      return each(c, (v, i) => v + (part(d, i) - v) * curve(u));
    };
  }
  const list = (v) => {
    v = plain(v);
    return isArray(v) ? v : [v];
  };
  function toHsl(color) {
    const [r, g, b, a = 1] = list(color);
    const [low, high] = [min(r, g, b), max(r, g, b)];
    const [l, d] = [(low + high) / 2, high - low];
    if (d === 0) return [0, 0, l, a];
    const s = d / (1 - abs(2 * l - 1));
    const h6 = high === r ? ((g - b) / d + 6) % 6 : high === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return [h6 / 6, s, l, a];
  }
  function toRgb(color) {
    const [h1, s, l, a = 1] = list(color);
    const one = (n) => {
      const k = (((n + h1 * 12) % 12) + 12) % 12;
      return l - s * min(l, 1 - l) * max(-1, min(k - 3, 9 - k, 1));
    };
    return [one(0), one(8), one(4), a];
  }
  function fromHex(text) {
    let hex = String(plain(text)).replace(/^#/, "");
    if (hex.length < 6) hex = [...hex].map((c) => c + c).join("");
    if (!/^([\da-f]{6}|[\da-f]{8})$/i.test(hex)) fail("no_color", text);
    const one = (i) => (hex.length > i ? parseInt(hex.slice(i, i + 2), 16) / 255 : 1);
    return [one(0), one(2), one(4), one(6)];
  }

  // ---------- layers, comps and the rest ----------
  // `what` is a name, or a number: 1 is the first one, for layers the one in front.
  function find(kind, inside, what) {
    charge(20);
    what = plain(what);
    if (typeof what === "number") what = floor(what);
    else if (what !== null && what !== undefined) what = String(what);
    return h.find(kind, inside, what);
  }
  function prop(owner, what) {
    charge(20);
    what = plain(what);
    const [key, kind] = h.param(owner, typeof what === "number" ? floor(what) : String(what));
    return new PROPS[kind](owner, key);
  }
  const fixed = (owner, key) => new PROPS[h.param(owner, "\u0001param." + key)[1]](owner, key);
  function namedPart(kind, inside, what) {
    const id = find(kind, inside, what);
    const go = (key) => prop(id, key);
    defineProperty(go, "name", { get: () => h.name(id) });
    defineProperty(go, "param", { value: go });
    return freeze(go);
  }
  const parts = (kind) =>
    function (what) {
      return namedPart(kind, this.id, what);
    };
  const hidden = (o, id) => defineProperty(o, "id", { value: id });
  class Holder {
    constructor(id) {
      hidden(this, id);
    }
    get name() {
      return h.name(this.id);
    }
    param(what) {
      return prop(this.id, what);
    }
    toString() {
      return this.name;
    }
  }
  const fact = (what) => ({
    get() {
      return h.fact(this.id, what);
    },
  });
  class Layer extends Holder {
    get transform() {
      return new Transform(this.id);
    }
    get text() {
      return new Text(this.id);
    }
    get hasParent() {
      return h.fact(this.id, "parent") !== null;
    }
    get parent() {
      const id = h.fact(this.id, "parent");
      if (id === null) fail("no_parent", this.name);
      return new Layer(id);
    }
  }
  class Transform {
    constructor(id) {
      hidden(this, id);
    }
  }
  class Text extends Transform {}
  // After Effects name -> code name.
  const PLACES = { anchorPoint: "anchor", position: "position", scale: "scale", rotation: "rotation", opacity: "opacity" };
  const value_ = (key) => ({
    get() {
      return fixed(this.id, key);
    },
  });
  for (const [word, key] of Object.entries(PLACES)) {
    defineProperty(Transform.prototype, word, value_(key));
    defineProperty(Layer.prototype, word, value_(key));
  }
  defineProperty(Layer.prototype, "volume", value_("volume"));
  defineProperty(Text.prototype, "sourceText", value_("text"));
  for (const what of ["index", "width", "height", "inPoint", "outPoint", "startTime"]) {
    defineProperty(Layer.prototype, what, fact(what));
  }
  class Mask extends Holder {}
  class Graph extends Holder {}
  for (const kind of ["effect", "shape", "animator"]) defineProperty(Layer.prototype, kind, { value: parts(kind) });
  defineProperty(Mask.prototype, "shape", { value: parts("shape") });
  defineProperty(Graph.prototype, "node", { value: parts("node") });
  class Comp extends Holder {
    layer(what, by) {
      if (what instanceof Layer) what = what.index + (by === undefined ? 0 : number(by));
      return new Layer(find("layer", this.id, what));
    }
    mask(what) {
      return new Mask(find("mask", this.id, what));
    }
  }
  for (const what of ["width", "height", "duration", "frameDuration", "numLayers"]) {
    defineProperty(Comp.prototype, what, fact(what));
  }

  // ---------- the words ----------
  const self = () => new PROPS[h.own_kind()](own[0], own[1]);
  const thisLayer = () => (layer === null ? fail("no_this_layer") : new Layer(layer));
  const thisComp = () => (comp === null ? fail("no_this_layer") : new Comp(comp));
  const words = {
    get time() {
      return seconds(frame);
    },
    get frame() {
      return frame;
    },
    get value() {
      return ask(own[0], own[1], frame);
    },
    get thisProperty() {
      return self();
    },
    get thisLayer() {
      return thisLayer();
    },
    get thisComp() {
      return thisComp();
    },
    comp: (what) => new Comp(find("comp", null, what)),
    nodes: (what) => new Graph(find("graph", null, what)),
    node: (what) => namedPart("node", h.own_graph(), what),
    random: (a, b) => between(a, b, roll),
    gaussRandom: (a, b) => between(a, b, () => (roll() + roll() + roll()) / 3),
    seedRandom(from, still = false) {
      seed = plain(from);
      timeless = !!plain(still);
      rolls = 0;
    },
    noise(v) {
      v = list(v);
      return v.reduce((sum, x, i) => sum + noiseAt(Number(x), 911 + i * 7919), 0) / v.length;
    },
    posterizeTime(rate) {
      rate = number(rate);
      frame = rate > 0 ? frames(floor(seconds(frame) * rate + 1e-6) / rate) : 0;
    },
    linear: eased((u) => u),
    ease: eased((u) => u * u * (3 - 2 * u)),
    easeIn: eased((u) => u * u),
    easeOut: eased((u) => 1 - (1 - u) * (1 - u)),
    clamp(v, a, b) {
      [v, a, b] = [v, a, b].map(plain);
      return each(v, (x, i) => {
        const [p, q] = [part(a, i), part(b, i)];
        return min(max(x, min(p, q)), max(p, q));
      });
    },
    length: size,
    normalize(v) {
      const n = size(v) || 1;
      return each(plain(v), (x) => x / n);
    },
    add,
    sub,
    mul,
    div,
    dot: (a, b) => list(a).reduce((sum, x, i) => sum + x * (list(b)[i] ?? 0), 0),
    degreesToRadians: (v) => (number(v) * PI) / 180,
    radiansToDegrees: (v) => (number(v) * 180) / PI,
    timeToFrames: (t = seconds(frame)) => round(frames(number(t))),
    framesToTime: (n) => seconds(number(n)),
    rgbToHsl: toHsl,
    hslToRgb: toRgb,
    hexToRgb: fromHex,
  };
  // What a value can be asked, said without naming it, is about this value; what a layer can be asked, about this layer.
  const short = (from, get) => {
    for (const key of ownKeys(from)) {
      if (typeof key === "symbol" || key in words || ["constructor", "toJSON", "name"].includes(key)) continue;
      const method = typeof getOwnPropertyDescriptor(from, key).value === "function";
      const one = method ? { value: (...a) => get()[key](...a) } : { get: () => get()[key] };
      defineProperty(words, key, { ...one, enumerable: true });
    }
  };
  short(Prop.prototype, self);
  short(Layer.prototype, thisLayer);
  // Of the layer, not of the value.
  defineProperty(words, "name", { get: () => thisLayer().name, enumerable: true });
  defineProperty(words, "param", { value: (what) => thisLayer().param(what), enumerable: true });

  // ---------- nothing of his can last, hang or get out ----------
  Math.random = roll;
  // Work that goes on inside the engine for as long as a list or a text is long.
  const wrap = (from, but) => {
    for (const key of ownKeys(from)) {
      const old = getOwnPropertyDescriptor(from, key);
      if (typeof old.value !== "function" || but.includes(key)) continue;
      const one = {
        [key](...a) {
          const n = this === null || this === undefined ? 0 : Number(this.length);
          if (n > 1e6) h.stop();
          charge(key === "sort" || key === "toSorted" ? n : n / 16);
          return apply(old.value, this, a);
        },
      };
      defineProperty(from, key, { ...old, value: one[key] });
    }
  };
  const FAST = ["constructor", "push", "pop", "valueOf", "toString", "charAt", "charCodeAt", "codePointAt", "at"];
  wrap(Array.prototype, [...FAST, Symbol.iterator, "values"]);
  wrap(String.prototype, [...FAST, Symbol.iterator]);
  // A list or a text can do what lists and texts do, unless a value does it its own way.
  for (const [to, from] of [
    [ListProp.prototype, Array.prototype],
    [TextProp.prototype, String.prototype],
  ]) {
    for (const key of ownKeys(from)) {
      if (!(key in to)) defineProperty(to, key, getOwnPropertyDescriptor(from, key));
    }
  }
  const from = Array.from;
  Array.from = function (what, ...a) {
    if (Number(what?.length) > 1e6) h.stop();
    return apply(from, Array, [what, ...a]);
  };
  // Code made from text would get round the ticks and the names.
  const makers = [function () {}, function* () {}, async function () {}, async function* () {}];
  for (const f of makers) delete getPrototypeOf(f).constructor;
  for (const gone of ["eval", "Function", "WeakRef", "FinalizationRegistry"]) delete globalThis[gone];

  const seen = new Set();
  const lock = (o) => {
    if (o === null || (typeof o !== "object" && typeof o !== "function") || seen.has(o)) return;
    seen.add(o);
    for (const key of Reflect.ownKeys(o)) {
      const { value, get, set } = getOwnPropertyDescriptor(o, key);
      lock(value);
      lock(get);
      lock(set);
    }
    lock(getPrototypeOf(o));
    freeze(o);
  };
  const loose = [[].values(), ""[Symbol.iterator](), "".matchAll(/a/g), new Map().values(), new Set().values()];
  [globalThis, words, Prop, NumberProp, ListProp, TextProp, Layer, Mask, Graph, Comp, Text].forEach(lock);
  [...makers, ...loose, makers[1]()].forEach(lock);

  // ---------- one run ----------
  // Only plain values come out.
  function finish(v) {
    v = plain(v);
    return isArray(v) ? v.slice(0, 16).map(plain) : v;
  }
  // ...list
  const all = (v) => {
    charge(Number(v?.length) / 16);
    return v;
  };
  const given = [words, plain, tick, add, sub, mul, div, rem, power, put, all];
  const run = (code, info) => {
    start(info);
    try {
      return finish(code(...given));
    } finally {
      h.spent(left);
    }
  };
  return { run, words: Object.keys(words) };
};
