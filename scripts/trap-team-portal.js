// Makes the portal that the Portal screen shows for Trap Team, from a 3D scan of a real one:
// bun scripts/trap-team-portal.js <folder with the scan> [width of the textures]
//
// The stones, the gate and the clamps are the scan's own, cleaned up. What's clear, shiny or
// behind something doesn't scan well, so the ring, the floor, the grille and the inside of the
// slot are made again here, from what the scan has of their sizes, colors, bumps, cracks and holes. Everything here is in
// millimeters, the middle of the surface that figures stand on is at zero, and the front is
// where the third number grows.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { crc32, deflateSync, inflateSync } from "node:zlib";

const { sin, cos, abs, max, min, hypot, atan2, PI, sqrt, floor, ceil, exp, round } = Math;
const clamp = (v, a, b) => min(max(v, a), b);
const mix = (a, b, t) => a + (b - a) * t;
const step = (a, b, x) => {
  const t = clamp((x - a) / (b - a), 0, 1);
  return t * t * (3 - 2 * t);
};
const minus = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const unit = (a) => {
  const l = hypot(a[0], a[1], a[2]) || 1;
  return [a[0] / l, a[1] / l, a[2] / l];
};
/** From 0 to 1, and always the same for the same numbers. */
const pick = (i, j = 0, k = 0) => {
  let h = Math.imul(i + 11, 73856093) ^ Math.imul(j + 7, 19349663) ^ Math.imul(k + 3, 83492791);
  h = Math.imul(h ^ (h >>> 15), 0x2c1b3c6d);
  h = Math.imul(h ^ (h >>> 12), 0x297a2d39);
  return ((h ^ (h >>> 15)) >>> 0) / 4294967296;
};
/** From -1 to 1, and smooth. */
const noise = (x, y, z) => {
  const [i, j, k] = [floor(x), floor(y), floor(z)];
  let [u, v, w] = [x - i, y - j, z - k];
  u *= u * (3 - 2 * u);
  v *= v * (3 - 2 * v);
  w *= w * (3 - 2 * w);
  const row = (b, c) => mix(pick(i, j + b, k + c), pick(i + 1, j + b, k + c), u);
  return mix(mix(row(0, 0), row(1, 0), v), mix(row(0, 1), row(1, 1), v), w) * 2 - 1;
};
const started = performance.now();
const say = (...words) => console.log(`${((performance.now() - started) / 1000).toFixed(1)}s`, ...words);

// The scan.

/** The middle of the ring's top edge in the scan, and which way is right, up and to the front. */
const MIDDLE = [-0.0367842, 0.0244936, 0.0215851];
const LEVEL = [
  [0.999823, 0.018793, 0],
  [-0.018793, 0.999823, -0.000968],
  [-0.000018, 0.000968, 1],
];
const TURN = (-122.1 * PI) / 180;
/** With this, the surface for figures is as big as on the other portals: 57.9 from the middle. */
const SCALE = 588;
/** How far the floor is below the ring's top edge. */
const DEEP = 13;
/** The table. */
const BOTTOM = -16.9;

const folder = process.argv[2];
const SIZE = Number(process.argv[3] ?? 2048);
if (!folder) throw new Error("Add the folder with the scan's .obj file and its diffuse.jpg picture.");
const find = (end) => `${folder}/${readdirSync(folder).find((name) => name.endsWith(end))}`;

const spots = [];
const places = [];
const scanned = [];
for (const line of readFileSync(find(".obj"), "latin1").split("\n")) {
  const words = line.split(" ");
  if (words[0] === "v") {
    const from = [1, 2, 3].map((k) => Number(words[k]) - MIDDLE[k - 1]);
    const [x, y, z] = LEVEL.map((way) => dot(way, from) * SCALE);
    const [s, c] = [sin(TURN), cos(TURN)];
    spots.push([x * c + z * s, y + DEEP, z * c - x * s]);
  } else if (words[0] === "vt") places.push([Number(words[1]), 1 - Number(words[2])]);
  else if (words[0] === "f") {
    // Each corner has where it is, and where it is on the picture.
    scanned.push(
      [1, 2, 3].map((k) => {
        const [spot, place] = words[k].split("/").map(Number);
        return [...spots[spot - 1], ...places[place - 1]];
      }),
    );
  }
}

/** The pixels of a picture, in red, green and blue. */
async function pixelsOf(path) {
  const file = Buffer.from(await new Bun.Image(readFileSync(path)).png().bytes());
  const [wide, tall, kind] = [file.readUInt32BE(16), file.readUInt32BE(20), file[25]];
  const parts = kind === 6 ? 4 : 3;
  const data = [];
  for (let at = 8; at < file.length; ) {
    const length = file.readUInt32BE(at);
    if (file.toString("latin1", at + 4, at + 8) === "IDAT") data.push(file.subarray(at + 8, at + 8 + length));
    at += length + 12;
  }
  const raw = inflateSync(Buffer.concat(data));
  const row = wide * parts;
  const pixels = new Uint8Array(row * tall);
  for (let y = 0; y < tall; y++) {
    const filter = raw[y * (row + 1)];
    const [from, to] = [y * (row + 1) + 1, y * row];
    for (let x = 0; x < row; x++) {
      const left = x >= parts ? pixels[to + x - parts] : 0;
      const up = y ? pixels[to + x - row] : 0;
      let guess = 0;
      if (filter === 1) guess = left;
      else if (filter === 2) guess = up;
      else if (filter === 3) guess = (left + up) >> 1;
      else if (filter === 4) {
        const corner = x >= parts && y ? pixels[to + x - row - parts] : 0;
        const [a, b, c] = [abs(up - corner), abs(left - corner), abs(left + up - 2 * corner)];
        guess = a <= b && a <= c ? left : b <= c ? up : corner;
      }
      pixels[to + x] = raw[from + x] + guess;
    }
  }
  return { pixels, wide, parts };
}

/** The scan's picture, and smaller ones of it: each is half as big as the last. */
const pictures = [await pixelsOf(find("diffuse.jpg"))];
while (pictures.at(-1).wide > 256) {
  const { pixels: from, wide, parts } = pictures.at(-1);
  const [size, row] = [wide / 2, wide * parts];
  const pixels = new Uint8Array(size * size * 3);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const first = 2 * y * row + 2 * x * parts;
      for (let k = 0; k < 3; k++) {
        const at = first + k;
        pixels[(y * size + x) * 3 + k] = (from[at] + from[at + parts] + from[at + row] + from[at + row + parts] + 2) >> 2;
      }
    }
  }
  pictures.push({ pixels, wide: size, parts: 3 });
}
/** The scan's color at a place on its picture, from 0 to 1. A higher level is a blurrier one. */
const colorAt = (u, v, level = 0) => {
  const { pixels, wide, parts } = pictures[level];
  const [x, y] = [clamp(u * wide - 0.5, 0, wide - 1.001), clamp(v * wide - 0.5, 0, wide - 1.001)];
  const [i, j] = [floor(x), floor(y)];
  const row = wide * parts;
  const first = j * row + i * parts;
  const color = [0, 0, 0];
  for (let k = 0; k < 3; k++) {
    const at = first + k;
    const [up, down] = [mix(pixels[at], pixels[at + parts], x - i), mix(pixels[at + row], pixels[at + row + parts], x - i)];
    color[k] = mix(up, down, y - j) / 255;
  }
  return color;
};
const brightness = ([r, g, b]) => 0.3 * r + 0.59 * g + 0.11 * b;
say(`read the scan: ${scanned.length} triangles`);

// The ring, which goes through the housing and the clamps.

/** The middle of its cross-section, and how far that reaches to each side before the corners. */
const RING = { out: 66.05, high: 9, low: -3.2, round: 4.3 };
/** How far something is from the ring. It's less than zero inside. */
const toRing = ([x, y, z]) =>
  hypot(hypot(x, z) - RING.out, y - clamp(y, RING.low, RING.high)) - RING.round;

// Cutting out the parts.

const centerOf = ([a, b, c]) => [0, 1, 2, 3, 4].map((k) => (a[k] + b[k] + c[k]) / 3);
/** What's left of triangles on the side of a plane where this is above zero. */
const cut = (triangles, side) =>
  triangles.flatMap((corners) => {
    const far = corners.map(side);
    if (far.every((d) => d >= 0)) return [corners];
    if (far.every((d) => d < 0)) return [];
    const kept = [];
    for (const [i, corner] of corners.entries()) {
      const next = (i + 1) % 3;
      if (far[i] >= 0) kept.push(corner);
      if (far[i] >= 0 !== far[next] >= 0) {
        const t = far[i] / (far[i] - far[next]);
        kept.push(corner.map((l, k) => mix(l, corners[next][k], t)));
      }
    }
    return kept.slice(2).map((_, i) => [kept[0], kept[i + 1], kept[i + 2]]);
  });
/** The same triangles with shared corners, and only the biggest piece that hangs together. */
const weld = (triangles) => {
  const known = new Map();
  const corners = [];
  const faces = [];
  for (const triangle of triangles) {
    const face = triangle.map((corner) => {
      const key = corner.slice(0, 3).map((l) => round(l * 2000)).join();
      if (!known.has(key)) known.set(key, corners.push(corner.slice(0, 3)) - 1);
      return known.get(key);
    });
    if (new Set(face).size === 3) faces.push(face);
  }
  const group = corners.map((_, i) => i);
  const root = (i) => {
    while (group[i] !== i) i = group[i] = group[group[i]];
    return i;
  };
  for (const [a, b, c] of faces) {
    group[root(a)] = root(b);
    group[root(b)] = root(c);
  }
  const sizes = new Map();
  for (const [a] of faces) sizes.set(root(a), (sizes.get(root(a)) ?? 0) + 1);
  const biggest = [...sizes].reduce((best, one) => (one[1] > best[1] ? one : best))[0];
  const kept = faces.filter(([a]) => root(a) === biggest);
  const numbers = new Map();
  for (const corner of kept.flat()) if (!numbers.has(corner)) numbers.set(corner, numbers.size);
  return {
    corners: [...numbers.keys()].map((i) => corners[i]),
    faces: kept.map((face) => face.map((i) => numbers.get(i))),
  };
};

