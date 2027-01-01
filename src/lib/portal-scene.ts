import { loadModel, type Shape } from "@/lib/glb";

/** Something on the portal. */
export type Stander = {
  key: string;
  /** The address of its model, if it has one. */
  model: string | null;
  /** What its model stands on: the address of that model, and the color of its plastic. */
  base: { model: string; color: number[] } | null;
  /** Draws a flat picture of it, for when there's no model or it can't be loaded. */
  picture: () => Promise<HTMLCanvasElement>;
  /** Traps go into the portal's slot, if it has one that's free. */
  isTrap: boolean;
  /** Whether only its outline shows. */
  isPreview: boolean;
};

/** Where the zero of a trap's model goes, in meters, so that it rests in the portal's slot. */
export type TrapSlot = [x: number, y: number, z: number];

// Everything is in meters, with the middle of the surface that figures stand on at zero. That
// surface is as big on every portal.
const SURFACE_RADIUS = 0.0579;
/** How tall a figure is when it's alone. Real ones are about this size. */
const FIGURE_HEIGHT = 0.072;
/** How tall most of the game's characters are, in the game's own unit. */
const USUAL_HEIGHT = 2.6;
/** From the middle to the side of the base that a figure stands on, when it's alone. */
const BASE_RADIUS = 0.0225;
/** How much of its size is left for a figure on a base, which is a part of its height. */
const ON_BASE = 0.8;
/** The game's unit for a trap as big as the real ones, whose stem is almost 12 mm wide. */
const TRAP_SIZE = 0.0146;
/** How much of a trap is inside the slot, in the game's unit. It's the same for all of them. */
const STEM = 1.35;
/** How many places there are on each side of `Base.heights`. */
const PLACES = 64;
/** For `outlineOf`: how many parts of its height a portal is measured in, and from how many sides. */
const [PARTS, SIDES] = [8, 32];
/** How high above the portal figures are when they appear, before they come down. */
const ABOVE = 0.035;

/** Half of the angle that the view takes in, from top to bottom, as a slope. */
const VIEW = Math.tan((13 * Math.PI) / 180);
const TILT = { start: 0.56, least: 0.12, most: 1.25 };
/** How many pixels a PC without a graphics card of its own can draw and still turn it smoothly. */
const SMOOTH = 1.4e6;

const VERTEX = `#version 300 es
layout(location = 0) in vec3 position;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec2 place;
layout(location = 3) in vec4 dye;
uniform mat4 camera, model;
out vec3 at, facing;
out vec2 spot;
out vec4 dyed;
out float up;
void main() {
  vec4 world = model * vec4(position, 1.0);
  at = world.xyz;
  facing = mat3(model) * normal;
  spot = place;
  dyed = dye;
  up = position.y;
  gl_Position = camera * world;
}`;

const FRAGMENT = `#version 300 es
precision highp float;
in vec3 at, facing;
in vec2 spot;
in vec4 dyed;
in float up;
uniform int kind;
uniform sampler2D picture, glow;
uniform vec3 color, light, eye;
uniform float lit, cutoff, strength;
/** The number to draw in place of colors, or less than zero to draw as usual. */
uniform float mark;
out vec4 result;

const int PORTAL = 0, SURFACE = 1, FIGURE = 2, FLAT = 3, SHADOW = 4;
const int MOUND = 5, PLASTIC = 6, CLEAR = 7, CRYSTAL = 8;

const vec3 SUN = vec3(-0.45, 0.8, 0.65);

/** How much a shiny surface reflects something bright in that direction. */
float shine(vec3 n, vec3 toEye, vec3 toLight, float sharp) {
  return pow(max(0.0, dot(n, normalize(normalize(toLight) + toEye))), sharp);
}

void show() {
  if (kind == SHADOW) {
    float edge = clamp(1.0 - length(spot * 2.0 - 1.0), 0.0, 1.0);
    result = vec4(0.0, 0.0, 0.0, strength * edge * edge * (3.0 - 2.0 * edge));
    return;
  }
  vec3 toEye = normalize(eye - at);
  vec3 n = normalize(facing);
  if (kind == MOUND || kind == PLASTIC) {
    float day = max(0.0, dot(n, normalize(SUN)));
    float edge = pow(1.0 - max(0.0, dot(n, toEye)), 3.0);
    vec3 shown;
    if (kind == PLASTIC) {
      // You can see through it: it's bright at the bottom, where the light comes out, and
      // darker under the mound. It's cut in facets.
      float high = smoothstep(0.25, 0.95, up / 0.15);
      float facet = 0.5 + 0.5 * sin(atan(n.x, n.z) * 9.0 + at.x * 260.0);
      shown = color * mix(1.12, 0.42, high * (0.45 + 0.55 * facet)) * (0.75 + 0.35 * day);
      shown += shine(n, toEye, SUN, 40.0) * 0.35 + color * edge * 0.25;
      shown += color * light * lit * 0.55 * (1.0 - clamp(up / 0.15, 0.0, 1.0));
    } else {
      shown = dyed.rgb * (0.5 + 0.68 * day + 0.3 * edge);
      shown += shine(n, toEye, SUN, mix(10.0, 70.0, dyed.a)) * 0.55 * dyed.a;
      shown += shine(n, toEye, vec3(0.7, 0.5, 0.4), 50.0) * 0.18 * dyed.a;
      shown += dyed.rgb * light * lit * 0.5 * exp(-max(0.0, at.y - 0.003) * 160.0);
    }
    result = vec4(min(shown, 1.0), 1.0);
    return;
  }
  if (kind == CRYSTAL) {
    // Its texture is only gray. It's dark where you look straight into it, and light that
    // comes in at the upper left comes out at the other side, in the crystal's own color.
    if (dot(n, toEye) < 0.0) n = -n;
    float edge = pow(1.0 - dot(n, toEye), 2.0);
    float day = max(0.0, dot(n, normalize(SUN)));
    float leaving = max(0.0, dot(n, normalize(vec3(0.5, -0.55, 0.5))));
    vec3 deep = color * mix(color / max(max(color.r, color.g), color.b), vec3(1.0), 0.45);
    vec3 shown = deep * (0.35 + 0.6 * day + 0.9 * leaving * leaving);
    shown += mix(color, vec3(1.0), 0.35) * edge * 0.4;
    // The slot's light runs up through it, but not through the gold that some have.
    float glowing = lit * (0.3 + 0.8 * exp(-max(0.0, at.y - 0.014) * 34.0)) * step(strength, 0.99);
    shown += (deep + 0.05) * glowing * (0.35 + 0.8 * edge + 0.4 * leaving);
    float gleam = shine(n, toEye, SUN, 70.0) * 0.9 + shine(n, toEye, vec3(0.8, 0.45, 0.35), 40.0) * 0.3;
    result = vec4(min(shown + gleam, 1.0), min(max(strength, 0.7) + 0.5 * edge + gleam, 1.0));
    return;
  }
  vec4 base = texture(picture, spot);
  if (kind == FLAT) {
    if (base.a < 0.02) discard;
    result = base;
    return;
  }
  if (base.a < cutoff) discard;
  base.rgb *= color;

  // The same light as the pictures from src-tauri/src/models/draw.rs.
  if (dot(n, toEye) < 0.0) n = -n;
  float day = 0.6 + 0.6 * max(0.0, dot(n, normalize(SUN)));
  float edge = pow(1.0 - max(0.0, dot(n, toEye)), 3.0);
  float middle = length(at.xz) / ${SURFACE_RADIUS};

  vec3 shown;
  if (kind == CLEAR) {
    // The rim's light runs through it, and comes out where it's cracked and at the edge.
    float bright = lit * base.a * (0.75 + 0.45 * smoothstep(0.2, 1.05, middle));
    shown = mix(base.rgb * day, mix(light, vec3(1.0), 0.3 * base.r) * (0.5 + 0.6 * base.r), lit * 0.85);
    float gleam = shine(n, toEye, SUN, 60.0) * 0.5 * base.r + edge * 0.3;
    result = vec4(min(shown + gleam, 1.0), min(base.a + 0.35 * bright + gleam * 0.6, 1.0));
    return;
  }
  if (kind == SURFACE) {
    vec3 bright = mix(light, vec3(1.0), 0.62 * exp(-2.6 * middle * middle));
    shown = mix(base.rgb * (0.86 - 0.12 * middle), bright, lit * 0.94);
    // The rim is in the way of some of the light.
    shown *= 1.0 - 0.45 * smoothstep(0.88, 1.0, middle);
  } else if (kind == PORTAL) {
    // It shines on the inside of the rim too, and from there on a floor that's part of this.
    float near = exp(-max(0.0, middle - 1.0) * 14.0) * smoothstep(-0.1, 1.0, middle) * step(-0.004, at.y);
    shown = base.rgb * (day * 0.95 + light * lit * near * 0.8);
    float mask = texture(glow, spot).r;
    // The light itself is bright, even where it comes out of something dark.
    float strong = max(0.55 + 0.6 * base.g + 0.25 * dyed.a, 0.95 * smoothstep(0.85, 0.97, mask));
    shown = mix(shown, mix(light, vec3(1.0), 0.12) * strong, mask * lit);
    // Crystal and metal, which look different from every side.
    float gleam = shine(n, toEye, SUN, 34.0) * 0.6 + shine(n, toEye, vec3(0.8, 0.5, 0.3), 22.0) * 0.3;
    shown += dyed.a * (gleam + edge * 0.35) * mix(vec3(1.0), mix(light, vec3(1.0), 0.5), lit);
  } else {
    shown = base.rgb * (day + 0.25 * edge) * 1.1;
    float below = 0.5 - 0.5 * n.y;
    shown += (base.rgb * 0.75 + 0.08) * light * lit * below * below * exp(-at.y * 38.0);
  }
  result = vec4(min(shown, 1.0), 1.0);
}

void main() {
  show();
  if (mark >= 0.0) result = vec4(mark / 255.0, 0.0, 0.0, 1.0);
}`;

