// Makes a base that figures stand on, for src/assets/bases: bun scripts/figure-bases.js fire
//
// Every base is a formula for how far a place is from its surface, below zero inside. That
// becomes a mesh with a color in each corner, and then the corners that matter least go.
// Its radius is about one, it stands on zero, and its front is where the third number grows.
import { writeFileSync } from "node:fs";

const element = process.argv[2];
const { sin, cos, abs, max, min, hypot, atan2, PI, sqrt, floor, exp } = Math;
const clamp = (v, a, b) => min(max(v, a), b);
const mix = (a, b, t) => a + (b - a) * t;
const step = (a, b, x) => {
  const t = clamp((x - a) / (b - a), 0, 1);
  return t * t * (3 - 2 * t);
};
/** The closest of two shapes, with a smooth seam between them. */
const smin = (a, b, k) => {
  const h = max(k - abs(a - b), 0) / k;
  return min(a, b) - h * h * k * 0.25;
};
const smax = (a, b, k) => -smin(-a, -b, k);
const hash = (x, y, z) => {
  const s = sin(x * 127.1 + y * 311.7 + z * 74.7) * 43758.5453;
  return s - floor(s);
};
const noise = (x, y, z) => {
  const [i, j, k] = [floor(x), floor(y), floor(z)], f = (t) => t * t * (3 - 2 * t), [u, v, w] = [f(x - i), f(y - j), f(z - k)];
  let s = 0;
  for (let a = 0; a < 2; a++)
    for (let b = 0; b < 2; b++)
      for (let c = 0; c < 2; c++)
        s += hash(i + a, j + b, k + c) * (a ? u : 1 - u) * (b ? v : 1 - v) * (c ? w : 1 - w);
  return s * 2 - 1;
};
const fbm = (x, y, z) => noise(x, y, z) * 0.6 + noise(x * 2.1, y * 2.1, z * 2.1) * 0.3 + noise(x * 4.3, y * 4.3, z * 4.3) * 0.15;
/** An ellipsoid. */
const ell = (x, y, z, c, r) => {
  const [a, b, d] = [(x - c[0]) / r[0], (y - c[1]) / r[1], (z - c[2]) / r[2]];
  const k = hypot(a, b, d), g = hypot(a / r[0], b / r[1], d / r[2]);
  return g < 0.000001 ? -min(...r) : k * (k - 1) / g;
};
/** A cone with round ends. */
const cone = (p, a, b, r1, r2) => {
  const ab = b.map((v, i) => v - a[i]), ap = p.map((v, i) => v - a[i]);
  const t = clamp((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / (ab[0] ** 2 + ab[1] ** 2 + ab[2] ** 2), 0, 1);
  return hypot(ap[0] - ab[0] * t, ap[1] - ab[1] * t, ap[2] - ab[2] * t) - mix(r1, r2, t);
};
/** How high the plastic is. */
const SLAB = 0.15;
const above = (d, y) => max(d, SLAB - y);
const make = {
  magic() {
    const ring = (n, r, y, o) => Array.from({ length: n }, (_, i) => {
      const a = (i + o) * 2 * PI / n;
      return [sin(a) * r, y, cos(a) * r];
    });
    const A = ring(12, 0.985, SLAB, 0.5), B = ring(12, 0.84, 0.4, 0), C = ring(6, 0.5, 0.575, 0), T = [0, 0.62, 0], tri = [], edges = [], low = [];
    for (let i = 0; i < 12; i++) {
      tri.push([A[(i + 11) % 12], A[i], B[i]], [A[i], B[(i + 1) % 12], B[i]]);
      low.push(tri.length - 2);
    }
    for (let i = 0; i < 6; i++) {
      const c = C[i], d = C[(i + 1) % 6], b = B[i * 2], m = B[i * 2 + 1], e = B[(i * 2 + 2) % 12];
      tri.push([b, m, c], [c, m, d], [m, e, d], [c, d, T]);
    }
    const planes = tri.map(([a, b, c]) => {
      const u = b.map((v, i) => v - a[i]), w = c.map((v, i) => v - a[i]);
      let n = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
      const l = hypot(...n) * (n[1] * 1 + n[0] * a[0] + n[2] * a[2] < 0 ? -1 : 1);
      n = n.map((v) => v / l);
      return [...n, n[0] * a[0] + n[1] * a[1] + n[2] * a[2]];
    });
    const seen = new Set;
    for (const t of tri)
      for (let i = 0; i < 3; i++) {
        const [a, b] = [t[i], t[(i + 1) % 3]].sort((p, q) => p[0] - q[0] || p[2] - q[2] || p[1] - q[1]);
        const k = [...a, ...b].map((v) => v.toFixed(3)).join();
        if (!seen.has(k)) {
          seen.add(k);
          edges.push([a, b]);
        }
      }
    const signs = low.map((i, k) => {
      const t = tri[i], c = [0, 1, 2].map((j) => (t[0][j] + t[1][j] + t[2][j]) / 3), n = planes[i], u = [n[2], 0, -n[0]], l = hypot(...u);
      const right = u.map((v) => v / l);
      const up = [right[1] * n[2] - right[2] * n[1], right[2] * n[0] - right[0] * n[2], right[0] * n[1] - right[1] * n[0]].map((v) => -v);
      return { c, n, right, up, k: k % 4 };
    });
    const flat = (k, u, v) => {
      const r = hypot(u, v);
      if (k === 0)
        return abs(r - 0.042) - 0.011;
      if (k === 1)
        return max(sqrt(abs(u)) + sqrt(abs(v)) - 0.27, -1) * 0.12;
      if (k === 2) {
        const a = atan2(v, u) / (2 * PI) + 0.5;
        let d = 1;
        for (let i = 0; i < 3; i++)
          d = min(d, abs(r - (a + i) * 0.024));
        return max(d - 0.0085, r - 0.06);
      }
      return max(r - 0.052, -(hypot(u - 0.026, v - 0.008) - 0.043));
    };
    return {
      top: 0.62,
      slab: (x, z) => {
        let d = -1;
        for (let i = 0; i < 12; i++) {
          const a = i * 2 * PI / 12;
          d = max(d, x * sin(a) + z * cos(a) - 0.965);
        }
        return d;
      },
      map(x, y, z) {
        let d = -9;
        for (const [a, b, c, w] of planes)
          d = max(d, a * x + b * y + c * z - w);
        d += 0.006;
        let m = 0;
        const p = [x, y, z];
        if (abs(d) < 0.12) {
          for (const [a, b] of edges) {
            const e = cone(p, a, b, 0.017, 0.017);
            if (e < d) {
              d = e;
              m = 1;
            }
          }
          for (const s of signs) {
            const q = p.map((v, i) => v - s.c[i]);
            if (hypot(...q) > 0.11)
              continue;
            const h = q[0] * s.n[0] + q[1] * s.n[1] + q[2] * s.n[2];
            const e = max(flat(s.k, q[0] * s.right[0] + q[2] * s.right[2], q[0] * s.up[0] + q[1] * s.up[1] + q[2] * s.up[2]), abs(h) - 0.009);
            if (e < d) {
              d = e;
              m = 1;
            }
          }
        }
        return [above(d, y), m];
      },
      paint: (p, m, ao, edge) => m ? [...[0.66, 0.54, 0.34].map((v) => v * (0.75 + 0.25 * ao)), 0.55] : [...[0.2, 0.165, 0.125].map((v) => v * (0.8 + 0.5 * fbm(p[0] * 14, p[1] * 14, p[2] * 14)) * (0.5 + 0.5 * ao)), 0.35]
    };
  },
  air() {
    const S = [[0, 0.27, 0, 0.4]];
    for (let i = 0; i < 9; i++) {
      const a = i * 2 * PI / 9 + 0.2, r = 0.27 + 0.05 * hash(i, 1, 2);
      S.push([sin(a) * (0.985 - r), 0.2 + 0.1 * hash(i, 3, 1), cos(a) * (0.985 - r), r]);
    }
    for (let i = 0; i < 6; i++) {
      const a = i * 2 * PI / 6 + 0.55, r = 0.29 + 0.04 * hash(i, 5, 2);
      S.push([sin(a) * 0.4, 0.66 - r - 0.03 * hash(i, 2, 2), cos(a) * 0.4, r]);
    }
    const curls = [1, 4, 6, 8].map((i) => S[i]);
    const map = (x, y, z) => {
      let d = 9;
      for (const [a, b, c, r] of S)
        d = smin(d, hypot(x - a, y - b, z - c) - r, 0.035);
      d = smax(d, y - 0.655, 0.12);
      for (const [a, b, c, r] of curls) {
        const l = hypot(a, c), n = [a / l * 0.8, 0.6, c / l * 0.8], q = [x - a, y - b, z - c], h = q[0] * n[0] + q[1] * n[1] + q[2] * n[2];
        if (h < 0)
          continue;
        const u = (q[0] * c - q[2] * a) / l, v = q[1] * 0.8 - 0.6 * (q[0] * a + q[2] * c) / l, R = hypot(u, v), t = atan2(v, u) / (2 * PI) + 0.5;
        if (R > 0.17)
          continue;
        let g = 1;
        for (let i = 0; i < 3; i++)
          g = min(g, abs(R - (t + i) * 0.055));
        d += 0.016 * exp(-((g / 0.011) ** 2)) * step(0.16, 0.13, R);
      }
      return [above(d, y), 0];
    };
    return { top: 0.65, slab: (x, z) => {
      let d = 9;
      for (let i = 1; i <= 9; i++)
        d = smin(d, hypot(x - S[i][0], z - S[i][2]) - S[i][3], 0.05);
      return min(d, hypot(x, z) - 0.8) + 0.01;
    }, map, paint: (p, m, ao) => [mix(0.6, 0.93, ao), mix(0.7, 0.95, ao), mix(0.76, 0.96, ao), 0.75] };
  },
  water() {
    const S = [];
    for (let i = 0; i < 11; i++) {
      const a = (i + 0.5 * hash(i, 7, 7)) * 2 * PI / 11, r = 0.15 + 0.13 * hash(i, 1, 7);
      S.push([sin(a) * (1.03 - r), 0.22 + 0.13 * hash(i, 9, 1), cos(a) * (1.03 - r), r * 1.12, r * 0.85, a]);
    }
    for (let i = 0; i < 13; i++) {
      const a = i * 2 * PI / 13 + 0.5 * hash(i, 3, 3), r = 0.08 + 0.09 * hash(i, 4, 7), R = 0.66 + 0.16 * hash(i, 5, 5);
      S.push([sin(a) * R, 0.4 + 0.05 * hash(i, 2, 1), cos(a) * R, r * 1.3, r * 0.8, a]);
    }
    return {
      top: 0.46,
      slab: (x, z) => {
        let d = hypot(x, z) - 0.84;
        for (let i = 0; i < 11; i++)
          d = smin(d, hypot(x - S[i][0], z - S[i][2]) - S[i][3], 0.12);
        return d + 0.03;
      },
      map(X, Y, Z) {
        const x = X + 0.03 * noise(X * 6, Y * 6, Z * 6), y = Y + 0.025 * noise(X * 5 + 9, Y * 5, Z * 5), z = Z + 0.03 * noise(X * 6, Y * 6 + 5, Z * 6);
        const r = hypot(x, z), a = atan2(x, z);
        let d = max(ell(x, y, z, [0, 0.1, 0], [0.93, 0.36, 0.93]), -1) - 0.014 * sin(r * 24 + a * 2 + 1.2 * sin(a * 3)) * step(0.95, 0.5, r) * step(0.02, 0.15, r);
        for (const [i, j, k, R, q] of S)
          d = smin(d, ell(x, y, z, [i, j, k], [R, q, R]), 0.075);
        return [above(d * 0.85, Y), 0];
      },
      paint: (p, m, ao) => {
        const t = clamp((p[1] - 0.15) / 0.32, 0, 1) * (0.25 + 0.75 * ao);
        return [mix(0.02, 0.32, t), mix(0.4, 0.8, t), mix(0.5, 0.83, t), 1];
      }
    };
  },
  fire() {
    const F = [];
    for (let i = 0; i < 26; i++) {
      const a = (i + 0.7 * hash(i, 1, 2)) * 2 * PI / 26, back = 0.5 - 0.5 * cos(a), low = i % 2;
      F.push([a, (low ? 0.24 : 0.4) + 0.17 * hash(i, 3, 5) + (low ? 0.05 : 0.2) * back, 0.17 + 0.07 * hash(i, 8, 5), low ? 0.97 : 0.9, (hash(i, 6, 6) - 0.4) * 0.2]);
    }
    const near = (a) => a - 2 * PI * Math.round(a / (2 * PI));
    return {
      top: 0.52,
      slab: (x, z) => {
        const a = atan2(x, z);
        return hypot(x, z) - 0.95 - 0.02 * cos(a * 12 + 1) - 0.012 * cos(a * 19);
      },
      map(x, y, z) {
        const r = hypot(x, z), a = atan2(x, z);
        const wob = 0.02 * noise(x * 5, y * 5, z * 5);
        let d = smax((r - mix(0.88, 0.64, clamp((y - 0.15) / 0.4, 0, 1))) * 0.85, y - 0.47 - wob - 0.02 * sin(a * 4 + r * 8), 0.1);
        if (r > 0.4 && y > 0)
          for (const [f, h, w, R, lean] of F) {
            const u = clamp((y - 0.08) / h, 0, 1.3), c = f + lean * u * u * 1.6 - 0.06 * sin(u * 5 + f * 3);
            const half = w * (u < 1 ? (1 - u * u) ** 0.8 * (0.8 + 0.7 * u) : 0);
            const v = near(a - c) * r;
            const out = R - 0.16 * u + 0.07 * u * u;
            const thick = 0.075 * (1 - 0.75 * min(u, 1));
            if (abs(v) > w + 0.2)
              continue;
            const e = max(hypot(max(abs(v) - half + thick * 0.6, 0), r - out + thick) - thick, (y - 0.08 - h) * 0.6);
            d = smin(d, e, 0.05);
          }
        return [above(d * 0.62, y), 0];
      },
      paint: (p, m, ao) => {
        const n = fbm(p[0] * 3, p[1] * 1.6, p[2] * 3), t = clamp((p[1] - 0.2) / 0.5 + 0.6 * n, 0, 1), k = 0.6 + 0.4 * ao;
        return [mix(1, 0.93, t) * mix(k, 1, 0.6), mix(0.74, 0.25, t) * k, mix(0.16, 0.03, t) * k, 1];
      }
    };
  },
  tech() {
    const G = [];
    const add = (r, a, R, y0, y1, n, tilt = 0) => G.push({ x: sin(a) * r, z: cos(a) * r, R, y0, y1, n, tilt, a, w: hash(r, a, R) * 6 });
    for (let i = 0; i < 7; i++)
      add(0.6, i * 2 * PI / 7 + 0.45, 0.37 + 0.03 * hash(i, 1, 1), 0.1, 0.27 + 0.05 * hash(i, 2, 1), 13);
    for (let i = 0; i < 6; i++)
      add(0.52, i * 2 * PI / 6 + 0.7, 0.3 + 0.04 * hash(i, 6, 1), 0.1, 0.42 + 0.04 * hash(i, 4, 1), 11, 0.3);
    add(0.12, 2.9, 0.52, 0.1, 0.48, 17);
    add(0.47, 0.12, 0.4, 0.1, 0.5, 14, 0.62);
    add(0.42, 2, 0.3, 0.2, 0.55, 11, 0.25);
    add(0.44, 4.5, 0.32, 0.2, 0.54, 11, 0.35);
    add(0.3, 3.3, 0.24, 0.2, 0.58, 9, 0);
    const gear = (g, x, y, z) => {
      const [i, k] = [x - g.x, z - g.z];
      const o = i * sin(g.a) + k * cos(g.a);
      const t = y + o * g.tilt;
      const r = hypot(i, k), a = atan2(i, k) + g.w;
      const tooth = step(-0.3, 0.3, cos(a * g.n));
      const R = g.R - 0.075 * (1 - tooth);
      let h = g.y1;
      h -= 0.11 * step(g.R * 0.56, g.R * 0.52, r) * step(g.R * 0.2, g.R * 0.24, r);
      h -= 0.05 * step(g.R * 0.09, g.R * 0.06, r);
      return smax(max(r - R, g.y0 - t), t - h, 0.014) * 0.72;
    };
    return {
      top: 0.58,
      slab: (x, z) => {
        let d = hypot(x, z) - 0.7;
        for (let i = 0; i < 7; i++)
          d = min(d, gear({ ...G[i], y0: -9, y1: 9, tilt: 0 }, x, 0, z) / 0.72);
        return d + 0.01;
      },
      map(x, y, z) {
        let d = max(hypot(x, z) - 0.7, y - 0.24), m = 0;
        for (const [i, g] of G.entries()) {
          const e = gear(g, x, y, z);
          if (e < d) {
            d = e;
            m = i;
          }
        }
        return [above(d, y), m];
      },
      paint: (p, m, ao, edge) => {
        const g = G[m], i = p[0] - g.x, k0 = p[2] - g.z, q = hypot(i, k0) / g.R, face = step(0.035, 0.012, abs(p[1] + (i * sin(g.a) + k0 * cos(g.a)) * g.tilt - g.y1));
        const rim = m >= 13 ? 0.62 * face * step(0.5, 0.56, q) : 0.12 * face;
        const steel = clamp(rim + edge * 0.7, 0, 1) * (0.7 + 0.3 * noise(p[0] * 9, p[1] * 9, p[2] * 9));
        const k = 0.4 + 0.6 * ao;
        return [mix(0.06, 0.56, steel) * k, mix(0.065, 0.56, steel) * k, mix(0.08, 0.58, steel) * k, 0.9];
      }
    };
  },
  earth() {
    const rad = (a, y) => {
      const u = [sin(a), cos(a)];
      return 0.93 + 0.05 * noise(u[0] * 2.4, 3, u[1] * 2.4) + 0.075 * (abs(noise(u[0] * 9, 1 + y * 0.8, u[1] * 9)) - 0.25) + 0.03 * noise(u[0] * 22, y * 2, u[1] * 22) - (y - 0.15) * 0.36;
    };
    const C = [[0.16, 0.86, 0.15, 0.35], [-0.08, 0.9, 0.085, -0.5], [-0.72, 0.48, 0.11, -0.4], [0.6, 0.6, 0.085, 0.9], [-0.7, -0.45, 0.12, 0], [0.15, -0.84, 0.11, 0], [0.75, -0.35, 0.08, 0]].map(([x, z, r, s]) => {
      const l = hypot(x, z), n = [x / l * 0.42 + 0.12 * s, 0.9, z / l * 0.42], k = hypot(...n);
      return { c: [x * 0.94, 0.3, z * 0.94], n: n.map((v) => v / k), r, h: 0.16 + r * 0.9 };
    });
    const crystal = (g, x, y, z) => {
      const q = [x - g.c[0], y - g.c[1], z - g.c[2]];
      const h = q[0] * g.n[0] + q[1] * g.n[1] + q[2] * g.n[2];
      const e = [g.n[1], -g.n[0], 0], l = hypot(...e), u = (q[0] * e[0] + q[1] * e[1]) / l;
      const f = [g.n[1] * 0 - g.n[2] * e[1] / l, g.n[2] * e[0] / l, (g.n[0] * e[1] - g.n[1] * e[0]) / l];
      const v = q[0] * f[0] + q[1] * f[1] + q[2] * f[2];
      let d = -9;
      for (let i = 0; i < 6; i++) {
        const a = i * PI / 3, s = u * cos(a) + v * sin(a);
        d = max(d, s - g.r * 0.85, (s + (h - g.h + g.r * 0.35) * 0.75) * 0.8 - g.r * 0.55);
      }
      return max(d, -h - 0.25);
    };
    return {
      top: 0.52,
      slab: (x, z) => (hypot(x, z) - rad(atan2(x, z), 0.17)) * 0.8 + 0.006,
      map(x, y, z) {
        const r = hypot(x, z), a = atan2(x, z);
        let d = smax((r - rad(a, y)) * 0.62, (y - 0.52 - 0.035 * fbm(x * 4, 1, z * 4) + 0.05 * step(0.5, 0.95, r)) * 0.8, 0.07), m = 0;
        for (const g of C) {
          const e = crystal(g, x, y, z);
          if (e < d) {
            d = e;
            m = 1;
          }
        }
        return [above(d, y), m];
      },
      paint: (p, m, ao, edge) => {
        if (m) {
          const k = 0.75 + 0.25 * ao;
          return [0.62 * k, 0.8 * k, 0.88 * k, 1];
        }
        const k = (0.35 + 0.65 * ao) * (0.9 + 0.35 * fbm(p[0] * 9, p[1] * 4, p[2] * 9)) + edge * 0.35;
        return [0.3 * k, 0.19 * k, 0.13 * k, 0.15];
      }
    };
  },
  life() {
    const L = [];
    [[1.13, 13, 0.52, 0.17], [0.92, 12, 0.5, 0.165], [0.68, 10, 0.46, 0.16], [0.42, 7, 0.44, 0.15]].forEach(([tip, n, len, w], ring) => {
      for (let i = 0; i < n; i++)
        L.push({ a: (i + ring * 0.5 + 0.4 * hash(i, ring, 3)) * 2 * PI / n, tip: tip - 0.07 * hash(i, ring, 5), len, w: w * (0.85 + 0.35 * hash(i, ring, 6)), s: (hash(i, ring, 9) - 0.5) * 1.3, ring, i });
    });
    const leaf = (x, y, z) => {
      const r = max(hypot(x, z), 0.0001), f = atan2(max(y - 0.13, 0) / 0.45, r), q = 1.15 * (1 - f / (PI / 2));
      return at(x / r * q, z / r * q);
    };
    const at = (x, z) => {
      let best = 0, m = 0;
      for (const l of L) {
        const u0 = [sin(l.a), cos(l.a)];
        const [dx, dz] = [x - u0[0] * l.tip, z - u0[1] * l.tip];
        const c = cos(l.s), s = sin(l.s), D = [u0[0] * c + u0[1] * s, u0[1] * c - u0[0] * s];
        const u = -(dx * D[0] + dz * D[1]) / l.len, v = dx * D[1] - dz * D[0];
        if (u < 0 || u > 1)
          continue;
        const w = l.w * min(1, (u * 1.9) ** 0.8) * min(1, ((1 - u) * 3) ** 0.6);
        if (abs(v) > w)
          continue;
        const vein = max(exp(-((v / 0.011) ** 2)), 0.7 * exp(-(((((u * 6 - abs(v) * 14) % 1 + 1) % 1 - 0.5) / 0.12) ** 2)));
        const h = 0.02 + l.ring * 0.01 + (1 - u) * 0.05 * (1 - 0.5 * (abs(v) / l.w)) + 0.006 * hash(l.i, l.ring, 1) - 0.012 * vein;
        if (h > best) {
          best = h;
          m = 1 + vein * 0.5 + 10 * l.ring + 100 * l.i;
        }
      }
      return [best, m];
    };
    return {
      top: 0.6,
      slab: (x, z) => hypot(x, z) - 0.965 - 0.015 * cos(atan2(x, z) * 9),
      map(x, y, z) {
        const d = ell(x, max(y, 0.13), z, [0, 0.13, 0], [0.95, 0.43, 0.95]);
        return [above(abs(d) < 0.15 ? (d - leaf(x, y, z)[0]) * 0.6 : d * 0.6, y), 0];
      },
      paint: (p, m, ao, edge) => {
        const [, l] = leaf(...p), vein = clamp((l % 10 - 1) * 2, 0, 1), v = hash(floor(l / 100), floor(l % 100 / 10), 2), k = (0.25 + 0.75 * ao) * (0.75 + 0.5 * v) + edge * 0.45;
        return [mix(0.06, 0.04, vein) * k, mix(0.36, 0.2, vein) * k, mix(0.2, 0.12, vein) * k, 0.5];
      }
    };
  },
  undead() {
    const R = [];
    for (let i = 0; i < 26; i++) {
      const a = 0.95 + i / 25 * (2 * PI - 1.9), row = i % 2, r = 0.2 + 0.07 * hash(i, 1, 4);
      R.push([sin(a) * (row ? 0.56 : 0.76), row ? 0.36 : 0.22, cos(a) * (row ? 0.56 : 0.76), r]);
    }
    R.push([0, 0.2, -0.2, 0.4]);
    return {
      top: 0.7,
      slab: (x, z) => hypot(x, z) - 0.935 - 0.014 * sin(atan2(x, z) * 11),
      map(x, y, z) {
        let rock = 9;
        for (const [a, b, c, r] of R) {
          const s = hypot(x - a, y - b, z - c) - r;
          if (s < rock)
            rock = s;
        }
        const n = abs(rock) < 0.25 ? 0.05 * (abs(noise(x * 8, y * 5, z * 8)) * 2 - 0.6) + 0.02 * noise(x * 19, y * 19, z * 19) : 0;
        rock = max(rock * 0.85 - n, y - 0.6);
        let k = ell(x, y, z, [0, 0.38, 0.2], [0.68, 0.36, 0.7]);
        const ax = abs(x);
        k = smin(k, ell(x, y, z, [0, 0.18, 0.52], [0.5, 0.26, 0.45]), 0.08);
        k = smin(k, ell(ax, y, z, [0.46, 0.3, 0.55], [0.15, 0.1, 0.22]), 0.08);
        k = smin(k, ell(ax, y - ax * 0.12, z, [0.24, 0.57, 0.72], [0.24, 0.05, 0.12]), 0.07);
        k = smax(k, -ell(ax, y - ax * 0.25, z, [0.27, 0.38, 0.92], [0.175, 0.125, 0.3]), 0.03);
        k = smax(k, -ell(ax, y, z, [0.04, 0.27, 0.98], [0.05, 0.075, 0.16]), 0.02);
        if (y < 0.24 && z > 0.5 && ax < 0.36)
          k += 0.02 * exp(-((((x / 0.1 % 1 + 1) % 1 - 0.5) / 0.1) ** 2)) * step(0.24, 0.2, y);
        k = smax(k, y - 0.7, 0.06);
        return k < rock ? [above(k, y), 1] : [above(rock, y), 0];
      },
      paint: (p, m, ao, edge) => {
        if (m) {
          const socket = -ell(abs(p[0]), p[1] - abs(p[0]) * 0.25, p[2], [0.27, 0.38, 0.92], [0.185, 0.135, 0.31]), nose = -ell(abs(p[0]), p[1], p[2], [0.04, 0.27, 0.98], [0.06, 0.085, 0.17]);
          const dark = step(-0.004, 0.007, max(socket, nose));
          const k = mix(0.5, 1, ao);
          return [mix(0.9, 0.12, dark) * k, mix(0.88, 0.13, dark) * k, mix(0.68, 0.1, dark) * k * (0.8 + 0.2 * ao), 0.3];
        }
        const k = 0.35 + 0.65 * ao + edge * 0.5;
        return [0.15 * k, 0.18 * k, 0.2 * k, 0.3];
      }
    };
  }
}[element]();
const slab = (x, y, z) => max(make.slab(x, z), y - SLAB, -y);
const H = 0.0125;
const N = [181, 82, 181];
const O = [-90 * H, -H * 1.5, -90 * H];
/** Surface nets: a corner in every cell that the surface goes through. */
const mesh = (f) => {
  const [nx, ny, nz] = N, V = new Float32Array(nx * ny * nz).fill(1), at = (i, j, k) => i + nx * (j + ny * k), P = [];
  const S = 4, q = (i, j, k) => f(O[0] + i * H, O[1] + j * H, O[2] + k * H);
  for (let k = 0; k < nz; k += S)
    for (let j = 0; j < ny; j += S)
      for (let i = 0; i < nx; i += S) {
        const m = q(i + 1.5, j + 1.5, k + 1.5);
        const far = abs(m) > H * S * 1.7;
        for (let c = k; c < min(k + S, nz); c++)
          for (let b = j; b < min(j + S, ny); b++)
            for (let a = i; a < min(i + S, nx); a++)
              V[at(a, b, c)] = far ? m : q(a, b, c);
      }
  const id = new Int32Array(nx * ny * nz).fill(-1), tris = [];
  for (let k = 0; k < nz - 1; k++)
    for (let j = 0; j < ny - 1; j++)
      for (let i = 0; i < nx - 1; i++) {
        let s = [0, 0, 0], n = 0;
        const g = (a, b, c) => V[at(i + a, j + b, k + c)];
        const o = g(0, 0, 0) < 0;
        let same = true;
        for (let c = 1; c < 8; c++)
          if (g(c & 1, c >> 1 & 1, c >> 2) < 0 !== o) {
            same = false;
            break;
          }
        if (same)
          continue;
        for (let c = 0; c < 8; c++)
          for (let ax = 0; ax < 3; ax++)
            if (!(c & 1 << ax)) {
              const d = c | 1 << ax, A = [c & 1, c >> 1 & 1, c >> 2], B = [d & 1, d >> 1 & 1, d >> 2], va = g(...A), vb = g(...B);
              if (va < 0 !== vb < 0) {
                const t = va / (va - vb);
                for (let e = 0; e < 3; e++)
                  s[e] += A[e] + (B[e] - A[e]) * t;
                n++;
              }
            }
        id[at(i, j, k)] = P.length / 3;
        P.push(O[0] + (i + s[0] / n) * H, O[1] + (j + s[1] / n) * H, O[2] + (k + s[2] / n) * H);
      }
  const quad = (a, b, c, d, flip) => {
    if (min(a, b, c, d) < 0)
      return;
    flip ? tris.push(a, c, b, a, d, c) : tris.push(a, b, c, a, c, d);
  };
  for (let k = 1; k < nz - 1; k++)
    for (let j = 1; j < ny - 1; j++)
      for (let i = 1; i < nx - 1; i++) {
        const v = V[at(i, j, k)] < 0;
        if (v !== V[at(i + 1, j, k)] < 0)
          quad(id[at(i, j, k)], id[at(i, j - 1, k)], id[at(i, j - 1, k - 1)], id[at(i, j, k - 1)], v);
        if (v !== V[at(i, j + 1, k)] < 0)
          quad(id[at(i, j, k)], id[at(i, j, k - 1)], id[at(i - 1, j, k - 1)], id[at(i - 1, j, k)], v);
        if (v !== V[at(i, j, k + 1)] < 0)
          quad(id[at(i, j, k)], id[at(i - 1, j, k)], id[at(i - 1, j - 1, k)], id[at(i, j - 1, k)], v);
      }
  const NR = [], e = 0.006;
  for (let i = 0; i < P.length; i += 3) {
    const [x, y, z] = [P[i], P[i + 1], P[i + 2]];
    const g = [f(x + e, y, z) - f(x - e, y, z), f(x, y + e, z) - f(x, y - e, z), f(x, y, z + e) - f(x, y, z - e)], l = hypot(...g) || 1;
    NR.push(g[0] / l, g[1] / l, g[2] / l);
  }
  return { P, NR, tris };
};
const body = (x, y, z) => make.map(x, y, z)[0];
/** Moves the corners onto the real surface, because the grid leaves thin ridges jagged. */
const settle = (f, P, NR) => {
  for (let round = 0; round < 3; round++)
    for (let i = 0; i < P.length; i += 3) {
      const [x, y, z] = [P[i], P[i + 1], P[i + 2]], e = 0.003;
      const g = [f(x + e, y, z) - f(x - e, y, z), f(x, y + e, z) - f(x, y - e, z), f(x, y, z + e) - f(x, y, z - e)].map((v) => v / (2 * e));
      const l = hypot(...g);
      if (l < 0.2)
        continue;
      const d = clamp(f(x, y, z) / l, -0.004, 0.004);
      for (let a = 0; a < 3; a++) {
        P[i + a] -= g[a] / l * d;
        if (round === 2)
          NR[i + a] = g[a] / l;
      }
    }
};
/** Removes corners until `goal` triangles are left. The others stay exactly as they were. */
const simplify = (P, NR, C, tris, goal) => {
  const n = P.length / 3, Q = new Float64Array(n * 10), T = Int32Array.from(tris), dead = new Uint8Array(T.length / 3), around = Array.from({ length: n }, () => []);
  const cross = (a, b, c) => {
    const u = [0, 1, 2].map((k) => P[b * 3 + k] - P[a * 3 + k]), v = [0, 1, 2].map((k) => P[c * 3 + k] - P[a * 3 + k]);
    return [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
  };
  const area = new Float64Array(n);
  for (let t = 0; t < dead.length; t++) {
    const c = [T[t * 3], T[t * 3 + 1], T[t * 3 + 2]], m = cross(...c), l = hypot(...m);
    if (l < 1e-14) {
      for (const v of c)
        around[v].push(t);
      continue;
    }
    const [x, y, z] = m.map((v) => v / l), w = -(x * P[c[0] * 3] + y * P[c[0] * 3 + 1] + z * P[c[0] * 3 + 2]);
    const q = [x * x, x * y, x * z, x * w, y * y, y * z, y * w, z * z, z * w, w * w];
    for (const v of c) {
      around[v].push(t);
      area[v] += l / 6;
      for (let k = 0; k < 10; k++)
        Q[v * 10 + k] += q[k] * l / 2;
    }
  }
  const cost = (a, b) => {
    const [x, y, z] = [P[b * 3], P[b * 3 + 1], P[b * 3 + 2]], q = (k) => Q[a * 10 + k] + Q[b * 10 + k];
    const shape = q(0) * x * x + 2 * q(1) * x * y + 2 * q(2) * x * z + 2 * q(3) * x + q(4) * y * y + 2 * q(5) * y * z + 2 * q(6) * y + q(7) * z * z + 2 * q(8) * z + q(9);
    let look = 0, turn = 0;
    for (let k = 0; k < 4; k++)
      look += (C[a * 4 + k] - C[b * 4 + k]) ** 2;
    for (let k = 0; k < 3; k++)
      turn += (NR[a * 3 + k] - NR[b * 3 + k]) ** 2;
    const far = hypot(P[a * 3] - x, P[a * 3 + 1] - y, P[a * 3 + 2] - z);
    return max(shape, 0) + area[a] * (look * 0.0006 + turn * 0.00012) + 1e-7 * far * far;
  };
  const heap = [], put = (e) => {
    let i = heap.push(e) - 1;
    while (i) {
      const p = i - 1 >> 1;
      if (heap[p][0] <= e[0])
        break;
      heap[i] = heap[p];
      i = p;
    }
    heap[i] = e;
  };
  const take = () => {
    const top = heap[0], e = heap.pop();
    if (heap.length) {
      let i = 0;
      for (;; ) {
        let c = i * 2 + 1;
        if (c >= heap.length)
          break;
        if (c + 1 < heap.length && heap[c + 1][0] < heap[c][0])
          c++;
        if (heap[c][0] >= e[0])
          break;
        heap[i] = heap[c];
        i = c;
      }
      heap[i] = e;
    }
    return top;
  };
  const age = new Int32Array(n), near = (v) => new Set(around[v].filter((t) => !dead[t]).flatMap((t) => [T[t * 3], T[t * 3 + 1], T[t * 3 + 2]]).filter((o) => o !== v));
  const offer = (v) => {
    let best = null;
    for (const o of near(v)) {
      const c = cost(v, o);
      if (!best || c < best[0])
        best = [c, v, o, age[v]];
    }
    if (best)
      put(best);
  };
  for (let v = 0; v < n; v++)
    offer(v);
  let left = dead.length;
  while (left > goal && heap.length) {
    const [, a, b, when] = take();
    if (when !== age[a] || !around[a].length)
      continue;
    const mine = around[a].filter((t) => !dead[t]), theirs = near(b), shared = [...near(a)].filter((o) => theirs.has(o));
    let fine = shared.length === 2;
    for (const t of mine) {
      if (!fine)
        break;
      const c = [T[t * 3], T[t * 3 + 1], T[t * 3 + 2]];
      if (c.includes(b))
        continue;
      const m = cross(...c), k = cross(...c.map((v) => v === a ? b : v));
      if (m[0] * k[0] + m[1] * k[1] + m[2] * k[2] < 0.3 * hypot(...m) * hypot(...k))
        fine = false;
    }
    if (!fine) {
      age[a]++;
      continue;
    }
    for (const t of mine) {
      const c = [0, 1, 2].find((k) => T[t * 3 + k] === a);
      if ([0, 1, 2].some((k) => T[t * 3 + k] === b)) {
        dead[t] = 1;
        left--;
      } else {
        T[t * 3 + c] = b;
        around[b].push(t);
      }
    }
    around[a] = [];
    area[b] += area[a];
    for (let k = 0; k < 10; k++)
      Q[b * 10 + k] += Q[a * 10 + k];
    for (const v of [b, ...near(b)]) {
      age[v]++;
      offer(v);
    }
  }
  const id = new Map, out = { P: [], NR: [], C: [], tris: [] };
  for (let t = 0; t < dead.length; t++)
    if (!dead[t])
      for (let k = 0; k < 3; k++) {
        const v = T[t * 3 + k];
        if (!id.has(v)) {
          id.set(v, id.size);
          out.P.push(...P.slice(v * 3, v * 3 + 3));
          out.NR.push(...NR.slice(v * 3, v * 3 + 3));
          out.C.push(...C.slice(v * 4, v * 4 + 4));
        }
        out.tris.push(id.get(v));
      }
  return out;
};
const start = Date.now();
const parts = [body, slab].map((f, k) => {
  const { P, NR, tris } = mesh(f), C = [];
  settle(f, P, NR);
  for (let i = 0; i < P.length; i += 3) {
    const p = [P[i], P[i + 1], P[i + 2]], n = [NR[i], NR[i + 1], NR[i + 2]];
    if (k) {
      C.push(1, 1, 1, 1);
      continue;
    }
    const off = (d) => body(p[0] + n[0] * d, p[1] + n[1] * d, p[2] + n[2] * d);
    const ao = clamp(off(0.03) / 0.03 * 0.5 + off(0.09) / 0.09 * 0.5, 0, 1);
    const edge = clamp((-off(-0.03) / 0.03 < 0.8 ? 0.8 + off(-0.03) / 0.03 : 0) * 1.6, 0, 1);
    C.push(...make.paint(p, make.map(...p)[1], ao, edge).map((v) => clamp(v, 0, 1)));
  }
  return simplify(P, NR, C, tris, k ? 1500 : 26000);
});
// Saved in the binary form of glTF. How opaque a color is says how shiny it is instead.
const about = { asset: { version: "2.0", generator: "Skylauncher" }, scene: 0, scenes: [{ nodes: [0] }], nodes: [{ mesh: 0 }], meshes: [{ primitives: [] }], materials: [{ name: "Mound", pbrMetallicRoughness: {} }, { name: "Plastic", pbrMetallicRoughness: {} }], accessors: [], bufferViews: [], buffers: [] };
const chunks = [];
let size = 0;
const add = (data, componentType, type, more = {}) => {
  const bytes = Buffer.from(data.buffer), full = Buffer.alloc(Math.ceil(bytes.length / 4) * 4);
  bytes.copy(full);
  about.bufferViews.push({ buffer: 0, byteOffset: size, byteLength: bytes.length });
  about.accessors.push({ bufferView: about.bufferViews.length - 1, componentType, count: data.length / { SCALAR: 1, VEC3: 3, VEC4: 4 }[type], type, ...more });
  chunks.push(full);
  size += full.length;
  return about.accessors.length - 1;
};
for (const [k, { P, NR, C, tris }] of parts.entries()) {
  const side = (pick) => [0, 1, 2].map((a) => Math.fround(P.reduce((m, v, i) => i % 3 === a ? pick(m, v) : m, -pick(-Infinity, Infinity))));
  const attributes = { POSITION: add(new Float32Array(P), 5126, "VEC3", { min: side(min), max: side(max) }), NORMAL: add(new Float32Array(NR), 5126, "VEC3") };
  if (!k)
    attributes.COLOR_0 = add(Uint8Array.from(C, (v) => Math.round(v * 255)), 5121, "VEC4", { normalized: true });
  if (P.length / 3 > 65535)
    throw new Error("Too many corners.");
  about.meshes[0].primitives.push({ attributes, indices: add(new Uint16Array(tris), 5123, "SCALAR"), material: k });
}
about.buffers.push({ byteLength: size });
let json = Buffer.from(JSON.stringify(about));
json = Buffer.concat([json, Buffer.alloc((4 - json.length % 4) % 4, " ")]);
const words = (...n) => Buffer.from(new Uint32Array(n).buffer);
writeFileSync(new URL(`../src/assets/bases/${element}.glb`, import.meta.url), Buffer.concat([words(1179937895, 2, 28 + json.length + size, json.length, 1313821514), json, words(size, 5130562), ...chunks]));
console.log(element, ...parts.map((p) => `${p.P.length / 3} corners ${p.tris.length / 3} triangles`), ((28 + json.length + size) / 1024).toFixed(0), "KB", Date.now() - start, "ms");