/** Directions of the clamps from the middle, in degrees from the front. */
const CLAMPS = [90, 180, 270];
/** Where something is for a clamp: along the ring, up, and how far out. And back. */
const toClamp = (angle, [x, y, z]) => {
  const [s, c] = [sin((angle * PI) / 180), cos((angle * PI) / 180)];
  return [x * c - z * s, y, x * s + z * c];
};
const fromClamp = (angle, [along, y, out]) => {
  const [s, c] = [sin((angle * PI) / 180), cos((angle * PI) / 180)];
  return [along * c + out * s, y, out * c - along * s];
};

/** The stone in the housing's wall that the cable comes out of: how high, and how far to the front. */
const CABLE = { y: [-7.4, 5.2], z: [78.3, 92.8] };
const inWindow = ([, y, z], more) =>
  y > CABLE.y[0] - more && y < CABLE.y[1] + more && z > CABLE.z[0] - more && z < CABLE.z[1] + more;
/**
 * The slot for traps, which has six sides and two of them to the front and back. The scan has its
 * edge: where the middle is, how far that is from each side, and how high. Further down it was too
 * dark to scan, except for something pale at the bottom.
 */
const SLOT = { x: 0.06, z: 75.06, side: 6, high: 16, bottom: -9.2 };
/** How far something is from the slot's middle, measured straight to the closest side. */
const toSlot = ([x, , z]) =>
  max(abs(z - SLOT.z), abs(z - SLOT.z) / 2 + (abs(x - SLOT.x) * sqrt(3)) / 2);
/** How high the stone around the slot is, which goes down to its edge. */
const slotEdge = (far) => SLOT.high + 0.64 * (far - SLOT.side);
const isPale = ([, , , u, v]) => brightness(colorAt(u, v, 4)) > 0.52;
const above = (height) => ([, y]) => y - height;

const block = cut(
  scanned.filter((corners) => {
    const center = centerOf(corners);
    const [x, y, z] = center;
    if (abs(x) > 28.9 || z < 51.4 || z > 134 || y < BOTTOM - 2 || y > 20) return false;
    if (z < 68 && abs(x) > 27.9) return false;
    // The ring, the floor, what's under both, and the cable.
    if (z < 67 && abs(x) > 26.3 && toRing(center) < 0.75) return false;
    if (z < 67.5 && y < -6.5 && (isPale(center) || z < 62)) return false;
    if (x > 20 && inWindow(center, 0)) return false;
    return !(y < BOTTOM + 3 && isPale(center));
  }),
  ([, y, z]) => (z < 56 ? y : y - BOTTOM),
);
const housing = cut(block, (corner) => toSlot(corner) - SLOT.side);
// The stone at the same place in the other wall, mirrored.
const patch = scanned
  .filter((corners) => centerOf(corners)[0] < -20 && abs(centerOf(corners)[0]) < 26 && inWindow(centerOf(corners), 0.5))
  .map((corners) => corners.map(([x, ...rest]) => [-x, ...rest]).reverse());
const clamps = CLAMPS.map((angle) =>
  cut(
    scanned.filter((corners) => {
      const center = centerOf(corners);
      const [along, y, out] = toClamp(angle, center);
      if (abs(along) > 13.2 || out < 57.4 || out > 76.5 || y < BOTTOM - 2 || y > 20) return false;
      if (toRing(center) < (abs(along) > 11.9 ? 2 : 0.9) && abs(along) > 11) return false;
      if (abs(along) > 10.5 && isPale(center)) return false;
      // Nobody can see the sides of the foot in the scan.
      return y > -6.4 || (abs(along) < 8.3 && out > 72.3);
    }),
    (corner) => (toClamp(angle, corner)[2] < 66 ? corner[1] : corner[1] - BOTTOM),
  ),
);
/**
 * The grille behind the gate's bars is flat, with round holes in rows. This is how high it is at
 * 100 to the front and how steep, then where the holes are, and how big.
 */
const GRILLE = { high: 8.01, steep: -0.4955, middle: -0.08, across: 2.264, first: 93.997, rows: 1.756, hole: 0.57 };
const STEEP = hypot(1, GRILLE.steep);
/** How far something is in front of the grille, if it's where the bars are. */
const toGrille = ([x, y, z]) =>
  abs(x) < 13.3 && z > 91.5 && z < 116 ? (y - GRILLE.high - GRILLE.steep * (z - 100)) / STEEP : Infinity;
const isGrille = (part, spot) => part.name === "housing" && abs(toGrille(spot)) < 0.05;
/** How far it is from the middle of the closest hole: to the right, and down the slope. */
const toHole = ([x, , z]) => {
  const row = round((z - GRILLE.first) / GRILLE.rows);
  const right = x - GRILLE.middle - (row % 2 ? 0 : GRILLE.across / 2);
  return [right - round(right / GRILLE.across) * GRILLE.across, (z - GRILLE.first - row * GRILLE.rows) * STEEP];
};
/** How many triangles each gets in the model, and how often its bumps are smoothed out first. */
const parts = [
  { name: "housing", triangles: housing, most: 14000, smooth: 2 },
  { name: "patch", triangles: patch, most: 260, smooth: 2 },
  ...clamps.map((triangles, i) => ({
    ...{ name: `clamp ${CLAMPS[i]}`, angle: CLAMPS[i], triangles, most: 1900, smooth: 6 },
  })),
];

/** The sides of triangles that only one of them has. */
const rimOf = (faces) => {
  const seen = new Map();
  for (const face of faces) {
    for (let i = 0; i < 3; i++) {
      const [a, b] = [face[i], face[(i + 1) % 3]];
      const key = a < b ? a * 1e6 + b : b * 1e6 + a;
      seen.set(key, (seen.get(key) ?? 0) + 1);
    }
  }
  return [...seen].filter(([, count]) => count === 1).map(([key]) => [floor(key / 1e6), key % 1e6]);
};
const neighborsOf = ({ corners, faces }) => {
  const near = corners.map(() => new Set());
  for (const [a, b, c] of faces) {
    near[a].add(b).add(c);
    near[b].add(a).add(c);
    near[c].add(a).add(b);
  }
  return near.map((set) => [...set]);
};
const normalsOf = ({ corners, faces }) => {
  const sums = corners.map(() => [0, 0, 0]);
  for (const face of faces) {
    const [p, q, r] = face.map((i) => corners[i]);
    const n = cross(minus(q, p), minus(r, p));
    for (const i of face) for (let k = 0; k < 3; k++) sums[i][k] += n[k];
  }
  return sums.map(unit);
};

/** Takes the bumps out, and closes what's open around the ring. */
function clean(part) {
  const { corners, faces } = part;
  const near = neighborsOf(part);
  const rim = corners.map(() => []);
  for (const [a, b] of rimOf(faces)) {
    rim[a].push(b);
    rim[b].push(a);
  }
  // Out and back in, so that it doesn't shrink.
  for (let time = 0; time < part.smooth * 2; time++) {
    const by = time % 2 ? -0.53 : 0.5;
    const moved = corners.map((corner, i) => {
      if (rim[i].length || near[i].length === 0) return corner;
      return corner.map((l, k) => l + by * (near[i].reduce((sum, j) => sum + corners[j][k], 0) / near[i].length - l));
    });
    corners.splice(0, corners.length, ...moved);
  }
  for (let time = 0; time < 6; time++) {
    const moved = corners.map((corner, i) => {
      if (rim[i].length !== 2 || corner[1] < BOTTOM + 0.01 || toSlot(corner) < SLOT.side + 0.01) return corner;
      const [a, b] = rim[i].map((j) => corners[j]);
      return corner.map((l, k) => mix(l, (a[k] + b[k]) / 2, 0.5));
    });
    corners.splice(0, corners.length, ...moved);
  }
  for (const [i, corner] of corners.entries()) {
    const far = toRing(corner);
    const [x, y, z] = corner;
    const out = hypot(x, z);
    if (!rim[i].length || far > 2.6 || y < (out > RING.out ? -6.3 : 0.05)) continue;
    const core = [(x / out) * RING.out, clamp(y, RING.low, RING.high), (z / out) * RING.out];
    const way = unit(minus(corner, core));
    corners[i] = corner.map((l, k) => l - way[k] * (far + 0.7));
  }
  if (part.name !== "housing") return;
  for (const corner of corners) {
    const far = toGrille(corner);
    if (abs(far) < 0.9) corner[1] -= far * STEEP;
    const out = toSlot(corner);
    if (out < 7.6) corner[1] = mix(slotEdge(out), corner[1], step(6.3, 7.6, out));
  }
}