/** One triangle that covers the whole view. */
const OUTLINE_VERTEX = `#version 300 es
out vec2 spot;
void main() {
  spot = vec2(gl_VertexID == 1 ? 2.0 : 0.0, gl_VertexID == 2 ? 2.0 : 0.0);
  gl_Position = vec4(spot * 2.0 - 1.0, 0.0, 1.0);
}`;

/**
 * A white line around what's in the mask, with a dark one inside it, so that it can be seen
 * against any light and any figure.
 */
const OUTLINE_FRAGMENT = `#version 300 es
precision highp float;
in vec2 spot;
uniform sampler2D mask;
/** How many of the canvas's pixels are in one of the window's. */
uniform float scale;
out vec4 result;

/** Whether the mask is this many pixels away in any direction. */
float near(float pixels) {
  vec2 size = pixels * scale / vec2(textureSize(mask, 0));
  float found = 0.0;
  for (int step = 0; step < 16; step++) {
    float angle = float(step) * 0.39269908;
    found = max(found, texture(mask, spot + vec2(cos(angle), sin(angle)) * size).r);
  }
  return found;
}

void main() {
  float dark = max(near(0.75), near(1.5));
  float all = max(dark, max(near(2.75), near(4.0)));
  result = vec4(vec3(1.0 - dark), all * (1.0 - texture(mask, spot).r));
}`;

const KINDS = {
  ...{ portal: 0, surface: 1, figure: 2, flat: 3, shadow: 4 },
  ...{ mound: 5, plastic: 6, clear: 7, crystal: 8 },
};

/** A part of a model that the graphics card has. */
type Loaded = {
  shape: WebGLVertexArrayObject;
  corners: number;
  size: GLenum;
  picture: WebGLTexture;
  glow: WebGLTexture;
  color: number[];
  opacity: number;
  glows: boolean;
  cutoff: number;
  isClear: boolean;
};

/** How much room a portal takes up. */
type Outline = {
  /** Places on the outside of it. */
  corners: number[][];
  /** Whether it's about as wide from every side. */
  isRound: boolean;
  /** Where it stands: how far to the front its middle is, how high, and how far it reaches. */
  ground: [front: number, y: number, wide: number, long: number];
};

type Model = {
  parts: Loaded[];
  /** What's in its middle, where its weight is. */
  center: [x: number, z: number];
  /** How high the ground is that it stands on. */
  ground: number;
  /** From the ground to its top. */
  height: number;
  /** How far it reaches from there to any side. */
  reach: number;
  feet: Feet;
};

/** Where a model touches the ground. */
type Feet = { x: number; z: number; reach: number; places: [x: number, z: number][] };

/** Its radius is about one, and it stands on zero. */
type Base = {
  mound: Loaded[];
  plastic: Loaded[];
  /** How high its top is at places in a square around it, in rows. */
  heights: Float32Array;
};

type Body =
  | { model: Model; base: Base | null; color: number[] }
  | { flat: WebGLTexture; aspect: number };

type Placed = {
  key: string;
  body: Body | null;
  /** Where it is, how high above the surface, and how big. */
  now: Spot | null;
  goal: Spot;
  isTrap: boolean;
  isPreview: boolean;
};

type Spot = {
  x: number;
  y: number;
  z: number;
  size: number;
  /** The radius of its base, and how high the figure stands on it. */
  base: number;
  lift: number;
};

/** By address. */
const portals = new Map<string, Promise<Shape[]>>();

