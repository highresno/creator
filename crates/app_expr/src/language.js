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
  let mine, mineAt; // `value`, the same list each time he says it

  function start(info) {
    [left, own, layer, comp, fps, frame, name] = info;
    steps = 0;
    seed = 0;
    timeless = false;
    rolls = 0;
    mineAt = undefined;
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
  // Nothing inside the engine can be stopped half-way, so no list or text it works on may be long.
  const LONGEST_LIST = 1e6;
  const LONGEST_TEXT = 1e5;
  function weigh(v) {
    if (typeof v !== "string" && !isArray(v)) return v;
    if (v.length > (isArray(v) ? LONGEST_LIST : LONGEST_TEXT)) h.stop();
    if (v.length > 16) charge(v.length / 16);
    return v;
  }

  // Under what he can ask things of: a word that is not there is told, not `undefined` that goes wrong further on.
  const Watch = Proxy;
  const quiet = ["then", "toJSON", "length"];
  const strict = (from) => {
    const get = (o, key, self) => {
      if (typeof key === "string" && !(key in o) && !quiet.includes(key) && !/^\d+$/.test(key)) fail("no_value", key);
      return Reflect.get(o, key, self);
    };
    setPrototypeOf(from, new Watch({}, { get }));
  };

  // ---------- values that can also be asked things ----------
  // position, position[0], position.valueAtTime(1). They turn into plain values as soon as they are counted with.
  const seconds = (f) => f / fps;
  const frames = (t) => round(t * fps * 1e6) / 1e6;
  const MOMENT = 1e-3; // in frames, for how fast something moves: less than the .001 s people stay away from a key
  function ask(owner, key, f) {
    const [rest, value] = h.ask(owner, key, f, left);
    left = rest;
    return value;
  }

  class Prop {
    #owner;
    #key;
    #own; // after `p[0] = 5`: his own copy, as in After Effects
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
      const value = this.#at(keys[i]);
      const key = { time: seconds(keys[i]), index: i + 1, value };
      each(value, (v, n) => (key[n] = v));
      return freeze(key);
    }
    get value() {
      return this.#own ?? this.#at(frame);
    }
    change(i, v) {
      this.#own ??= this.value;
      this.#own[i] = v;
    }
    get name() {
      return h.param_name(this.#owner, this.#key);
    }
    valueAtTime(t) {
      return this.#at(frames(number(t)));
    }
    // Per frame, from `f` to a moment after it, or before it when `step` is less than 0.
    #slope(f, step) {
      const a = this.#at(f);
      const b = this.#at(f + step);
      return each(a, (v, i) => (part(b, i) - v) / step);
    }
    // Just before a key it is the speed into it, whatever comes after. On a key it is half of each side.
    velocityAtTime(t) {
      const f = frames(number(t));
      const key = this.#keys().some((k) => abs(k - f) <= MOMENT);
      const [a, b] = [this.#slope(key ? f - 2 * MOMENT : f - MOMENT, MOMENT), this.#slope(key ? f + MOMENT : f, MOMENT)];
      return each(a, (v, i) => ((v + part(b, i)) / 2) * fps);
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
    smooth(width = 0.2, samples = 5, t = seconds(frame)) {
      [width, samples, t] = [width, samples, t].map(plain);
      const count = floor(min(max(samples, 1), 1000));
      let sum = this.#at(frames(count === 1 ? t : t - width / 2));
      for (let i = 1; i < count; i++) sum = add(sum, this.#at(frames(t - width / 2 + (width * i) / (count - 1))));
      return div(sum, count);
    }
    temporalWiggle(freq = 1, amp = 0, octaves = 1, mult = 0.5, t = seconds(frame)) {
      [freq, amp, octaves, mult, t] = [freq, amp, octaves, mult, t].map(plain);
      const from = hash(this.#owner + this.#key + "~time~" + seed);
      return this.#at(frames(t + waves(t, from, freq, octaves, mult) * amp));
    }
    wiggle(freq = 1, amp = 0, octaves = 1, mult = 0.5, t = seconds(frame)) {
      [freq, amp, octaves, mult, t] = [freq, amp, octaves, mult, t].map(plain);
      const base = this.#at(frames(t));
      const mine = this.#owner === own[0] && this.#key === own[1];
      const start = hash((mine ? name : this.#owner + this.#key) + "~" + seed);
      return each(base, (v, i) => v + waves(t, start + i * 7919, freq, octaves, mult) * (isArray(amp) ? amp[i] || 0 : amp));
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
        // As fast as it comes to the key: not at all when it is eased there.
        const key = out ? b : a;
        const [near, far] = out ? [key - 2 * MOMENT, key - 3 * MOMENT] : [key + MOMENT, key + 2 * MOMENT];
        const [one, two] = [this.#slope(near, MOMENT), this.#slope(far, MOMENT)];
        // From two just beside the key to the key itself.
        const speed = (i) => part(one, i) + 1.5 * (part(one, i) - part(two, i));
        return each(at(key), (v, i) => v + speed(i) * (out ? past : -past));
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
    toLocaleString(...a) {
      return this.value.toLocaleString(...a);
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
      set(v) {
        this.change(i, v);
      },
    });
  }
  class TextProp extends Prop {
    get length() {
      return this.value.length;
    }
  }
  strict(Prop.prototype);
  const PROPS = { number: NumberProp, list: ListProp, text: TextProp };

  const plain = (v) => (v instanceof Prop ? v.value : v);
  const number = (v) => {
    v = plain(v);
    return isArray(v) ? NaN : Number(v);
  };
  const each = (v, f) => (isArray(v) ? v.map(f) : f(v, 0));
  const part = (v, i) => (isArray(v) ? v[i] : v);
  // As long as the other one, when that is a list and this is not.
  const asLong = (v, other) => (isArray(other) && !isArray(v) ? other.map(() => v) : v);

  // ---------- counting: + - * / % ** the After Effects way, [1, 2] + [3, 4] ----------
  const FILL = { "*": 1, "/": 1, "**": 1 };
  function count(op, one) {
    const go = (a, b) => {
      if (typeof a === "number" && typeof b === "number") return one(a, b);
      a = plain(a);
      b = plain(b);
      const lists = [isArray(a), isArray(b)];
      if (op === "+" && (typeof a === "string" || typeof b === "string" || !(lists[0] || lists[1]))) return weigh(a + b);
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
  // Waves on waves, each twice as fast and `mult` as high.
  function waves(t, from, freq, octaves, mult) {
    const count = floor(min(max(octaves, 1), 10));
    charge(count * 4);
    let [sum, high, speed] = [0, 1, freq];
    for (let o = 0; o < count; o++) {
      sum += noiseAt(t * speed + o * 17.3, from + o * 104729) * high;
      high *= mult;
      speed *= 2;
    }
    return sum;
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
    return each(asLong(from, to), (v, i) => v + (part(to, i) - v) * next());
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
      return each(asLong(c, d), (v, i) => v + (part(d, i) - v) * curve(u));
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
  const value_ = (key) => ({
    get() {
      return fixed(this.id, key);
    },
  });
  // What After Effects calls a value of a layer -> its code name.
  for (const [path, key] of h.places) {
    const [word, group] = path.split(".").reverse();
    if (group === "text") defineProperty(Text.prototype, word, value_(key));
    else defineProperty(Layer.prototype, word, value_(key));
    if (group === "transform") defineProperty(Transform.prototype, word, value_(key));
  }
  for (const what of ["index", "width", "height", "inPoint", "outPoint", "startTime", "active"]) {
    defineProperty(Layer.prototype, what, fact(what));
  }
  strict(Holder.prototype);
  strict(Transform.prototype);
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
      if (mineAt !== frame) [mine, mineAt] = [ask(own[0], own[1], frame), frame];
      return mine;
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
    cross(a, b) {
      const [[a0, a1, a2 = 0], [b0, b1, b2 = 0]] = [list(a), list(b)];
      return [a1 * b2 - a2 * b1, a2 * b0 - a0 * b2, a0 * b1 - a1 * b0];
    },
    dot: (a, b) => list(a).reduce((sum, x, i) => sum + x * (list(b)[i] ?? 0), 0),
    degreesToRadians: (v) => (number(v) * PI) / 180,
    radiansToDegrees: (v) => (number(v) * 180) / PI,
    timeToFrames: (t = seconds(frame), rate = fps) => round(number(t) * number(rate)),
    framesToTime: (n, rate = fps) => number(n) / number(rate),
    rgbToHsl: toHsl,
    hslToRgb: toRgb,
    hexToRgb: fromHex,
  };
  // What a value can be asked, said without naming it, is about this value; what a layer can be asked, about this layer.
  const short = (from, get) => {
    for (const key of ownKeys(from)) {
      if (typeof key === "symbol" || key in words || ["constructor", "toJSON", "name", "change"].includes(key)) continue;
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
  // All the engine has that is not named here goes: also what a later version of it may bring.
  const KEEP = ("globalThis undefined NaN Infinity Object Array String Number Boolean Symbol Math JSON Reflect RegExp Map " +
    "Set WeakMap WeakSet Error AggregateError EvalError RangeError ReferenceError SyntaxError TypeError URIError " +
    "parseInt parseFloat isNaN isFinite decodeURI decodeURIComponent encodeURI encodeURIComponent escape unescape").split(" ");
  for (const key of ownKeys(globalThis)) if (!KEEP.includes(key)) delete globalThis[key];
  delete Array.fromAsync;
  // 1,234,567.5: the engine knows no languages, and After Effects writes them the American way.
  const SIGNS = { USD: "$", EUR: "\u20ac", GBP: "\u00a3" };
  const { toFixed } = Number.prototype;
  defineProperty(Number.prototype, "toLocaleString", {
    value: function (_, how = {}) {
      const n = Number(this);
      if (!Number.isFinite(n)) return String(n);
      const money = how.style === "currency";
      const percent = how.style === "percent";
      const least = how.minimumFractionDigits ?? (money ? 2 : 0);
      const most = max(least, how.maximumFractionDigits ?? (money ? 2 : percent ? 0 : 3));
      let [whole, rest = ""] = apply(toFixed, abs(percent ? n * 100 : n), [most]).split(".");
      while (rest.length > least && rest.endsWith("0")) rest = rest.slice(0, -1);
      if (how.useGrouping !== false && !whole.includes("e")) whole = whole.replace(/\B(?=(\d{3})+$)/g, ",");
      const digits = rest ? whole + "." + rest : whole;
      const sign = money ? (SIGNS[how.currency] ?? how.currency + " ") : "";
      return (n < 0 && /[1-9]/.test(digits) ? "-" : "") + sign + digits + (percent ? "%" : "");
    },
    writable: true,
    enumerable: false,
    configurable: true,
  });
  // take, drop, reduce ... of something that can be gone through: they do not count, and After Effects has none.
  const walker = getPrototypeOf(getPrototypeOf([].values()));
  for (const key of ownKeys(walker)) if (key !== Symbol.iterator) delete walker[key];

  // Something that has a length is not always a list: { length: 1e15 }. What the engine gets is.
  function asList(v) {
    v = plain(v);
    if (isArray(v) || typeof v === "string") return weigh(v);
    const out = [];
    const n = floor(Number(v?.length)) || 0;
    for (let i = 0; i < n; i++) {
      tick();
      out.push(v[i]);
    }
    return out;
  }
  // Every function of the engine that goes on for as long as a list or a text is long: weighed before and after.
  const wrap = (from, self, but) => {
    for (const key of ownKeys(from)) {
      const old = getOwnPropertyDescriptor(from, key);
      if (typeof old.value !== "function" || but.includes(key)) continue;
      const one = {
        [key](...a) {
          tick();
          for (const v of a) weigh(v);
          return weigh(apply(old.value, self(this), a));
        },
      };
      defineProperty(from, key, { ...old, value: one[key] });
    }
  };
  const replace = (from, all) => {
    for (const key of ownKeys(all)) defineProperty(from, key, { ...getOwnPropertyDescriptor(from, key), value: all[key] });
  };
  const FAST = ["constructor", "push", "pop", "valueOf", "toString", "charAt", "charCodeAt", "codePointAt", "at"];
  const same = (v) => v;
  const { concat, sort, toSorted, indexOf, lastIndexOf, includes } = Array.prototype;
  wrap(Array.prototype, asList, [...FAST, Symbol.iterator]);
  const text = (v) => weigh(String(v));
  wrap(String.prototype, text, [...FAST, Symbol.iterator]);
  for (const one of [Object, Reflect, JSON, Number]) wrap(one, same, ["prototype"]);

  // Looking for a long text looks at it again at every place.
  const seek = (old, size) =>
    function (what, ...a) {
      const its = size(this);
      if (typeof what === "string") charge((its.length * what.length) / 64);
      return apply(old, its, [what, ...a]);
    };
  for (const key of ["indexOf", "lastIndexOf", "includes", "split", "replace", "replaceAll"]) {
    replace(String.prototype, { [key]: seek(String.prototype[key], text) });
  }
  replace(Array.prototype, {
    indexOf: seek(indexOf, asList),
    lastIndexOf: seek(lastIndexOf, asList),
    includes: seek(includes, asList),
  });
  function byText(a, b) {
    [a, b] = [weigh(String(a)), weigh(String(b))];
    return a < b ? -1 : a > b ? 1 : 0;
  }
  function flat(list, depth, out) {
    for (const v of list) {
      tick();
      if (depth >= 1 && isArray(v)) flat(v, depth - 1, out);
      else out.push(v);
    }
    return out;
  }
  const { from: walk } = Array;
  const { raw } = String;
  replace(Array.prototype, {
    concat(...a) {
      const lists = a.map((v) => (v instanceof ListProp ? v.value : isArray(v) ? weigh(v) : [v]));
      return apply(concat, asList(this), lists);
    },
    sort(by = byText) {
      charge(weigh(this).length);
      return apply(sort, this, [by]);
    },
    toSorted(by = byText) {
      return apply(toSorted, asList(this), [by]);
    },
    flat(depth = 1) {
      return flat(asList(this), depth, []);
    },
    flatMap(change, self) {
      return flat(asList(this).map(change, self), 1, []);
    },
  });
  replace(Array, {
    from(what, change, self) {
      const steps = what !== null && what !== undefined && what[Symbol.iterator] && !isArray(what);
      const list = steps ? apply(walk, Array, [what]) : asList(what).slice();
      return change === undefined ? list : list.map((v, i) => apply(change, self, [v, i]));
    },
  });
  // A list in a list twice, forty times over, is a text without an end: every part of it counts.
  const { stringify } = JSON;
  replace(JSON, {
    stringify(what, only, gap) {
      const each = function (key, v) {
        weigh(v);
        tick();
        if (isArray(only)) return key === "" || isArray(this) || only.map(String).includes(key) ? v : undefined;
        return typeof only === "function" ? apply(only, this, [key, v]) : v;
      };
      return stringify(what, each, gap);
    },
  });
  replace(String, { raw: (strings, ...a) => weigh(apply(raw, String, [{ raw: asList(strings?.raw) }, ...a])) });
  // A list or a text can do what lists and texts do, unless a value does it its own way.
  for (const [to, from] of [
    [ListProp.prototype, Array.prototype],
    [TextProp.prototype, String.prototype],
  ]) {
    for (const key of ownKeys(from)) {
      if (!(key in to)) defineProperty(to, key, getOwnPropertyDescriptor(from, key));
    }
  }
  // Code made from text would get round the ticks and the names.
  const makers = [function () {}, function* () {}, async function () {}, async function* () {}];
  for (const f of makers) delete getPrototypeOf(f).constructor;

  // On something locked, `o.valueOf = ...` would do nothing for every o that is made of it. Here it gives o its own.
  const giving = (o) => {
    for (const key of ownKeys(o)) {
      const old = getOwnPropertyDescriptor(o, key);
      if (!("value" in old) || !old.configurable) continue;
      const set = function (value) {
        if (this === o) fail("not_allowed", String(key));
        defineProperty(this, key, { value, writable: true, enumerable: true, configurable: true });
      };
      defineProperty(o, key, { get: () => old.value, set, enumerable: false, configurable: true });
    }
  };
  const errors = [Error, TypeError, RangeError, SyntaxError, ReferenceError, EvalError, URIError];
  for (const o of [Object, ...errors]) giving(o.prototype);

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
  const all = (v) => weigh(v instanceof Prop ? v.value : v);
  // Before it is compared or put in a text.
  const look = (v) => {
    v = plain(v);
    return typeof v === "string" ? weigh(v) : v;
  };
  // What has a new name can be asked for by the name of the day.
  const said = (what) => h.said(what);
  // After `catch`: his code goes on after an error, but not for ever.
  const caught = () => charge(5000);
  const given = [words, look, tick, add, sub, mul, div, rem, power, put, all, said, caught];
  given.forEach(lock);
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