/** Fewer triangles in the same shape: it joins two corners where that changes the least. */
function simplify({ corners, faces }, most) {
  const spots = corners.map((corner) => [...corner]);
  const left = faces.map((face) => [...face]);
  const around = spots.map(() => new Set());
  for (const [f, face] of left.entries()) for (const i of face) around[i].add(f);
  // For each corner, how far any place is from the planes that it's on, squared.
  const sums = spots.map(() => new Float64Array(10));
  const addPlane = (i, [a, b, c], d, w) => {
    const q = sums[i];
    const terms = [a * a, a * b, a * c, a * d, b * b, b * c, b * d, c * c, c * d, d * d];
    for (let k = 0; k < 10; k++) q[k] += terms[k] * w;
  };
  const faceNormal = (face) => {
    const [p, q, r] = face.map((i) => spots[i]);
    return cross(minus(q, p), minus(r, p));
  };
  for (const face of left) {
    const n = faceNormal(face);
    const area = hypot(...n);
    if (area === 0) continue;
    const way = unit(n);
    for (const i of face) addPlane(i, way, -dot(way, spots[i]), area);
  }
  const rim = new Set();
  const facesOf = new Map();
  for (const [f, face] of left.entries()) {
    for (let i = 0; i < 3; i++) {
      const [a, b] = [face[i], face[(i + 1) % 3]].sort((x, y) => x - y);
      facesOf.set(a * 1e6 + b, [...(facesOf.get(a * 1e6 + b) ?? []), f]);
    }
  }
  for (const [a, b] of rimOf(left)) {
    rim.add(a).add(b);
    const along = minus(spots[b], spots[a]);
    const way = unit(cross(along, faceNormal(left[facesOf.get(min(a, b) * 1e6 + max(a, b))[0]])));
    for (const i of [a, b]) addPlane(i, way, -dot(way, spots[i]), 4 * dot(along, along));
  }
  const costOf = (q, [x, y, z]) =>
    q[0] * x * x + 2 * q[1] * x * y + 2 * q[2] * x * z + 2 * q[3] * x + q[4] * y * y +
    2 * q[5] * y * z + 2 * q[6] * y + q[7] * z * z + 2 * q[8] * z + q[9];
  const best = (a, b) => {
    const q = sums[a].map((l, k) => l + sums[b][k]);
    const middle = spots[a].map((l, k) => (l + spots[b][k]) / 2);
    const tries = [spots[a], spots[b], middle];
    const [r1, r2, r3] = [[q[0], q[1], q[2]], [q[1], q[4], q[5]], [q[2], q[5], q[7]]];
    const whole = dot(r1, cross(r2, r3));
    const size = q[0] + q[4] + q[7];
    if (abs(whole) > 1e-4 * size ** 3) {
      const to = [-q[3], -q[6], -q[8]];
      const swap = (k) => [r1, r2, r3].map((row, i) => row.map((l, n) => (n === k ? to[i] : l)));
      const found = [0, 1, 2].map((k) => {
        const [x, y, z] = swap(k);
        return dot(x, cross(y, z)) / whole;
      });
      if (hypot(...minus(found, middle)) < 2 * hypot(...minus(spots[a], spots[b]))) tries.push(found);
    }
    let [cost, spot] = [Infinity, middle];
    for (const one of tries) {
      const now = costOf(q, one);
      if (now < cost) [cost, spot] = [now, one];
    }
    // Long thin triangles look bad.
    const length = hypot(...minus(spots[a], spots[b]));
    return { cost: max(cost, 0) + 1e-5 * length * length, spot };
  };
  const heap = [];
  const push = (item) => {
    let i = heap.push(item) - 1;
    while (i > 0) {
      const up = (i - 1) >> 1;
      if (heap[up].cost <= heap[i].cost) break;
      [heap[up], heap[i]] = [heap[i], heap[up]];
      i = up;
    }
  };
  const pop = () => {
    const first = heap[0];
    const last = heap.pop();
    if (heap.length) {
      heap[0] = last;
      for (let i = 0; ; ) {
        let low = i;
        for (const j of [2 * i + 1, 2 * i + 2]) if (j < heap.length && heap[j].cost < heap[low].cost) low = j;
        if (low === i) break;
        [heap[low], heap[i]] = [heap[i], heap[low]];
        i = low;
      }
    }
    return first;
  };
  const turn = new Uint32Array(spots.length);
  const offer = (a, b) => push({ a, b, turns: [turn[a], turn[b]], ...best(a, b) });
  for (const key of facesOf.keys()) offer(floor(key / 1e6), key % 1e6);
  let count = left.length;
  const near = (i) => new Set([...around[i]].flatMap((f) => left[f]).filter((j) => j !== i));
  while (count > most && heap.length) {
    const { a, b, turns, spot } = pop();
    if (turn[a] !== turns[0] || turn[b] !== turns[1] || !around[a].size || !around[b].size) continue;
    const shared = [...around[a]].filter((f) => around[b].has(f));
    // It must stay one surface that doesn't fold over.
    const other = near(b);
    if ([...near(a)].filter((i) => other.has(i)).length !== shared.length) continue;
    if (rim.has(a) && rim.has(b) && shared.length === 2) continue;
    const folds = [a, b].some((i) =>
      [...around[i]].some((f) => {
        if (shared.includes(f)) return false;
        const before = faceNormal(left[f]);
        const [p, q, r] = left[f].map((j) => (j === i ? spot : spots[j]));
        const after = cross(minus(q, p), minus(r, p));
        return dot(before, after) < 0.25 * hypot(...before) * hypot(...after);
      }),
    );
    if (folds) continue;
    for (const f of shared) for (const i of left[f]) around[i].delete(f);
    count -= shared.length;
    for (const f of around[b]) {
      left[f] = left[f].map((i) => (i === b ? a : i));
      around[a].add(f);
    }
    around[b].clear();
    spots[a] = spot;
    for (let k = 0; k < 10; k++) sums[a][k] += sums[b][k];
    if (rim.has(b)) rim.add(a);
    turn[a]++;
    turn[b]++;
    for (const i of near(a)) offer(a, i);
  }
  const numbers = new Map();
  const kept = [...new Set(around.flatMap((set) => [...set]))].map((f) => left[f]);
  for (const i of kept.flat()) if (!numbers.has(i)) numbers.set(i, numbers.size);
  return { corners: [...numbers.keys()].map((i) => spots[i]), faces: kept.map((face) => face.map((i) => numbers.get(i))) };
}

/** Finds the closest place on triangles, to take the scan's color from there. */
function finder(triangles) {
  const CELL = 0.9;
  const low = [0, 1, 2].map((k) => triangles.reduce((least, t) => min(least, t[0][k], t[1][k], t[2][k]), Infinity) - 1);
  const high = [0, 1, 2].map((k) => triangles.reduce((most, t) => max(most, t[0][k], t[1][k], t[2][k]), -Infinity) + 1);
  const size = low.map((l, k) => ceil((high[k] - l) / CELL));
  const cells = new Map();
  for (const [t, triangle] of triangles.entries()) {
    const from = [0, 1, 2].map((k) => floor((min(...triangle.map((c) => c[k])) - low[k]) / CELL));
    const to = [0, 1, 2].map((k) => floor((max(...triangle.map((c) => c[k])) - low[k]) / CELL));
    for (let x = from[0]; x <= to[0]; x++) {
      for (let y = from[1]; y <= to[1]; y++) {
        for (let z = from[2]; z <= to[2]; z++) {
          const key = (z * size[1] + y) * size[0] + x;
          const cell = cells.get(key);
          if (cell) cell.push(t);
          else cells.set(key, [t]);
        }
      }
    }
  }
  const all = new Float64Array(triangles.flat(2));
  const found = { far: 0, b: 0, c: 0 };
  // How far a place is from a triangle, squared, and where on the triangle that is.
  const measure = (t, x, y, z) => {
    const o = t * 15;
    const ax = all[o];
    const ay = all[o + 1];
    const az = all[o + 2];
    const ux = all[o + 5] - ax;
    const uy = all[o + 6] - ay;
    const uz = all[o + 7] - az;
    const vx = all[o + 10] - ax;
    const vy = all[o + 11] - ay;
    const vz = all[o + 12] - az;
    const px = x - ax;
    const py = y - ay;
    const pz = z - az;
    const uu = ux * ux + uy * uy + uz * uz;
    const uv = ux * vx + uy * vy + uz * vz;
    const vv = vx * vx + vy * vy + vz * vz;
    const pu = px * ux + py * uy + pz * uz;
    const pv = px * vx + py * vy + pz * vz;
    const whole = uu * vv - uv * uv || 1e-12;
    let b = (pu * vv - pv * uv) / whole;
    let c = (pv * uu - pu * uv) / whole;
    if (b < 0 || c < 0 || b + c > 1) {
      let least = Infinity;
      const edge = (b0, c0, b1, c1) => {
        const [ex, ey, ez] = [(b1 - b0) * ux + (c1 - c0) * vx, (b1 - b0) * uy + (c1 - c0) * vy, (b1 - b0) * uz + (c1 - c0) * vz];
        const [qx, qy, qz] = [px - b0 * ux - c0 * vx, py - b0 * uy - c0 * vy, pz - b0 * uz - c0 * vz];
        const s = clamp((qx * ex + qy * ey + qz * ez) / (ex * ex + ey * ey + ez * ez || 1e-12), 0, 1);
        const far = (qx - s * ex) ** 2 + (qy - s * ey) ** 2 + (qz - s * ez) ** 2;
        if (far < least) [least, b, c] = [far, b0 + s * (b1 - b0), c0 + s * (c1 - c0)];
      };
      edge(0, 0, 1, 0);
      edge(1, 0, 0, 1);
      edge(0, 1, 0, 0);
    }
    found.far = (px - b * ux - c * vx) ** 2 + (py - b * uy - c * vy) ** 2 + (pz - b * uz - c * vz) ** 2;
    found.b = b;
    found.c = c;
  };
  /** Where the closest place is on the scan's picture, and the place itself. */
  const from = [0, 0, 0];
  const to = [0, 0, 0];
  return (p) => {
    let least = Infinity;
    let which = 0;
    let b = 0;
    let c = 0;
    for (let reach = 0.16; reach < 40; reach *= 2.5) {
      for (let k = 0; k < 3; k++) {
        const at = clamp((p[k] - low[k]) / CELL, 0, size[k] - 0.01);
        from[k] = max(floor(at - reach / CELL), 0);
        to[k] = min(floor(at + reach / CELL), size[k] - 1);
      }
      for (let k = from[2]; k <= to[2]; k++) {
        for (let j = from[1]; j <= to[1]; j++) {
          for (let i = from[0]; i <= to[0]; i++) {
            const cell = cells.get((k * size[1] + j) * size[0] + i);
            if (cell === undefined) continue;
            for (let n = 0; n < cell.length; n++) {
              measure(cell[n], p[0], p[1], p[2]);
              if (found.far >= least) continue;
              least = found.far;
              which = cell[n];
              b = found.b;
              c = found.c;
            }
          }
        }
      }
      if (least <= reach * reach) break;
    }
    const o = which * 15;
    const spot = [0, 0, 0, 0, 0];
    for (let k = 0; k < 5; k++) spot[k] = all[o + k] + b * (all[o + 5 + k] - all[o + k]) + c * (all[o + 10 + k] - all[o + k]);
    return spot;
  };
}