/** The portal in 3D with figures on it. It only draws when something changes. */
export class PortalScene {
  readonly canvas = document.createElement("canvas");
  private readonly gl: WebGL2RenderingContext;
  private readonly uniforms = new Map<string, WebGLUniformLocation | null>();
  private readonly white: WebGLTexture;
  private readonly square: WebGLVertexArrayObject;
  /** A single pixel, for finding out which figure is there. */
  private readonly pixel: WebGLFramebuffer;
  private readonly program: WebGLProgram;
  private readonly outline: WebGLProgram;
  /** Where the outlined figures are in the view, in white. */
  private readonly mask: { buffer: WebGLFramebuffer; picture: WebGLTexture; depth: WebGLRenderbuffer };
  private maskSize = [0, 0];
  /** The keys of the figures that have an outline. */
  private outlined = new Set<string>();
  private readonly watcher: ResizeObserver;
  private readonly still = matchMedia("(prefers-reduced-motion: reduce)");
  private readonly models = new Map<string, Promise<Model>>();
  private readonly bases = new Map<string, Promise<Base | null>>();
  private portal: Loaded[] = [];
  private outer: Outline = { corners: [], isRound: true, ground: [0, 0, 0, 0] };
  private trapSlot: TrapSlot | null = null;
  private placed: Placed[] = [];
  private frame = 0;
  private last = 0;
  private closed = false;

  private turn = 0;
  private tilt = TILT.start;
  /** Where it's turning to by itself, or how fast it still glides after a drag. */
  private goal: { turn: number; tilt: number } | null = null;
  private speed = 0;
  private held = false;
  private lit = { now: 0, goal: 0 };
  private light = { now: [1, 1, 1], goal: [1, 1, 1] };
  /**
   * How high and how far out the figures are, and how high and wide the trap in the slot is,
   * which the view leaves room for.
   */
  private room = { height: 0, reach: 0, trap: 0, side: 0 };

  /** Throws if this PC can't draw it. `onFail` is for problems after that. */
  constructor(
    private readonly parent: HTMLElement,
    private readonly onFail: () => void,
  ) {
    const gl = this.canvas.getContext("webgl2", { antialias: true });
    if (!gl) throw new Error("There's no WebGL 2.");
    this.gl = gl;
    this.canvas.addEventListener("webglcontextlost", this.fail);
    this.canvas.className = "absolute inset-0 size-full";

    this.outline = link(gl, OUTLINE_VERTEX, OUTLINE_FRAGMENT);
    const program = link(gl, VERTEX, FRAGMENT);
    this.program = program;
    gl.useProgram(program);
    for (const name of [
      ...["camera", "model", "kind", "picture", "glow", "color"],
      ...["light", "eye", "lit", "cutoff", "strength", "mark"],
    ]) {
      this.uniforms.set(name, gl.getUniformLocation(program, name));
    }
    gl.uniform1i(this.at("glow"), 1);
    // For models without colors of their own: nothing on them is shiny.
    gl.vertexAttrib4f(3, 1, 1, 1, 0);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.blendFuncSeparate(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA, gl.ONE, gl.ONE_MINUS_SRC_ALPHA);

    this.white = this.texture(new ImageData(new Uint8ClampedArray([255, 255, 255, 255]), 1, 1));
    // Upright, one wide and one tall, standing on zero.
    this.square = this.shape(
      new Float32Array([-0.5, 0, 0, 0.5, 0, 0, 0.5, 1, 0, -0.5, 1, 0]),
      new Float32Array([0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1]),
      new Float32Array([0, 1, 1, 1, 1, 0, 0, 0]),
      new Uint16Array([0, 1, 2, 0, 2, 3]),
    );
    this.pixel = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.pixel);
    for (const [part, format] of [
      [gl.COLOR_ATTACHMENT0, gl.RGBA8],
      [gl.DEPTH_ATTACHMENT, gl.DEPTH_COMPONENT16],
    ]) {
      const buffer = gl.createRenderbuffer();
      gl.bindRenderbuffer(gl.RENDERBUFFER, buffer);
      gl.renderbufferStorage(gl.RENDERBUFFER, format, 1, 1);
      gl.framebufferRenderbuffer(gl.FRAMEBUFFER, part, gl.RENDERBUFFER, buffer);
    }
    this.mask = {
      buffer: gl.createFramebuffer(),
      picture: gl.createTexture(),
      depth: gl.createRenderbuffer(),
    };
    gl.bindTexture(gl.TEXTURE_2D, this.mask.picture);
    for (const [name, value] of [
      [gl.TEXTURE_MIN_FILTER, gl.LINEAR],
      [gl.TEXTURE_MAG_FILTER, gl.LINEAR],
      [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE],
      [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE],
    ]) {
      gl.texParameteri(gl.TEXTURE_2D, name, value);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    this.watcher = new ResizeObserver(() => this.resize());
    this.watcher.observe(parent);
  }

  /** Shows the portal once it's loaded. The next time that's right away. */
  async load(url: string, trapSlot: TrapSlot | null = null) {
    this.trapSlot = trapSlot;
    const loading = portals.get(url) ?? loadModel(url);
    portals.set(url, loading);
    try {
      const parts = await loading;
      if (this.closed) return;
      this.portal = parts.map((part) => this.part(part));
      this.outer = outlineOf(parts);
    } catch {
      portals.delete(url);
      this.fail();
      return;
    }
    this.parent.append(this.canvas);
    this.resize();
  }

  close() {
    this.closed = true;
    cancelAnimationFrame(this.frame);
    this.watcher.disconnect();
    this.canvas.removeEventListener("webglcontextlost", this.fail);
    this.canvas.remove();
    this.gl.getExtension("WEBGL_lose_context")?.loseContext();
  }

  setLight(lit: boolean, color: number[]) {
    this.lit.goal = lit ? 1 : 0;
    this.light.goal = color;
    // There's nothing to fade from while it's off.
    if (this.lit.now === 0) this.light.now = color;
    this.draw();
  }

  setFigures(standers: Stander[]) {
    const before = new Map(this.placed.map((figure) => [figure.key, figure]));
    this.placed = standers.map((stander) => {
      const known = before.get(stander.key);
      if (known) {
        if (known.isPreview && !stander.isPreview && known.now) known.now.y = known.goal.y + ABOVE;
        known.isPreview = stander.isPreview;
        return known;
      }
      const figure: Placed = {
        key: stander.key,
        body: null,
        now: null,
        goal: { x: 0, y: 0, z: 0, size: 0, base: 0, lift: 0 },
        isTrap: stander.isTrap,
        isPreview: stander.isPreview,
      };
      void this.body(stander).then((body) => {
        if (this.closed) return;
        figure.body = body;
        this.arrange();
      }, this.fail);
      return figure;
    });
    // Models stay loaded, because the same ones often come back.
    const kept = new Set(this.placed);
    for (const figure of before.values()) {
      if (!kept.has(figure) && figure.body && "flat" in figure.body) {
        this.gl.deleteTexture(figure.body.flat);
      }
    }
    this.arrange();
  }

  /** Draws a line around these figures, and no others. */
  setOutlined(keys: string[]) {
    this.outlined = new Set(keys);
    this.draw();
  }