for (const part of parts) {
  part.find = finder(part.triangles);
  Object.assign(part, weld(part.triangles));
  const before = part.faces.length;
  clean(part);
  const normals = normalsOf(part);
  const near = neighborsOf(part);
  const soft = normals.map((n, i) => unit(near[i].reduce((sum, j) => sum.map((l, k) => l + normals[j][k] * 0.6), n)));
  const closest = new Map();
  const cell = (corner) => corner.map((l) => floor(l / 1.2));
  for (const [i, corner] of part.corners.entries()) {
    const key = cell(corner).join();
    closest.set(key, [...(closest.get(key) ?? []), i]);
  }
  part.small = simplify(part, part.most);
  const own = normalsOf(part.small);
  part.small.normals = part.small.corners.map((corner, i) => {
    if (isGrille(part, corner)) return [0, 1 / STEEP, -GRILLE.steep / STEEP];
    const [x, y, z] = cell(corner);
    let [least, n] = [Infinity, own[i]];
    for (let d = 0; d < 27; d++) {
      for (const j of closest.get([x + (d % 3) - 1, y + (floor(d / 3) % 3) - 1, z + floor(d / 9) - 1].join()) ?? []) {
        const away = minus(part.corners[j], corner);
        const far = dot(away, away);
        if (far < least && dot(soft[j], own[i]) > 0.3) [least, n] = [far, soft[j]];
      }
    }
    return n;
  });
  say(`${part.name}: ${before} triangles, now ${part.small.faces.length}`);
}

// The ring. The scan has its sides, its top and its inside down to the floor, all a bit lumpy.

/** Around its cross-section: from the middle of the bottom over the outside and the top. */
const LINE = RING.high - RING.low;
const BEND = PI * RING.round;
const AROUND = 2 * LINE + 2 * BEND;
/** Where a place on the ring's surface is from `RING.out`, and which way is out of it. */
const onRing = (s) => {
  s = ((s % AROUND) + AROUND) % AROUND;
  const turn = (a, y) => ({ core: y, out: sin(a), up: -cos(a) });
  if (s < BEND / 2) return turn(s / RING.round, RING.low);
  s -= BEND / 2;
  if (s < LINE) return { core: RING.low + s, out: 1, up: 0 };
  s -= LINE;
  if (s < BEND) return turn(PI / 2 + s / RING.round, RING.high);
  s -= BEND;
  if (s < LINE) return { core: RING.high - s, out: -1, up: 0 };
  return turn((3 * PI) / 2 + (s - LINE) / RING.round, RING.low);
};
/** A map of it: across is the direction from the front, and down is around it. */
const WIDE = 1440;
const TALL = 180;
const ringMap = { far: new Float32Array(WIDE * TALL), color: new Float32Array(WIDE * TALL * 3), sure: new Float32Array(WIDE * TALL) };
{
  const near = Array.from({ length: WIDE }, () => []);
  for (const corners of scanned) {
    const center = centerOf(corners);
    if (abs(toRing(center)) > 2.5) continue;
    const ways = corners.map(([x, , z]) => ((atan2(x, z) / (2 * PI) + 1) % 1) * WIDE);
    if (max(...ways) - min(...ways) > WIDE / 2) continue;
    for (let i = floor(min(...ways)); i <= min(ceil(max(...ways)), WIDE - 1); i++) near[i].push(corners);
  }
  for (let i = 0; i < WIDE; i++) {
    const degrees = ((i + 0.5) / WIDE) * 360;
    // Not where a clamp or the housing is.
    const front = min(degrees, 360 - degrees);
    if (front < 29 || CLAMPS.some((angle) => abs(degrees - angle) < 14)) continue;
    const [s, c] = [sin((degrees * PI) / 180), cos((degrees * PI) / 180)];
    // The scan, cut where the ring is cut in this direction.
    const lines = [];
    for (const corners of near[i]) {
      const ends = [];
      const sides = corners.map(([x, , z]) => x * c - z * s);
      for (let k = 0; k < 3; k++) {
        const next = (k + 1) % 3;
        if (sides[k] < 0 === sides[next] < 0) continue;
        const t = sides[k] / (sides[k] - sides[next]);
        const [x, y, z, u, v] = corners[k].map((l, n) => mix(l, corners[next][n], t));
        ends.push([x * s + z * c - RING.out, y, u, v]);
      }
      if (ends.length === 2) lines.push(ends);
    }
    for (let j = 0; j < TALL; j++) {
      const { core, out, up } = onRing(((j + 0.5) / TALL) * AROUND);
      if (up < -0.5 || (out < 0 && core + up * RING.round < 1)) continue;
      let [far, place] = [-1, null];
      for (const [a, b] of lines) {
        const [ex, ey] = [b[0] - a[0], b[1] - a[1]];
        const whole = out * ey - up * ex;
        if (abs(whole) < 1e-9) continue;
        const [x, y] = [a[0], a[1] - core];
        const t = (x * ey - y * ex) / whole;
        const k = (x * up - y * out) / whole;
        if (k < 0 || k > 1 || t < far || t > 7) continue;
        [far, place] = [t, [mix(a[2], b[2], k), mix(a[3], b[3], k)]];
      }
      if (abs(far - RING.round) > 1.3) continue;
      const color = colorAt(...place, 2);
      if (brightness(color) < 0.5) continue;
      const at = j * WIDE + i;
      ringMap.far[at] = far - RING.round;
      ringMap.color.set(color, at * 3);
      ringMap.sure[at] = 1;
    }
  }
}
/** The average of what's around each place on the map, weighed by how sure it is. */
const blur = (values, sure, across, down) => {
  const pass = (from, every, count, rows, rowEvery, radius) => {
    // A few plain averages in a row are soft enough.
    for (let time = 0; time < 3; time++) {
      const to = new Float32Array(from.length);
      for (let r = 0; r < rows; r++) {
        let sum = 0;
        const at = (i) => from[r * rowEvery + (((i % count) + count) % count) * every];
        for (let i = -radius; i <= radius; i++) sum += at(i);
        for (let i = 0; i < count; i++) {
          to[r * rowEvery + i * every] = sum / (2 * radius + 1);
          sum += at(i + radius + 1) - at(i - radius);
        }
      }
      from = to;
    }
    return from;
  };
  const both = (from) => pass(pass(from, 1, WIDE, TALL, WIDE, across), WIDE, TALL, WIDE, 1, down);
  const [top, all] = [both(values.map((l, i) => l * sure[i])), both(sure)];
  return { value: top.map((l, i) => l / max(all[i], 1e-6)), all };
};
/** How much further out its surface is than a plain one, in millimeters. */
const bulge = (() => {
  const row = (j) => {
    const all = [];
    for (let i = 0; i < WIDE; i++) if (ringMap.sure[j * WIDE + i]) all.push(ringMap.far[j * WIDE + i]);
    return all.sort((a, b) => a - b)[all.length >> 1] ?? null;
  };
  // What's the same all around it, and then what's different from place to place.
  const plain = Array.from({ length: TALL }, (_, j) => row(j));
  const shape = plain.map((_, j) => {
    let [sum, weight] = [0, 0.8];
    for (let d = -6; d <= 6; d++) {
      const l = plain[(j + d + TALL) % TALL];
      if (l !== null) [sum, weight] = [sum + l * exp(-d * d / 12), weight + exp(-d * d / 12)];
    }
    return sum / weight;
  });
  const rest = ringMap.far.map((l, i) => l - shape[floor(i / WIDE)]);
  const sure = ringMap.sure.map((l, i) => (l && abs(rest[i]) < 0.8 ? 1 : 0));
  const near = blur(rest, sure, 5, 3);
  // Next to the clamps it goes on like it is around there.
  const wide = blur(rest, sure, 22, 8);
  return rest.map((_, i) => {
    const l = mix(wide.value[i], near.value[i], step(0.35, 0.9, near.all[i]));
    return shape[floor(i / WIDE)] + 1.15 * l * step(0, 0.1, wide.all[i]);
  });
})();
/**
 * Its color where the room's light got to it. That's a bit brighter than in the scan, because
 * the app puts shade on it again.
 */
const PALE = (() => {
  const { color, sure } = ringMap;
  const all = [];
  for (const [i, l] of sure.entries()) if (l) all.push([0, 1, 2].map((k) => color[i * 3 + k]));
  all.sort((a, b) => brightness(b) - brightness(a));
  all.length = ceil(all.length * 0.3);
  return [0, 1, 2].map((k) => (1.13 * all.reduce((sum, one) => sum + one[k], 0)) / all.length);
})();
say("the ring's color is", PALE.map((l) => round(l * 255)).join());
/** The color of each place on it, without the light of the room that it was scanned in. */
const ringColor = (() => {
  const { color, sure } = ringMap;
  const whole = new Float32Array(WIDE * TALL * 3);
  for (let k = 0; k < 3; k++) {
    const one = sure.map((_, i) => color[i * 3 + k]);
    const room = blur(one, sure, 26, 9);
    const soft = blur(one, sure, 1, 1);
    const fair = blur(one, sure, 6, 4);
    for (let i = 0; i < one.length; i++) {
      // Where the scan has nothing, it's like at the same height on the other side.
      const mirror = (TALL - 1 - floor(i / WIDE)) * WIDE + (i % WIDE);
      const at = soft.all[i] < 0.5 && soft.all[mirror] > soft.all[i] ? mirror : i;
      const fine = sure[at] ? mix(soft.value[at], one[at], 0.5) : soft.value[at];
      const own = mix(fair.value[at], fine, step(0.5, 0.98, soft.all[at]));
      const ratio = room.all[at] < 0.02 || fair.all[at] < 0.02 ? 1 : own / room.value[at];
      whole[i * 3 + k] = PALE[k] * clamp(1 + 1.6 * (ratio - 1) * step(0.02, 0.2, fair.all[at]), 0.7, 1.25);
    }
  }
  return whole;
})();
/** Takes a value from a map of the ring, between its places. */
const onMap = (map, degrees, s, every = 1, k = 0) => {
  const x = (((degrees / 360) % 1) + 1) % 1 * WIDE - 0.5;
  const y = ((((s / AROUND) % 1) + 1) % 1) * TALL - 0.5;
  const [i, j] = [floor(x), floor(y)];
  const at = (a, b) => map[(((b + TALL) % TALL) * WIDE + ((a + WIDE) % WIDE)) * every + k];
  return mix(mix(at(i, j), at(i + 1, j), x - i), mix(at(i, j + 1), at(i + 1, j + 1), x - i), y - j);
};
const ringSpot = (degrees, s) => {
  const { core, out, up } = onRing(s);
  const far = RING.round + onMap(bulge, degrees, s);
  const [way, y] = [RING.out + out * far, core + up * far];
  return [way * sin((degrees * PI) / 180), y, way * cos((degrees * PI) / 180)];
};

// The surfaces that are made here. Each is a rectangle with a formula for where its places are.

const made = [];
/** What it is, how wide and tall, how many triangles to each side, and the formulas. */
const add = (kind, wide, tall, columns, rows, at, more = {}) =>
  made.push({ kind, wide, tall, columns, rows, at, ...more });
for (const [from, to] of [[21, 81.5], [98.5, 171.5], [188.5, 261.5], [278.5, 339]]) {
  const wide = ((to - from) * PI * RING.out) / 180;
  const spot = (u, v) => ringSpot(from + (u / wide) * (to - from), v);
  const at = (u, v) => {
    const [a, b] = [minus(spot(u + 0.8, v), spot(u - 0.8, v)), minus(spot(u, v + 0.6), spot(u, v - 0.6))];
    return { p: spot(u, v), n: unit(cross(a, b)) };
  };
  add("ring", wide, AROUND, round(wide / 2.5), 18, at, { degrees: (u) => from + (u / wide) * (to - from), scale: 0.4 });
}
/** Flat stone behind what's missing in the scan, such as under the floor. */
const slab = (from, across, up, n, angle) => {
  const [wide, tall] = [hypot(...across), hypot(...up)];
  const at = (u, v) => ({ p: from.map((l, k) => l + (across[k] * u) / wide + (up[k] * v) / tall), n });
  add("slab", wide, tall, ceil(wide / 5), ceil(tall / 3), at, { scale: 0.35, angle });
};
for (const side of [-1, 1]) {
  slab([side * 26.5, BOTTOM, 52.5], [side * -2.9, 0, 15], [0, BOTTOM * -1 + 0.1, 0], [side, 0, 0]);
  slab([side * 24.6, -8.6, 62], [0, 0, 9], [0, 21, 0], [side, 0, 0]);
}
slab([-26.5, BOTTOM, 52.5], [53, 0, 0], [0, BOTTOM * -1 + 0.1, 0], [0, 0, -1]);
for (const angle of CLAMPS) {
  const turned = (from, across, up, n) => {
    const way = (l) => fromClamp(angle, l);
    slab(way(from), way(across), up, way(n), angle);
  };
  for (const side of [-1, 1]) {
    turned([side * 11.3, -6.4, 59], [0, 0, 11.7], [0, 17, 0], [side, 0, 0]);
    turned([side * 7.7, BOTTOM, 59.6], [0, 0, 13.3], [0, BOTTOM * -1 - 6.2, 0], [side, 0, 0]);
  }
  turned([-11.3, -6.4, 58.8], [22.6, 0, 0], [0, 6.5, 0], [0, 0, -1]);
  turned([-7.7, BOTTOM, 59.6], [15.4, 0, 0], [0, BOTTOM * -1 - 6, 0], [0, 0, -1]);
}

// The slot's walls. They start a bit wider and lower than the scan's stone ends, so that there's
// no gap between them.
const CORNER = (SLOT.side * 2) / sqrt(3);
const DEPTH = SLOT.high - SLOT.bottom;
for (let i = 0; i < 6; i++) {
  const [from, to] = [i - 0.5, i + 0.5].map((turn) => [sin((turn * PI) / 3), cos((turn * PI) / 3)]);
  const n = [-sin((i * PI) / 3), 0, -cos((i * PI) / 3)];
  const at = (u, v) => {
    const out = CORNER * (v === 0 ? 1.04 : 1);
    const [right, front] = [0, 1].map((k) => mix(from[k], to[k], u / CORNER) * out);
    return { p: [SLOT.x + right, SLOT.high - 0.05 - v, SLOT.z + front], n };
  };
  add("slot", CORNER, DEPTH, 1, 50, at, { scale: 0.5 });
}
// Its bottom. The corners are behind the walls, where nobody can see them.
const bottomAt = (u, v) => ({ p: [SLOT.x + u - CORNER, SLOT.bottom, SLOT.z + v - CORNER], n: [0, 1, 0] });
add("slot", 2 * CORNER, 2 * CORNER, 1, 1, bottomAt, { scale: 0.5 });

// Pieces of the scan's surface that are about flat, for the texture.

/** Each piece has its triangles, and where each corner is on it. */
function flatten({ corners, faces, normals }, scale) {
  const ways = faces.map((face) => {
    const [p, q, r] = face.map((i) => corners[i]);
    return cross(minus(q, p), minus(r, p));
  });
  const areas = ways.map((way) => hypot(...way));
  const sides = new Map();
  for (const [f, face] of faces.entries()) {
    for (let i = 0; i < 3; i++) {
      const [a, b] = [face[i], face[(i + 1) % 3]];
      const key = min(a, b) * 1e6 + max(a, b);
      sides.set(key, [...(sides.get(key) ?? []), f]);
    }
  }
  const near = faces.map(() => []);
  for (const pair of sides.values()) {
    if (pair.length === 2) near[pair[0]].push(pair[1]), near[pair[1]].push(pair[0]);
  }
  const taken = new Int32Array(faces.length).fill(-1);
  const order = faces.map((_, f) => f).sort((a, b) => areas[b] - areas[a]);
  const pieces = [];
  for (const limit of [0.72, 0.4]) {
    for (const seed of order) {
      if (taken[seed] >= 0) continue;
      const own = pieces.length;
      const sum = [...ways[seed]];
      const all = [seed];
      taken[seed] = own;
      const queue = [seed];
      while (queue.length) {
        for (const f of near[queue.shift()]) {
          if (taken[f] >= 0 || areas[f] === 0) continue;
          if (dot(ways[f], unit(sum)) < limit * areas[f]) continue;
          taken[f] = own;
          for (let k = 0; k < 3; k++) sum[k] += ways[f][k];
          all.push(f);
          queue.push(f);
        }
      }
      // Small ones wait for the second time, when more may join them.
      if (limit > 0.5 && all.length < 14) for (const f of all) taken[f] = -1;
      else pieces.push({ all, way: unit(sum) });
      if (limit > 0.5 && all.length < 14) pieces.length = own;
    }
  }
  return pieces.map(({ all, way }) => {
    const side = unit(cross(abs(way[1]) > 0.8 ? [0, 0, -1] : [0, 1, 0], way));
    const up = cross(way, side);
    const numbers = new Map();
    for (const i of all.flatMap((f) => faces[f])) if (!numbers.has(i)) numbers.set(i, numbers.size);
    const own = [...numbers.keys()];
    const flat = own.map((i) => [dot(corners[i], side), -dot(corners[i], up)]);
    const low = [0, 1].map((k) => min(...flat.map((one) => one[k])));
    return {
      spots: own.map((i) => corners[i]),
      normals: own.map((i) => normals[i]),
      flat: flat.map((one) => one.map((l, k) => l - low[k])),
      faces: all.map((f) => faces[f].map((i) => numbers.get(i))),
      wide: max(...flat.map((one) => one[0])) - low[0],
      tall: max(...flat.map((one) => one[1])) - low[1],
      scale,
    };
  });
}
const pieces = [];
for (const part of parts) for (const piece of flatten(part.small, part.angle === undefined ? 1 : 0.7)) pieces.push({ ...piece, part, kind: "scan" });
for (const one of made) {
  const { wide, tall, columns, rows, at } = one;
  const flat = Array.from({ length: (columns + 1) * (rows + 1) }, (_, i) => [
    ((i % (columns + 1)) / columns) * wide,
    (floor(i / (columns + 1)) / rows) * tall,
  ]);
  const seen = flat.map(([u, v]) => at(u, v));
  const faces = [];
  for (let j = 0; j < rows; j++) {
    for (let i = 0; i < columns; i++) {
      const [a, c] = [j * (columns + 1) + i, (j + 1) * (columns + 1) + i];
      faces.push([a, a + 1, c + 1], [a, c + 1, c]);
    }
  }
  pieces.push({ ...one, flat, faces, spots: seen.map(({ p }) => p), normals: seen.map(({ n }) => n) });
}