  /** Turns it along with the pointer. The distances are parts of the view's width. */
  drag(right: number, down: number, seconds: number) {
    this.held = true;
    this.goal = null;
    const turn = right * 4.5;
    this.turn += turn;
    this.tilt = clamp(this.tilt + down * 2.5, TILT.least, TILT.most);
    this.speed = seconds > 0 ? this.speed * 0.6 + (turn / seconds) * 0.4 : this.speed;
    this.draw();
  }

  hold() {
    this.held = true;
    this.speed = 0;
    this.goal = null;
  }

  /** `idle` is how long the pointer was still before letting go. */
  release(idle: number) {
    this.held = false;
    if (idle > 0.08 || this.still.matches) this.speed = 0;
    this.speed = clamp(this.speed, -9, 9);
    this.draw();
  }

  turnBy(degrees: number) {
    this.speed = 0;
    const from = this.goal ?? { turn: this.turn, tilt: this.tilt };
    this.goal = { ...from, turn: from.turn + (degrees * Math.PI) / 180 };
    this.draw();
  }

  /** Back to how it was at first, the short way around. */
  reset() {
    this.speed = 0;
    this.turn -= Math.round(this.turn / (2 * Math.PI)) * 2 * Math.PI;
    this.goal = { turn: 0, tilt: TILT.start };
    this.draw();
  }

  /** How far it's turned, or will be, in degrees from 0 to 359. */
  get turned() {
    const degrees = Math.round(((this.goal?.turn ?? this.turn) * 180) / Math.PI);
    return ((degrees % 360) + 360) % 360;
  }

  /** The key of the figure at a place in the window, or `null` if there isn't one. */
  figureAt(clientX: number, clientY: number) {
    const { gl, canvas } = this;
    if (this.portal.length === 0 || canvas.width === 0 || canvas.height === 0) return null;
    const bounds = canvas.getBoundingClientRect();
    const column = Math.floor(((clientX - bounds.left) / bounds.width) * canvas.width);
    const row = Math.floor(((bounds.bottom - clientY) / bounds.height) * canvas.height);
    // Draws a number in place of each figure, moved so that only this pixel is in it.
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.pixel);
    gl.viewport(-column, -row, canvas.width, canvas.height);
    this.paint((number) => number);
    const found = new Uint8Array(4);
    gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, found);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    return this.placed[found[0] - 1]?.key ?? null;
  }

  /** About where a figure is in the window, or `null` if it isn't there. */
  boundsOf(key: string) {
    const figure = this.placed.find((figure) => figure.key === key);
    if (!figure?.body || !figure.now) return null;
    const { body, now } = figure;
    const [sin, cos] = [Math.sin(this.turn), Math.cos(this.turn)];
    const x = now.x * cos + now.z * sin;
    const z = now.z * cos - now.x * sin;
    const flat = "flat" in body;
    const side = flat ? (now.size * body.aspect) / 2 : now.base || now.size * body.model.reach * 0.6;
    const top = flat ? now.size * Math.cos(this.tilt) : now.lift + now.size * body.model.height;
    // Only what sticks out of the slot can be seen.
    const bottom = flat || figure !== this.inSlot ? 0 : now.size * STEM;
    return this.around([
      [x - side, now.y + bottom, z],
      [x + side, now.y + bottom, z],
      [x, now.y + bottom, z + (flat ? 0 : side)],
      [x, now.y + top, z],
    ]);
  }

  /** Where the portal itself is in the window. */
  get bounds() {
    if (this.portal.length === 0) return this.parent.getBoundingClientRect();
    return this.around(this.corners());
  }

  /** The trap that's in the slot. */
  private get inSlot() {
    return this.trapSlot ? this.placed.find(({ isTrap }) => isTrap) : undefined;
  }

  /** The places on the outside of the portal and of the trap in it, as it's turned now. */
  private corners() {
    const { corners: portal, isRound } = this.outer;
    const { trap, side } = this.room;
    const [x, , z] = this.trapSlot ?? [0, 0, 0];
    const ends = trap > 0 ? [-side, side] : [];
    const corners = [
      ...portal,
      ...ends.flatMap((right) => ends.map((front) => [x + right, trap, z + front])),
    ];
    // A round one would get a bit bigger and smaller as its stones go by.
    if (isRound) return corners;
    const [sin, cos] = [Math.sin(this.turn), Math.cos(this.turn)];
    return corners.map(([x, y, z]) => [x * cos + z * sin, y, z * cos - x * sin]);
  }

  /** The part of the window around these places. */
  private around(all: number[][]) {
    const aspect = this.canvas.width / this.canvas.height;
    const { camera } = look(this.tilt, aspect, this.corners(), this.room);
    const bounds = this.canvas.getBoundingClientRect();
    const places = all.map(([x, y, z]) => {
      const [across, up, , away] = [0, 1, 2, 3].map(
        (row) => camera[row] * x + camera[row + 4] * y + camera[row + 8] * z + camera[row + 12],
      );
      return [
        bounds.left + ((across / away + 1) / 2) * bounds.width,
        bounds.top + ((1 - up / away) / 2) * bounds.height,
      ];
    });
    const [across, down] = [0, 1].map((axis) => places.map((place) => place[axis]));
    const [left, up] = [Math.min(...across), Math.min(...down)];
    return new DOMRect(left, up, Math.max(...across) - left, Math.max(...down) - up);
  }

  private readonly fail = () => {
    if (!this.closed) this.onFail();
  };

  private at(name: string) {
    return this.uniforms.get(name) ?? null;
  }

  private async body({ model, base, picture }: Stander): Promise<Body> {
    if (model !== null) {
      let loading = this.models.get(model);
      if (!loading) {
        loading = loadModel(model).then((parts) => this.model(parts));
        this.models.set(model, loading);
      }
      try {
        const [figure, under] = await Promise.all([loading, base && this.base(base.model)]);
        return { model: figure, base: under, color: base?.color ?? [] };
      } catch {
        // The picture will do.
      }
    }
    const drawn = await picture();
    return { flat: this.texture(drawn, true), aspect: drawn.width / drawn.height };
  }

  /** `null` if it can't be loaded, and then the figure stands on the portal itself. */
  private base(url: string) {
    let loading = this.bases.get(url);
    if (!loading) {
      loading = loadModel(url).then(
        (shapes) => {
          const parts = (mound: boolean) =>
            this.closed
              ? []
              : shapes
                  .filter(({ colors }) => (colors !== null) === mound)
                  .map((shape) => this.part(shape));
          return { mound: parts(true), plastic: parts(false), heights: tops(shapes) };
        },
        () => null,
      );
      this.bases.set(url, loading);
    }
    return loading;
  }

  private model(shapes: Shape[]): Model {
    const least = [Infinity, Infinity, Infinity];
    const most = [-Infinity, -Infinity, -Infinity];
    const middle = [0, 0, 0];
    let weight = 0;
    for (const { positions, triangles } of shapes) {
      for (let at = 0; at < positions.length; at++) {
        least[at % 3] = Math.min(least[at % 3], positions[at]);
        most[at % 3] = Math.max(most[at % 3], positions[at]);
      }
      for (const corner of triangles) {
        for (let axis = 0; axis < 3; axis++) middle[axis] += positions[corner * 3 + axis];
      }
      weight += triangles.length;
    }
    const center: Model["center"] = [middle[0] / weight, middle[2] / weight];
    let reach = 0;
    for (const { positions } of shapes) {
      for (let at = 0; at < positions.length; at += 3) {
        const away = Math.hypot(positions[at] - center[0], positions[at + 2] - center[1]);
        reach = Math.max(reach, away);
      }
    }
    // The game's own ground is at zero. Tails and the like can hang below the feet, so the
    // lowest point is only right for those that float above it.
    const ground = Math.max(least[1], 0);
    return {
      parts: this.closed ? [] : shapes.map((shape) => this.part(shape)),
      center,
      ground,
      height: most[1] - ground,
      reach,
      feet: feet(shapes, ground, most[1] - ground),
    };
  }

  private part(shape: Shape): Loaded {
    const { gl } = this;
    return {
      shape: this.shape(
        shape.positions,
        shape.normals,
        shape.places,
        shape.triangles,
        shape.colors,
      ),
      corners: shape.triangles.length,
      size: shape.triangles instanceof Uint16Array ? gl.UNSIGNED_SHORT : gl.UNSIGNED_INT,
      picture: shape.texture ? this.texture(shape.texture) : this.white,
      glow: shape.glow ? this.texture(shape.glow) : this.white,
      color: shape.color,
      opacity: shape.opacity,
      glows: shape.glows && !shape.glow,
      cutoff: shape.cutoff,
      isClear: shape.isClear,
    };
  }

  private shape(
    positions: Float32Array<ArrayBuffer>,
    normals: Float32Array<ArrayBuffer>,
    places: Float32Array<ArrayBuffer> | null,
    triangles: Uint16Array<ArrayBuffer> | Uint32Array<ArrayBuffer>,
    colors: Uint8Array<ArrayBuffer> | null = null,
  ) {
    const { gl } = this;
    const shape = gl.createVertexArray();
    gl.bindVertexArray(shape);
    for (const [index, data] of [positions, normals, places, colors].entries()) {
      if (!data) continue;
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
      gl.enableVertexAttribArray(index);
      if (index === 3) gl.vertexAttribPointer(index, 4, gl.UNSIGNED_BYTE, true, 0, 0);
      else gl.vertexAttribPointer(index, index === 2 ? 2 : 3, gl.FLOAT, false, 0, 0);
    }
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, triangles, gl.STATIC_DRAW);
    gl.bindVertexArray(null);
    return shape;
  }

  private texture(picture: TexImageSource, once = false) {
    const { gl } = this;
    const texture = gl.createTexture();
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, picture);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    if (once) {
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    }
    const sharper = gl.getExtension("EXT_texture_filter_anisotropic");
    if (sharper) gl.texParameterf(gl.TEXTURE_2D, sharper.TEXTURE_MAX_ANISOTROPY_EXT, 8);
    return texture;
  }

  /** Gives every figure its spot. They get smaller as the portal fills up. */
  private arrange() {
    const { trapSlot, inSlot } = this;
    const standing = this.placed.filter((figure) => figure !== inSlot);
    if (trapSlot && inSlot?.body) {
      const isFlat = "flat" in inSlot.body;
      const [x, y, z] = trapSlot;
      // A flat one stands at the edge of the slot.
      this.send(inSlot, {
        ...{ x, y: isFlat ? y + STEM * TRAP_SIZE : y, z },
        ...{ size: isFlat ? FIGURE_HEIGHT / 2 : TRAP_SIZE, base: 0, lift: 0 },
      });
    }
    const spots = spread(standing.length);
    for (const [index, figure] of standing.entries()) {
      const { x, z, space } = spots[index];
      if (!figure.body) continue;
      const tall = Math.min(FIGURE_HEIGHT, space * 3.2);
      let [size, base, lift] = [0, 0, 0];
      if ("model" in figure.body) {
        const { height, reach } = figure.body.model;
        // Halfway between what fits and the same scale for all, so that they look like they
        // belong together. Wings and tails may go over the edge of the spot.
        const fits = Math.min(tall / height, (space * 1.5) / reach);
        size = Math.sqrt(fits * (tall / USUAL_HEIGHT));
        if (figure.isTrap) size = Math.min(size, TRAP_SIZE * (tall / FIGURE_HEIGHT));
        if (figure.body.base) {
          const { feet } = figure.body.model;
          size *= ON_BASE;
          base = Math.min(BASE_RADIUS * (tall / FIGURE_HEIGHT), space * 0.97);
          // Those that stand wide get a wider base, and if that's not enough they get smaller.
          const wider = (feet.reach * size) / (base * 0.8);
          if (wider > 1) {
            const most = Math.min(wider, 1.22, (space * 0.97) / base);
            base *= most;
            size *= Math.min(1, (1.15 * most) / wider);
          }
          lift = standOn(figure.body.base.heights, feet, size / base) * base;
        }
      } else {
        size = Math.min(tall * 0.75, space * 1.4);
      }
      this.send(figure, { x, y: 0, z, size, base, lift });
    }
    this.draw();
  }

  /** A new one comes down from above. */
  private send(figure: Placed, goal: Spot) {
    figure.goal = goal;
    const above = figure.isPreview || this.still.matches ? 0 : ABOVE;
    figure.now ??= { ...goal, y: goal.y + above };
  }

  private resize() {
    const { canvas, parent } = this;
    // Finer than the screen, so that small details stay sharp, unless that's too much to draw.
    const fine = Math.sqrt(SMOOTH / (parent.clientWidth * parent.clientHeight));
    const scale = clamp(fine, Math.min(devicePixelRatio, 2), 2);
    const width = Math.round(parent.clientWidth * scale);
    const height = Math.round(parent.clientHeight * scale);
    if (canvas.width !== width || canvas.height !== height) {
      canvas.width = width;
      canvas.height = height;
    }
    // Right away, because changing the size clears it.
    cancelAnimationFrame(this.frame);
    this.frame = 0;
    this.render(performance.now());
  }

  private draw() {
    if (this.closed || this.frame !== 0) return;
    this.frame = requestAnimationFrame((time) => {
      this.frame = 0;
      this.render(time);
    });
  }

  /** Moves everything closer to where it's going. Whether anything still moves. */
  private move(seconds: number) {
    let moving = false;
    const closer = (now: number, goal: number, speed: number, done: number) => {
      if (this.still.matches || Math.abs(goal - now) < done) return goal;
      moving = true;
      return goal + (now - goal) * Math.exp(-seconds * speed);
    };
    this.lit.now = closer(this.lit.now, this.lit.goal, 6, 0.004);
    this.light.now = this.light.now.map((now, i) => closer(now, this.light.goal[i], 9, 0.004));
    const room = { height: 0, reach: 0, trap: 0, side: this.room.side };
    for (const figure of this.placed) {
      const { body, now, goal } = figure;
      if (!body || !now) continue;
      for (const part of ["x", "y", "z", "size", "base", "lift"] as const) {
        now[part] = closer(now[part], goal[part], 13, part === "size" ? goal.size * 0.002 : 5e-5);
      }
      let { height, reach } = "model" in body ? body.model : { height: 1, reach: 0.5 };
      if (figure === this.inSlot) {
        room.trap = goal.y + goal.size * height;
        room.side = goal.size * reach;
        continue;
      }
      if ("model" in body && body.base) {
        const { center, feet } = body.model;
        reach += Math.hypot(center[0] - feet.x, center[1] - feet.z);
      }
      room.height = Math.max(room.height, goal.size * height + goal.lift);
      room.reach = Math.max(room.reach, goal.size * reach + Math.hypot(goal.x, goal.z));
    }
    this.room = {
      height: closer(this.room.height, room.height, 9, 2e-4),
      reach: closer(this.room.reach, room.reach, 9, 2e-4),
      trap: closer(this.room.trap, room.trap, 9, 2e-4),
      side: room.side,
    };
    if (this.goal) {
      this.turn = closer(this.turn, this.goal.turn, 11, 0.002);
      this.tilt = closer(this.tilt, this.goal.tilt, 11, 0.002);
      if (this.turn === this.goal.turn && this.tilt === this.goal.tilt) this.goal = null;
    } else if (!this.held && this.speed !== 0) {
      this.turn += this.speed * seconds;
      this.speed *= Math.exp(-seconds * 5);
      if (Math.abs(this.speed) < 0.02) this.speed = 0;
      else moving = true;
    }
    return moving;
  }

  private render(time: number) {
    const { gl, canvas } = this;
    if (this.portal.length === 0 || canvas.width === 0 || canvas.height === 0) return;
    // After a pause it starts moving now, and not from the last time it was drawn.
    const seconds = this.last === 0 ? 0.016 : clamp((time - this.last) / 1000, 0, 0.05);
    const moving = this.move(seconds);
    this.last = moving ? time : 0;

    gl.viewport(0, 0, canvas.width, canvas.height);
    this.paint(null);
    this.drawOutline();
    if (moving) this.draw();
  }

  private drawOutline() {
    const { gl, canvas, mask } = this;
    const chosen = this.placed.map(
      ({ key, body, isPreview }) => body !== null && (isPreview || this.outlined.has(key)),
    );
    if (!chosen.includes(true)) return;
    const { width, height } = canvas;
    gl.bindFramebuffer(gl.FRAMEBUFFER, mask.buffer);
    if (this.maskSize[0] !== width || this.maskSize[1] !== height) {
      this.maskSize = [width, height];
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, mask.picture);
      gl.texImage2D(
        ...[gl.TEXTURE_2D, 0, gl.RGBA8, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null] as const,
      );
      gl.framebufferTexture2D(
        ...[gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, mask.picture, 0] as const,
      );
      gl.bindRenderbuffer(gl.RENDERBUFFER, mask.depth);
      gl.renderbufferStorage(gl.RENDERBUFFER, gl.DEPTH_COMPONENT16, width, height);
      gl.framebufferRenderbuffer(
        ...[gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.RENDERBUFFER, mask.depth] as const,
      );
    }
    // Only what can be seen of them, so what's in front of them hides that part.
    this.paint((number) => (chosen[number - 1] ? 255 : 0));
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);

    gl.useProgram(this.outline);
    gl.uniform1f(gl.getUniformLocation(this.outline, "scale"), width / this.parent.clientWidth);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, mask.picture);
    gl.bindVertexArray(null);
    gl.disable(gl.DEPTH_TEST);
    gl.enable(gl.BLEND);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.disable(gl.BLEND);
    gl.enable(gl.DEPTH_TEST);
    // The mask can't be in use the next time it's drawn on.
    gl.bindTexture(gl.TEXTURE_2D, this.white);
    gl.useProgram(this.program);
  }

  /** Draws everything as it is now, or only a number from 0 to 255 in place of each figure. */
  private paint(marks: ((number: number) => number) | null) {
    const { gl, canvas, tilt } = this;
    const { camera, eye } = look(tilt, canvas.width / canvas.height, this.corners(), this.room);
    const mark = (number: number) => gl.uniform1f(this.at("mark"), marks ? marks(number) : -1);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.uniformMatrix4fv(this.at("camera"), false, camera);
    gl.uniform3fv(this.at("eye"), eye);
    gl.uniform3fv(this.at("light"), this.light.now);
    gl.uniform1f(this.at("lit"), this.lit.now);

    // The portal can be in front of a figure, so it's drawn as a zero.
    gl.uniform1f(this.at("mark"), marks ? 0 : -1);
    // What the portal stands on is in the way of nothing.
    const [sin, cos] = [Math.sin(this.turn), Math.cos(this.turn)];
    const [front, y, wide, long] = this.outer.ground;
    if (!marks) this.shadow(front * sin, y - 0.001, front * cos, wide * 1.2, long * 1.2, 0.6);
    const place = turned(sin, cos, 1, 0, 0, 0);
    const [clear, solid] = [true, false].map((isClear) =>
      this.portal.filter((part) => part.isClear === isClear),
    );
    this.parts(solid, place, ({ glows }) => (glows ? KINDS.surface : KINDS.portal));
    // A clear floor comes after what you can see through it, and before what stands on it.
    if (!marks) gl.enable(gl.BLEND);
    this.parts(clear, place, () => KINDS.clear);
    gl.disable(gl.BLEND);

    const { inSlot } = this;
    const standing = this.placed.flatMap((figure, index) => {
      const { body, now, isTrap, isPreview } = figure;
      if (!body || !now || (isPreview && !marks)) return [];
      const x = now.x * cos + now.z * sin;
      const z = now.z * cos - now.x * sin;
      return [{ ...now, body, x, z, number: index + 1, isTrap, isInSlot: figure === inSlot }];
    });
    for (const { body, x, y, z, size, base, isInSlot } of marks ? [] : standing) {
      if (isInSlot) continue;
      const wide = "model" in body ? Math.min(body.model.reach, body.model.height * 0.45) : 0.4;
      const radius = base * 1.35 || size * wide * 1.25;
      this.shadow(x, 0.0004, z, radius, radius, 0.5 * clamp(1 - y * 20, 0, 1));
    }
    const traps: (() => void)[] = [];
    for (const { body, x, y, z, size, base, lift, number, isTrap, isInSlot } of standing) {
      if (!("model" in body)) continue;
      mark(number);
      const { parts, center, ground, feet } = body.model;
      if (body.base) {
        const place = turned(sin, cos, base, x, y, z);
        this.parts(body.base.mound, place, () => KINDS.mound);
        this.parts(body.base.plastic, place, () => KINDS.plastic, body.color);
      }
      const [middleX, middleZ] = isInSlot ? [0, 0] : body.base ? [feet.x, feet.z] : center;
      const [left, front] = [middleX * size, middleZ * size];
      const place = turned(
        sin,
        cos,
        size,
        x - (left * cos + front * sin),
        y + lift - (isInSlot ? 0 : ground * size),
        z - (front * cos - left * sin),
      );
      if (isTrap && !marks) traps.push(() => this.crystal(parts, place));
      else this.parts(parts, place, () => KINDS.figure);
    }
    // After everything that can be seen through them.
    for (const draw of traps) draw();
    // Flat ones always face the view, and have soft edges, so the closest comes last.
    if (!marks) gl.enable(gl.BLEND);
    gl.uniform1i(this.at("kind"), KINDS.flat);
    for (const { body, x, y, z, size, number } of standing.sort((a, b) => a.z - b.z)) {
      if (!("flat" in body)) continue;
      mark(number);
      const [up, back] = [Math.cos(tilt) * size, Math.sin(tilt) * size];
      gl.uniformMatrix4fv(this.at("model"), false, [
        ...[size * body.aspect, 0, 0, 0],
        ...[0, up, -back, 0],
        ...[0, back, up, 0],
        ...[x, y + 0.001, z + back * 0.35, 1],
      ]);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, body.flat);
      gl.bindVertexArray(this.square);
      gl.drawElements(gl.TRIANGLES, 6, gl.UNSIGNED_SHORT, 0);
    }
    gl.disable(gl.BLEND);
  }

  /** Only the surface that's closest to the eye, because the inside of it would be a mess. */
  private crystal(parts: Loaded[], place: number[]) {
    const { gl } = this;
    gl.colorMask(false, false, false, false);
    this.parts(parts, place, () => KINDS.crystal);
    gl.colorMask(true, true, true, true);
    gl.enable(gl.BLEND);
    this.parts(parts, place, () => KINDS.crystal);
    gl.disable(gl.BLEND);
  }

  private parts(
    parts: Loaded[],
    place: number[],
    kind: (part: Loaded) => number,
    color?: number[],
  ) {
    const { gl } = this;
    gl.uniformMatrix4fv(this.at("model"), false, place);
    for (const part of parts) {
      gl.uniform1i(this.at("kind"), kind(part));
      gl.uniform3fv(this.at("color"), color ?? part.color);
      gl.uniform1f(this.at("cutoff"), part.cutoff);
      gl.uniform1f(this.at("strength"), part.opacity);
      gl.activeTexture(gl.TEXTURE1);
      gl.bindTexture(gl.TEXTURE_2D, part.glow);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, part.picture);
      gl.bindVertexArray(part.shape);
      gl.drawElements(gl.TRIANGLES, part.corners, part.size, 0);
    }
  }

  /** `wide` is how far it reaches to the portal's sides, and `long` to its front and back. */
  private shadow(x: number, y: number, z: number, wide: number, long: number, strength: number) {
    const { gl } = this;
    const [sin, cos] = [Math.sin(this.turn), Math.cos(this.turn)];
    gl.enable(gl.BLEND);
    gl.depthMask(false);
    gl.uniform1i(this.at("kind"), KINDS.shadow);
    gl.uniform1f(this.at("strength"), strength);
    // The square, lying down.
    gl.uniformMatrix4fv(this.at("model"), false, [
      ...[wide * 2 * cos, 0, wide * -2 * sin, 0],
      ...[long * -2 * sin, 0, long * -2 * cos, 0],
      ...[0, 1, 0, 0],
      ...[x + long * sin, y, z + long * cos, 1],
    ]);
    gl.bindVertexArray(this.square);
    gl.drawElements(gl.TRIANGLES, 6, gl.UNSIGNED_SHORT, 0);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
  }
}