/** Free pixels around each piece. */
const PAD = 3;
/** Puts every piece somewhere on the texture, at this many pixels in a millimeter. */
function pack(fine) {
  for (const piece of pieces) {
    const size = [piece.wide, piece.tall].map((l) => ceil(l * fine * piece.scale) + 2 * PAD);
    piece.lies = size[1] > size[0];
    [piece.across, piece.down] = piece.lies ? size.reverse() : size;
  }
  // Each goes as far up as it can. This is how far down the texture is taken, in each column.
  const taken = new Int32Array(SIZE);
  for (const piece of [...pieces].sort((a, b) => b.down - a.down || b.across - a.across)) {
    let [best, at] = [Infinity, 0];
    for (let x = 0; x + piece.across <= SIZE; x += 4) {
      let low = 0;
      for (let i = 0; i < piece.across && low < best; i++) low = max(low, taken[x + i]);
      if (low < best) [best, at] = [low, x];
    }
    if (best + piece.down > SIZE) return false;
    [piece.x, piece.y] = [at, best];
    taken.fill(best + piece.down, at, at + piece.across);
  }
  return true;
}
let fine = (SIZE / 2048) * 18;
while (!pack(fine)) {
  fine *= 0.97;
  if (fine < 1) throw new Error("The textures don't fit.");
}
say(`${pieces.length} pieces at ${fine.toFixed(1)} pixels per millimeter`);
const toTexture = (piece, [u, v]) => {
  const [x, y] = [u, v].map((l) => l * fine * piece.scale + PAD);
  return [piece.x + (piece.lies ? y : x), piece.y + (piece.lies ? x : y)];
};

// The light of the ring on everything around it.