/** Throws if the shaders don't work on this PC. */
function link(gl: WebGL2RenderingContext, vertex: string, fragment: string) {
  const program = gl.createProgram();
  for (const [type, source] of [
    [gl.VERTEX_SHADER, vertex],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const shader = gl.createShader(type)!;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    throw new Error(gl.getProgramInfoLog(program) ?? "The shaders don't work.");
  }
  return program;
}

/** Where a model that's this tall touches the ground. */
function feet(shapes: Shape[], ground: number, tall: number): Feet {
  const places: Feet["places"] = [];
  for (const { positions } of shapes) {
    for (let at = 0; at < positions.length; at += 3) {
      const up = (positions[at + 1] - ground) / tall;
      if (up > -0.035 && up < 0.05) places.push([positions[at], positions[at + 2]]);
    }
  }
  const sorted = (values: number[]) => values.sort((a, b) => a - b);
  // Without the few that are the furthest out, such as the tip of a tail.
  const middle = (axis: 0 | 1) => {
    const all = sorted(places.map((place) => place[axis]));
    return (part(all, 0.04) + part(all, 0.96)) / 2;
  };
  const [x, z] = [middle(0), middle(1)];
  const away = sorted(places.map((place) => Math.hypot(place[0] - x, place[1] - z)));
  return { x, z, reach: part(away, 0.85), places };
}

/** How high something is on a base, from the part of the feet that are on top of it. */
function standOn(heights: Float32Array, feet: Feet, size: number) {
  const under = feet.places
    .map(([x, z]) => {
      const [column, row] = [toPlace((x - feet.x) * size), toPlace((z - feet.z) * size)];
      const inside = Math.min(column, row) >= 0 && Math.max(column, row) < PLACES;
      return inside ? heights[Math.floor(row) * PLACES + Math.floor(column)] : 0;
    })
    .filter((height) => height > 0.3)
    .sort((a, b) => a - b);
  // Some toes sink in a little, so that the others don't float.
  return part(under, 0.45) || 0.6;
}

/** How high the top of a base is at each place, for `Base.heights`. */
function tops(shapes: Shape[]) {
  const heights = new Float32Array(PLACES * PLACES);
  for (const { positions, triangles } of shapes) {
    for (let at = 0; at < triangles.length; at += 3) {
      const [a, b, c] = [0, 1, 2].map((corner) => {
        const from = triangles[at + corner] * 3;
        return [toPlace(positions[from]), toPlace(positions[from + 2]), positions[from + 1]];
      });
      const area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
      if (area === 0) continue;
      // Every place whose middle is in the triangle.
      const from = (axis: number) => Math.ceil(Math.min(a[axis], b[axis], c[axis]) - 0.5);
      const to = (axis: number) => Math.floor(Math.max(a[axis], b[axis], c[axis]) - 0.5);
      for (let row = from(1); row <= to(1); row++) {
        for (let column = from(0); column <= to(0); column++) {
          const [x, z] = [column + 0.5 - a[0], row + 0.5 - a[1]];
          const toB = (x * (c[1] - a[1]) - (c[0] - a[0]) * z) / area;
          const toC = ((b[0] - a[0]) * z - x * (b[1] - a[1])) / area;
          if (toB < 0 || toC < 0 || toB + toC > 1) continue;
          const height = a[2] + (b[2] - a[2]) * toB + (c[2] - a[2]) * toC;
          const place = row * PLACES + column;
          heights[place] = Math.max(heights[place], height);
        }
      }
    }
  }
  return heights;
}

/** Where something is in a row of `Base.heights`, which goes a bit past the base's sides. */
function toPlace(position: number) {
  return (position / 1.1 + 1) * (PLACES / 2);
}

/** The value that this part of the others are below, or zero if there are none. */
function part(sorted: number[], below: number) {
  return sorted[Math.floor(sorted.length * below)] ?? 0;
}

/** Spots for a number of figures, and how much space each has around it. */
function spread(count: number) {
  // In a circle, and in two of them when it gets crowded.
  const inside = count <= 6 ? 0 : count <= 8 ? 1 : Math.round(count * 0.3);
  const circle = (count: number, edge: number) => {
    if (count === 1) return [{ x: 0, z: 0, space: edge }];
    const half = Math.sin(Math.PI / count);
    const away = edge / (1 + half);
    return Array.from({ length: count }, (_, index) => {
      // Two are at the front, and the sides mirror each other.
      const angle = ((index + 0.5) * 2 * Math.PI) / count;
      return { x: -Math.sin(angle) * away, z: Math.cos(angle) * away, space: away * half };
    });
  };
  const outer = circle(count - inside, SURFACE_RADIUS * 0.96);
  if (inside === 0) return outer;
  const left = Math.hypot(outer[0].x, outer[0].z) - outer[0].space;
  // Neither circle's figures should be much bigger than the other's.
  return [
    ...outer,
    ...circle(inside, left).map((spot) => ({
      ...spot,
      space: Math.min(spot.space, outer[0].space * 1.25),
    })),
  ];
}

/** Measures a portal for the view. */
function outlineOf(shapes: Shape[]): Outline {
  const all = shapes.flatMap(({ positions }) =>
    Array.from({ length: positions.length / 3 }, (_, corner) =>
      Array.from(positions.subarray(corner * 3, corner * 3 + 3)),
    ),
  );
  const [bottom, top] = all.reduce(
    ([low, high], [, y]) => [Math.min(low, y), Math.max(high, y)],
    [Infinity, -Infinity],
  );
  const tall = (top - bottom) / PARTS;
  const ways = Array.from({ length: SIDES }, (_, side) => {
    const angle = (side * 2 * Math.PI) / SIDES;
    return [Math.sin(angle), Math.cos(angle)];
  });
  // In each part of its height, what reaches the furthest to each side.
  const parts = Array.from({ length: PARTS }, () => ways.map(() => ({ far: -Infinity, x: 0, z: 0 })));
  for (const [x, y, z] of all) {
    const part = parts[Math.min(Math.floor((y - bottom) / tall), PARTS - 1)];
    for (const [side, [right, front]] of ways.entries()) {
      const far = x * right + z * front;
      if (far > part[side].far) part[side] = { far, x, z };
    }
  }
  const sides = ways.map((_, side) => Math.max(...parts.map((part) => part[side].far)));
  const isRound = Math.max(...sides) < Math.min(...sides) * 1.15;
  const corners = parts.flatMap((part, index) => {
    const places = part.filter(({ far }) => far > -Infinity);
    const radius = Math.max(...places.map(({ x, z }) => Math.hypot(x, z)));
    const around = isRound ? ways.map(([x, z]) => ({ x: x * radius, z: z * radius })) : places;
    return [index, index + 1].flatMap((end) =>
      around.map(({ x, z }) => [x, bottom + end * tall, z]),
    );
  });
  const low = corners.slice(0, corners.length / PARTS);
  const [left, , back] = [0, 1, 2].map((axis) => Math.min(...low.map((corner) => corner[axis])));
  const [right, , front] = [0, 1, 2].map((axis) => Math.max(...low.map((corner) => corner[axis])));
  return {
    corners,
    isRound,
    ground: [(front + back) / 2, bottom, (right - left) / 2, (front - back) / 2],
  };
}

/** Turned around the middle, made bigger and moved. */
function turned(sin: number, cos: number, size: number, x: number, y: number, z: number) {
  return [
    ...[cos * size, 0, -sin * size, 0],
    ...[0, size, 0, 0],
    ...[sin * size, 0, cos * size, 0],
    ...[x, y, z, 1],
  ];
}

/**
 * The closest view that has the whole portal in it, and the room for the figures. `portal` is
 * the places on its outside.
 */
function look(
  tilt: number,
  aspect: number,
  portal: number[][],
  room: { height: number; reach: number },
) {
  const [sin, cos] = [Math.sin(tilt), Math.cos(tilt)];
  // How far away it must be for the top, the bottom and both sides to fit.
  let [top, bottom, left, right] = [-Infinity, -Infinity, -Infinity, -Infinity];
  const figures = [
    { radius: SURFACE_RADIUS * 0.6, y: room.height },
    { radius: room.reach, y: room.height / 2 },
  ].flatMap(({ radius, y }) =>
    Array.from({ length: SIDES }, (_, side) => {
      const angle = (side * 2 * Math.PI) / SIDES;
      return [Math.sin(angle) * radius, y, Math.cos(angle) * radius];
    }),
  );
  for (const [x, y, z] of [...portal, ...figures]) {
    const [up, near] = [y * cos - z * sin, y * sin + z * cos];
    top = Math.max(top, near + up / VIEW);
    bottom = Math.max(bottom, near - up / VIEW);
    left = Math.max(left, near - x / (VIEW * aspect));
    right = Math.max(right, near + x / (VIEW * aspect));
  }
  const middle = ((top - bottom) * VIEW) / 2;
  const side = ((right - left) * VIEW * aspect) / 2;
  const away = Math.max((top + bottom) / 2, (left + right) / 2) * 1.03;
  const [close, far] = [away - 0.2, away + 0.2];
  const [flat, tall] = [1 / (VIEW * aspect), 1 / VIEW];
  const [a, b] = [(far + close) / (close - far), (2 * far * close) / (close - far)];
  // The tilt, then the distance, then the perspective.
  const camera = [
    ...[flat, 0, 0, 0],
    ...[0, cos * tall, sin * a, -sin],
    ...[0, -sin * tall, cos * a, -cos],
    ...[-side * flat, -middle * tall, -away * a + b, away],
  ];
  const eye = [side, middle * cos + away * sin, away * cos - middle * sin];
  return { camera, eye };
}

function clamp(value: number, least: number, most: number) {
  return Math.min(Math.max(value, least), most);
}