/** How far something is from a box with its middle at zero, and less than zero inside. */
const toBox = (x, y, z, [a, b, c]) => max(abs(x) - a, abs(y) - b, abs(z) - c);
const WAYS = CLAMPS.map((angle) => [sin((angle * PI) / 180), cos((angle * PI) / 180)]);
/** How far something is from the stones, which are in the way of light. */
const toStones = (x, y, z) => {
  let far = min(toBox(x, y - 3, z - 59.5, [25.5, 11, 6.5]), toBox(x, y + 1, z - 89, [22, 14, 27]));
  for (const [s, c] of WAYS) {
    const [along, out] = [x * c - z * s, x * s + z * c];
    far = min(far, toBox(along, y - 4.5, out - 65.3, [11.4, 11, 6.4]), toBox(along, y + 11.5, out - 66.5, [7.6, 5.4, 6.6]));
  }
  return far;
};
const RAYS = Array.from({ length: 96 }, (_, i) => {
  const [a, r] = [i * PI * (3 - sqrt(5)), sqrt((i + 0.5) / 96)];
  return [cos(a) * r, sin(a) * r, sqrt(1 - r * r)];
});
/** How much of the ring's light gets to a place on the stones. */
const lightAt = (p, n) => {
  const side = unit(cross(abs(n[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0], n));
  const up = cross(n, side);
  let light = 0;
  for (const [a, b, c] of RAYS) {
    const way = [0, 1, 2].map((k) => side[k] * a + up[k] * b + n[k] * c);
    for (let far = 1.3, time = 0; time < 24 && far < 60; time++) {
      const at = p.map((l, k) => l + way[k] * far);
      const [ring, stones] = [toRing(at), toStones(...at)];
      if (ring < 0.25 && ring < stones) {
        light += exp(-far / 12);
        break;
      }
      if (stones < 0.05 && far > 3) break;
      far += max(min(ring, max(stones, 0.6)), 0.35);
    }
  }
  return light / RAYS.length;
};
for (const piece of pieces) {
  piece.light = piece.kind === "ring" ? null : piece.spots.map((p, i) => lightAt(p, piece.normals[i]));
}
say("lit");

// The textures.

/**
 * The signs that are cut into the clamps, which the ring's light comes through. These are their
 * outlines in the scan, by the clamp's direction: how far along the ring, and how high.
 */
const SIGNS = {
  90: [
    [[-3.1, 9.2], [-2, 8.9], [-1, 8.4], [-1.2, 7.2], [-1.5, 6.5], [-2.6, 5.5], [-3.9, 4.2], [-4.4, 4.4], [-4.2, 5.2], [-3.1, 6.5], [-3, 7.8]],
    [[0.5, 7.3], [1.4, 7.4], [3.5, 6.8], [4, 5.8], [3.9, 5.3], [2.8, 5.6], [1.7, 5.8], [1.2, 5.4], [0.6, 4.3], [0, 3.5], [0.1, 2.8], [0.8, 2], [1.4, 1.6], [2.8, 2], [4.2, 2.4], [4.3, 1.8], [2.8, 0.9], [1.4, 0.2], [0, 0.1], [-1.5, 0.3], [-2, 1], [-2.5, 2.6], [-2.6, 3.6], [-2, 4.4], [-1.1, 5.2], [-0.3, 6.2]],
    [[3.4, 0.1], [3.8, 0], [3.7, -0.6], [3, -1.4], [2.3, -2.6], [1.6, -3.1], [1.2, -3], [1.5, -2], [2.2, -0.8]],
  ],
  180: [
    [[-3.2, 4.9], [-2.7, 4.8], [-2.4, 3.4], [-2, 2], [-2.2, 1.7], [-2.9, 1.5], [-3.5, 1.8], [-3.6, 2.8], [-3.6, 4]],
    [[2.5, 9], [2.9, 8.7], [3.3, 7.6], [3.6, 6.2], [3.7, 4.2], [3.6, 2.4], [3.5, 1.5], [2.4, 1.3], [1.2, 1.4], [1.4, 2.4], [2, 3.6], [2.3, 4.8], [2.4, 7]],
    [[-5.4, 2.4], [-4.7, 2], [-4, 1], [-3.2, 0.9], [-0.6, 0.5], [-0.3, -1.8], [-0.7, -2], [-2, -1.4], [-3.9, -0.5], [-4.7, 0.7]],
    [[1.1, 0.6], [2.6, 0.6], [3, -0.2], [3, -1], [2.6, -1.6], [1.3, -1.6], [0.7, -1], [0.7, -0.1]],
  ],
  270: [
    [[-1.5, 9], [-1.2, 8.4], [-1, 7.2], [-0.4, 6], [-0.5, 5], [-1.2, 3.8], [-3, 1.4], [-3.4, 1.5], [-3.2, 1], [-3.4, -1], [-3.7, -1.6], [-4, -1.4], [-4.2, 0.6], [-4.1, 1.8], [-4.3, 3], [-4.3, 4.2], [-4, 5.2], [-2.8, 7], [-2, 8.4]],
    [[3.3, 8.7], [3.8, 8.5], [4.2, 7.6], [4.4, 6.2], [4.3, 4.6], [4, 4], [2.4, 3.1], [1, 2.6], [0, 2.5], [-0.9, 2.7], [-1, 2.9], [-0.4, 3.6], [0.2, 4.6], [1.6, 4.8], [2.6, 5.8], [3.1, 6.8], [3.2, 8]],
    [[-1.1, 1.6], [-0.8, 1.8], [0.4, 1.8], [1.1, 1.2], [1.4, -0.2], [1.8, -1.8], [1.4, -1.9], [0.6, -0.8], [-0.4, 0.4], [-1, 1.2]],
  ],
};
/** Whether a place is in one of the outlines, or how close to the edge. */
const inSign = (outlines, x, y) => {
  let best = 0;
  for (const outline of outlines) {
    let [inside, far] = [false, Infinity];
    for (let i = 0; i < outline.length; i++) {
      const [ax, ay] = outline[i];
      const [bx, by] = outline[(i + 1) % outline.length];
      if (ay > y !== by > y && x < ax + ((y - ay) / (by - ay)) * (bx - ax)) inside = !inside;
      const t = clamp(((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2), 0, 1);
      far = min(far, hypot(x - mix(ax, bx, t), y - mix(ay, by, t)));
    }
    best = max(best, step(-0.16, 0.12, inside ? far : -far));
  }
  return best;
};
/** The stones' color on the housing's walls in the scan. */
const STONE = [0.22, 0.217, 0.216];
/** Stone for where the scan has none, or where it's blurry. */
const stoneAt = ([x, y, z]) => {
  const big = noise(x * 0.3, y * 0.3, z * 0.3 + 50);
  const spots = noise(x * 0.9 + big, y * 0.9, z * 0.9);
  const grain = noise(x * 2.6, y * 2.6 + big, z * 2.6) + 0.6 * noise(x * 5.5, y * 5.5, z * 5.5);
  // Worn spots are lighter.
  const tone = 1 + 0.25 * big + 0.2 * spots + 0.15 * grain + 0.35 * step(0.25, 0.7, spots + 0.3 * grain);
  return STONE.map((l) => l * max(tone, 0.45));
};
/** The inner walls are three stones. This is how dark it is between them, by how far along it is. */
const groove = (angle, along) => {
  const places = angle === undefined ? [-12.1, 11.2] : [-7.6, 7.4];
  return 1 - 0.62 * max(...places.map((at) => exp(-(((along - at) / 0.85) ** 2))));
};

/** How much stronger the scan's small details get. */
const CRISP = 0.45;
/** The grille's metal, and what's in its holes. */
const METAL = [0.172, 0.158, 0.126];
const HOLE = [0.03, 0.026, 0.018];
/** The grille at a place on it. The scan has it too blurry, but knows where the bars' shadows are. */
const grilleAt = (p, seen) => {
  const [right, down] = toHole(p);
  const far = hypot(right, down) - GRILLE.hole;
  const shade = clamp(seen / 0.15, 0.55, 1);
  // The light comes from behind, so it catches the front edge of each hole.
  const edge = exp(-(((far - 0.07) / 0.08) ** 2)) * (down / GRILLE.hole);
  const tone = shade * (1 + 0.5 * edge + 0.06 * noise(p[0] * 4, p[1] * 4, p[2] * 4));
  return METAL.map((l, k) => mix(HOLE[k], l * tone, step(-0.05, 0.05, far)));
};

const PAINT = {
  /** The color at a place, and how much of the ring's light it shows. */
  scan({ part }, p, n, light) {
    const [x, y, z, u, v] = part.find(p);
    let color = colorAt(u, v);
    // Small details would fade when the texture is shown smaller than it is.
    const around = colorAt(u, v, 4);
    color = color.map((l, k) => max(l + CRISP * (l - around[k]), l * 0.4));
    const grille = part.name === "housing" ? step(0.32, 0.12, toGrille(p)) : 0;
    if (grille > 0) {
      const metal = grilleAt(p, brightness(colorAt(u, v, 5)));
      color = color.map((l, k) => mix(l, metal[k], grille));
    }
    let glow = clamp(light * 1.15, 0, 0.85);
    // The inner sides are blurry in the scan, because there was no way to see them well.
    const inside = part.angle === undefined
      ? step(55.5, 53.8, z) * step(-0.3, -0.8, n[2]) * step(12.5, 10, y)
      : step(60.5, 59.4, toClamp(part.angle, p)[2]) * step(13, 10, y);
    if (inside > 0) {
      const [along] = part.angle === undefined ? [x] : toClamp(part.angle, p);
      const seen = clamp(brightness(colorAt(u, v, 4)) / 0.23, 0.6, 1.5);
      const stone = stoneAt(p).map((l) => l * groove(part.angle, along) * mix(1, seen, 0.35));
      color = color.map((l, k) => mix(l, stone[k], inside));
    }
    if (part.angle !== undefined) {
      const [along, , out] = toClamp(part.angle, p);
      if (out > 68) glow = max(glow, inSign(SIGNS[part.angle], along, y));
    }
    return [color, glow];
  },
  slab({ angle }, p, n, light) {
    const [[along], [, , way]] = [p, n].map((l) => (angle === undefined ? l : toClamp(angle, l)));
    const dark = mix(0.5, 1, step(BOTTOM - 2, 0, p[1])) * (way < -0.5 ? groove(angle, along) : 1);
    return [stoneAt(p).map((l) => l * dark), clamp(light * 1.1, 0, 0.8)];
  },
  slot(_, p, n) {
    const deep = SLOT.high - p[1];
    const wall = [0.058, 0.064, 0.074].map((l) => l * mix(1, 0.18, step(0, 7, deep)));
    const pale = n[1] > 0.5 ? step(2.7, 1.7, hypot(p[0] - SLOT.x, p[2] - SLOT.z)) : 0;
    return [wall.map((l, k) => mix(l, [0.3, 0.255, 0.17][k], pale)), 0];
  },
  ring({ degrees }, p, n, light, u, v) {
    const way = degrees(u);
    const color = [0, 1, 2].map((k) => onMap(ringColor, way, v, 3, k));
    const closest = min(...[...CLAMPS, 24, 336].map((angle) => abs(way - angle) - (angle % 90 ? 0 : 10.7)));
    // The lamps are at the ends of each part, and below. Where it's thick, less gets out.
    const ends = exp(-max(closest, 0) / 14);
    const tone = brightness(color) / brightness(PALE) - 1;
    // Something that touches it keeps a bit of light from it.
    const shade = mix(0.84, 1, step(-0.5, 2.6, closest));
    const glow = 0.58 + 0.14 * ends + 0.1 * step(8, -6, p[1]) + 1.2 * tone;
    // Light goes into it and comes out everywhere, so its top isn't much brighter than its sides.
    const even = mix(1.03, 0.88, step(0.2, 1, n[1]));
    return [color.map((l) => l * shade * even), clamp(glow - 0.08, 0.35, 0.95)];
  },
};
const colors = new Float32Array(SIZE * SIZE * 3);
const glows = new Float32Array(SIZE * SIZE);
const filled = new Uint8Array(SIZE * SIZE);
for (const piece of pieces) {
  const spots = piece.flat.map((one) => toTexture(piece, one));
  // Twice: first what's on a triangle, and then the pixels right next to it.
  for (const over of [0, 0.75]) {
    for (const face of piece.faces) {
      const [a, b, c] = face.map((i) => spots[i]);
      const area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
      if (abs(area) < 1e-9) continue;
      const longest = max(hypot(b[0] - a[0], b[1] - a[1]), hypot(c[0] - a[0], c[1] - a[1]), hypot(c[0] - b[0], c[1] - b[1]));
      const slack = (over * longest) / abs(area);
      const ends = face.map((i) => [...piece.flat[i], piece.light?.[i] ?? 0, ...piece.spots[i], ...piece.normals[i]]);
      const mine = ends[0].slice();
      for (let y = floor(min(a[1], b[1], c[1]) - over); y <= ceil(max(a[1], b[1], c[1]) + over); y++) {
        for (let x = floor(min(a[0], b[0], c[0]) - over); x <= ceil(max(a[0], b[0], c[0]) + over); x++) {
          if (x < 0 || y < 0 || x >= SIZE || y >= SIZE || filled[y * SIZE + x]) continue;
          const [px, py] = [x + 0.5 - a[0], y + 0.5 - a[1]];
          const toB = (px * (c[1] - a[1]) - (c[0] - a[0]) * py) / area;
          const toC = ((b[0] - a[0]) * py - px * (b[1] - a[1])) / area;
          if (toB < -slack || toC < -slack || toB + toC > 1 + slack) continue;
          for (let k = 0; k < mine.length; k++) {
            mine[k] = ends[0][k] + toB * (ends[1][k] - ends[0][k]) + toC * (ends[2][k] - ends[0][k]);
          }
          const [u, v, light, a1, a2, a3, b1, b2, b3] = mine;
          const [color, glow] = PAINT[piece.kind](piece, [a1, a2, a3], unit([b1, b2, b3]), light, u, v);
          const at = y * SIZE + x;
          colors.set(color, at * 3);
          glows[at] = glow;
          filled[at] = 1;
        }
      }
    }
  }
}
say("painted");
/** Fills what's between the pieces with the colors around it, so that they don't get dark edges. */
function spread(values, every) {
  let level = { size: SIZE, values, sure: Float32Array.from(filled) };
  const levels = [level];
  while (level.size > 1) {
    const size = level.size / 2;
    const next = { size, values: new Float32Array(size * size * every), sure: new Float32Array(size * size) };
    for (let i = 0; i < size * size; i++) {
      const [x, y] = [(i % size) * 2, floor(i / size) * 2];
      for (const at of [y * level.size + x, y * level.size + x + 1, (y + 1) * level.size + x, (y + 1) * level.size + x + 1]) {
        next.sure[i] += level.sure[at];
        for (let k = 0; k < every; k++) next.values[i * every + k] += level.values[at * every + k] * level.sure[at];
      }
      for (let k = 0; k < every; k++) next.values[i * every + k] /= next.sure[i] || 1;
      next.sure[i] = min(next.sure[i], 1);
    }
    levels.push((level = next));
  }
  for (let l = levels.length - 2; l >= 0; l--) {
    const [own, up] = [levels[l], levels[l + 1]];
    for (let i = 0; i < own.size ** 2; i++) {
      if (own.sure[i] > 0) continue;
      const from = floor(floor(i / own.size) / 2) * up.size + ((i % own.size) >> 1);
      for (let k = 0; k < every; k++) own.values[i * every + k] = up.values[from * every + k];
    }
  }
}
spread(colors, 3);
spread(glows, 1);

// The floor: a clear plate that's cracked like ice.

/** How far it reaches, which is a bit into the ring. */
const FLOOR = 62.6;
/** Cracks that are in the scan too, as lines from place to place: how far right and to the front. */
const SEEN = [
  [[-56.5, -1.6], [-49.5, 6.5], [-45.5, 8.1], [-41.4, -1.6], [-34.1, -6.5]],
  [[-45.5, 8.1], [-34.1, 6.9]],
  [[-45.5, 8.1], [-43.9, 20.3]],
  [[-47.9, 36.6], [-39, 28.4]],
  [[-47.9, 36.6], [-32.5, 40.6], [-21.1, 41.4]],
  [[-22.7, 35.7], [-18.7, 26.8]],
  [[15.4, 10.6], [23.6, 17.1], [34.9, 19.1], [47.1, 21.1], [52, 26.8]],
  [[27.6, 12.2], [26.8, 17.1]],
  [[-54.4, -28.4], [-49.5, -24.4], [-48.7, -19.5], [-36.6, -18.3]],
  [[-42.2, -26], [-38.2, -29.2], [-31.7, -32.9]],
  [[-8.9, -56], [-7.7, -45.9]],
  [[23.6, -55.2], [17.1, -43.1]],
  [[34.9, -14.2], [44.7, -15.4], [52, -21.1]],
  [[45.5, -13], [47.1, -2.4], [56, -7.3]],
  [[7.3, 43.1], [6.5, 52]],
  [[13.8, 45.9], [15.4, 52]],
  [[24, 43.5], [28.4, 49.5], [39, 46.3]],
];
/** Each shard is what's closest to one of these. A pair on both sides of a line makes a crack there. */
const shards = [];
for (const line of SEEN) {
  for (const [i, to] of line.slice(1).entries()) {
    const from = line[i];
    const length = hypot(to[0] - from[0], to[1] - from[1]);
    const [x, z] = [(from[0] + to[0]) / 2, (from[1] + to[1]) / 2];
    const side = [(to[1] - from[1]) / length, (from[0] - to[0]) / length];
    const far = clamp(length * 0.42, 2.6, 4.6);
    for (const k of [-far, far]) {
      const spot = [x + side[0] * k, z + side[1] * k];
      if (shards.every((other) => hypot(other[0] - spot[0], other[1] - spot[1]) > 3)) shards.push(spot);
    }
  }
}
const SEEN_SHARDS = shards.length;
for (let i = 0; i < 4000; i++) {
  const spot = [pick(i, 1) * 140 - 70, pick(i, 2) * 140 - 70];
  const space = 7 + 13 * pick(i, 3) ** 2;
  if (shards.every((other) => hypot(other[0] - spot[0], other[1] - spot[1]) > space)) shards.push(spot);
}
const PLATE = SIZE / 2;
const plate = new Uint8Array(PLATE * PLATE * 4);
for (let i = 0; i < PLATE * PLATE; i++) {
  const [x, z] = [(i % PLATE) + 0.5, floor(i / PLATE) + 0.5].map((l) => (l / PLATE) * 2 * FLOOR - FLOOR);
  const out = hypot(x, z);
  if (out > FLOOR + 0.5) continue;
  const [wx, wz] = [3, 9].map((k, n) => [x, z][n] + 1.1 * noise(x * 0.16, k, z * 0.16) + 0.3 * noise(x * 0.9, k + 2, z * 0.9));
  const [first, second] = [[Infinity, 0], [Infinity, 0]];
  for (let j = 0; j < shards.length; j++) {
    const far = (wx - shards[j][0]) ** 2 + (wz - shards[j][1]) ** 2;
    if (far < first[0]) {
      second[0] = first[0];
      second[1] = first[1];
      first[0] = far;
      first[1] = j;
    } else if (far < second[0]) {
      second[0] = far;
      second[1] = j;
    }
  }
  const [a, b] = [shards[first[1]], shards[second[1]]];
  // Those from the scan can be seen best. Of the others, some hardly show.
  const pair = [min(first[1], second[1]), max(first[1], second[1])];
  const isSeen = pair[1] < SEEN_SHARDS && pair[1] - pair[0] === 1;
  const clear = isSeen ? 1 : 0.12 + 0.75 * pick(pair[0], pair[1], 5) ** 1.5;
  const apart = hypot(a[0] - b[0], a[1] - b[1]);
  const edge = (second[0] - first[0]) / (2 * apart);
  const way = [(b[0] - a[0]) / apart, (b[1] - a[1]) / apart];
  const tone = pick(first[1], 11);
  const turn = pick(first[1], 12) * PI;
  const [along, over] = [wx * cos(turn) + wz * sin(turn), wz * cos(turn) - wx * sin(turn)];
  const flake = noise(along * 0.07, over * 0.5 + tone * 40, tone * 90);
  // A crack is a ridge: one side catches the light, and the other is in the shade.
  const lit = way[0] * -0.5 + way[1] * -0.85;
  const strong = clear * (0.7 + 0.45 * noise(wx * 0.14, 20, wz * 0.14));
  const line = exp(-((edge / mix(0.1, 0.22, clear)) ** 2)) * strong;
  const slope = exp(-(((edge - 0.55) / 0.42) ** 2)) * strong;
  const streak = step(0.3, 0.75, flake) * step(0.3, 2.4, edge);
  let light = 0.78 + 0.1 * (tone - 0.5) + 0.1 * flake;
  let opaque = 0.15 + 0.1 * tone + 0.05 * flake;
  light = mix(light, lit > 0 ? 1 : 0.34, clamp(slope * abs(lit) * 1.2, 0, 1));
  opaque = mix(opaque, 0.62, clamp(slope * abs(lit), 0, 1));
  light = mix(light, 0.95, streak * 0.6);
  opaque = mix(opaque, 0.4, streak * 0.6);
  light = mix(light, 1, line);
  opaque = mix(opaque, 0.82, line);
  // It gets thicker where it meets the ring.
  const rim = step(FLOOR - 3.4, FLOOR - 1.4, out);
  light = mix(light, 0.9, rim * 0.7);
  opaque = mix(opaque, 0.6, rim * 0.8);
  plate.set([light * 0.965, light * 0.985, light * 1, opaque].map((l) => round(clamp(l, 0, 1) * 255)), i * 4);
}
say(`${shards.length} shards`);

// The file, in the binary form of glTF.

/** A picture as a PNG, with 1, 3 or 4 numbers for each pixel. */
const png = (pixels, size, every) => {
  const chunk = (name, data) => {
    const body = Buffer.concat([Buffer.from(name), data]);
    const whole = Buffer.alloc(body.length + 8);
    whole.writeUInt32BE(data.length, 0);
    body.copy(whole, 4);
    whole.writeUInt32BE(crc32(body), body.length + 4);
    return whole;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(size, 0);
  head.writeUInt32BE(size, 4);
  head[8] = 8;
  head[9] = { 1: 0, 3: 2, 4: 6 }[every];
  const rows = Buffer.alloc(size * (size * every + 1));
  for (let y = 0; y < size; y++) {
    rows.set(pixels.subarray(y * size * every, (y + 1) * size * every), y * (size * every + 1) + 1);
  }
  const start = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  return Buffer.concat([start, chunk("IHDR", head), chunk("IDAT", deflateSync(rows, { level: 1 })), chunk("IEND", Buffer.alloc(0))]);
};
const toBytes = (values) => Uint8Array.from(values, (l) => round(clamp(l, 0, 1) * 255));
const images = [
  await new Bun.Image(png(toBytes(colors), SIZE, 3)).webp({ quality: 90 }).bytes(),
  await new Bun.Image(png(toBytes(glows), SIZE, 1)).resize(SIZE / 2, SIZE / 2).webp({ quality: 78 }).bytes(),
  await new Bun.Image(png(plate, PLATE, 4)).webp({ quality: 80 }).bytes(),
];

const portal = { positions: [], normals: [], places: [], dyes: [], triangles: [] };
const SHINY = { ring: 0.4, slab: 0.04, slot: 0.04 };
for (const piece of pieces) {
  const first = portal.positions.length / 3;
  for (const [i, spot] of piece.spots.entries()) {
    portal.positions.push(...spot.map((l) => l / 1000));
    portal.normals.push(...piece.normals[i]);
    portal.places.push(...toTexture(piece, piece.flat[i]).map((l) => l / SIZE));
    let shiny = SHINY[piece.kind];
    if (piece.kind === "scan") {
      // Gold is yellow, and the stones are gray.
      const [, , , u, v] = piece.part.find(spot);
      const [r, , b] = colorAt(u, v, 2);
      shiny = isGrille(piece.part, spot) ? 0.1 : mix(0.1, 0.5, step(0.25, 0.5, (r - b) / max(r, 0.1)));
    }
    portal.dyes.push(255, 255, 255, round(shiny * 255));
  }
  for (const face of piece.faces) portal.triangles.push(...face.map((i) => first + i));
}
const glass = { positions: [0, 0, 0], normals: [0, 1, 0], places: [0.5, 0.5], triangles: [] };
const ROUND = 72;
for (let i = 0; i < ROUND; i++) {
  const [x, z] = [sin((i * 2 * PI) / ROUND), cos((i * 2 * PI) / ROUND)];
  glass.positions.push((x * (FLOOR - 0.2)) / 1000, 0, (z * (FLOOR - 0.2)) / 1000);
  glass.normals.push(0, 1, 0);
  glass.places.push(...[x, z].map((l) => 0.5 + (l * (FLOOR - 0.2)) / FLOOR / 2));
  glass.triangles.push(0, i + 1, ((i + 1) % ROUND) + 1);
}

const about = {
  asset: { version: "2.0", generator: "Skylauncher" },
  scene: 0,
  scenes: [{ nodes: [0] }],
  nodes: [{ mesh: 0 }],
  meshes: [{ primitives: [] }],
  materials: [
    {
      name: "portal",
      pbrMetallicRoughness: { baseColorTexture: { index: 0 }, metallicFactor: 0 },
      emissiveTexture: { index: 1 },
      emissiveFactor: [1, 1, 1],
    },
    {
      name: "floor",
      pbrMetallicRoughness: { baseColorTexture: { index: 2 }, metallicFactor: 0 },
      alphaMode: "BLEND",
    },
  ],
  textures: images.map((_, source) => ({ source })),
  images: [],
  accessors: [],
  bufferViews: [],
  buffers: [],
};
const chunks = [];
let size = 0;
const keep = (bytes) => {
  const whole = Buffer.alloc(ceil(bytes.length / 4) * 4);
  whole.set(bytes);
  about.bufferViews.push({ buffer: 0, byteOffset: size, byteLength: bytes.length });
  chunks.push(whole);
  size += whole.length;
  return about.bufferViews.length - 1;
};
const store = (data, componentType, type, more = {}) => {
  const bufferView = keep(Buffer.from(data.buffer));
  const count = data.length / { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 }[type];
  return about.accessors.push({ bufferView, componentType, count, type, ...more }) - 1;
};
for (const [material, { positions, normals, places, dyes, triangles }] of [portal, glass].entries()) {
  if (positions.length / 3 > 65535) throw new Error("Too many corners.");
  const side = (choose) =>
    [0, 1, 2].map((k) => positions.reduce((best, v, i) => (i % 3 === k ? choose(best, v) : best), positions[k]));
  const attributes = {
    POSITION: store(new Float32Array(positions), 5126, "VEC3", { min: side(min), max: side(max) }),
    NORMAL: store(new Float32Array(normals), 5126, "VEC3"),
    TEXCOORD_0: store(new Float32Array(places), 5126, "VEC2"),
  };
  // How opaque a color is says how shiny it is instead, as in the bases of figures.
  if (dyes) attributes.COLOR_0 = store(new Uint8Array(dyes), 5121, "VEC4", { normalized: true });
  const indices = store(new Uint16Array(triangles), 5123, "SCALAR");
  about.meshes[0].primitives.push({ attributes, indices, material });
}
for (const bytes of images) about.images.push({ bufferView: keep(bytes), mimeType: "image/webp" });
about.buffers.push({ byteLength: size });
let json = Buffer.from(JSON.stringify(about));
json = Buffer.concat([json, Buffer.alloc((4 - (json.length % 4)) % 4, " ")]);
const words = (...n) => Buffer.from(new Uint32Array(n).buffer);
const file = Buffer.concat([
  words(0x46546c67, 2, 28 + json.length + size, json.length, 0x4e4f534a),
  json,
  words(size, 0x004e4942),
  ...chunks,
]);
writeFileSync(new URL("../src/assets/portals/trap-team.glb", import.meta.url), file);
say(
  `${portal.positions.length / 3} corners, ${(portal.triangles.length + glass.triangles.length) / 3} triangles,`,
  `${round(file.length / 1024)} KB (pictures: ${images.map((one) => round(one.length / 1024)).join(" + ")})`,
);
