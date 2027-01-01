//! Draws a character as a picture, the way its figure looks on the portal.

use super::{
    body::{Corner, Part},
    space::{Point, dot, normal},
};

/// The longest side of a picture. Portals fill about half of a big window.
const SIDE: f32 = 480.0;
/// Each pixel is the average of a square with this many on every side, for smooth edges.
const FINER: usize = 3;
/// How far the figure is turned to its side, and seen from above.
const TURN: f32 = 0.3;
const FROM_ABOVE: f32 = 0.3;
/// Textures have holes where they're more see-through than this.
pub const HOLE: f32 = 0.4;

pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// Red, green, blue and opacity.
    pub pixels: Vec<u8>,
}

/// `None` if there's nothing to see.
pub fn draw(parts: &[Part]) -> Option<Picture> {
    let (low, high) = bounds(parts)?;
    let scale = SIDE / (high[0] - low[0]).max(high[1] - low[1]);
    if !scale.is_finite() {
        return None;
    }
    let size = |axis: usize| ((high[axis] - low[axis]) * scale).ceil().max(1.0) as usize;
    let mut canvas = Canvas::new(size(0) * FINER, size(1) * FINER);
    let scale = scale * FINER as f32;
    for part in parts {
        for triangle in &part.triangles {
            canvas.triangle(
                triangle.map(|corner| {
                    let corner = part.corners[corner];
                    let [x, y, z] = seen(corner.position);
                    Corner {
                        position: [(x - low[0]) * scale, (high[1] - y) * scale, z],
                        facing: seen(corner.facing),
                        ..corner
                    }
                }),
                part,
            );
        }
    }
    Some(canvas.finish())
}

/// Turns a point to how it's seen. The third number is how close it is.
fn seen([x, y, z]: Point) -> Point {
    let (sin, cos) = TURN.sin_cos();
    let (x, z) = (cos * x + sin * z, cos * z - sin * x);
    let (sin, cos) = FROM_ABOVE.sin_cos();
    [x, cos * y - sin * z, sin * y + cos * z]
}

fn bounds(parts: &[Part]) -> Option<(Point, Point)> {
    let mut points = parts.iter().flat_map(|part| {
        let corners = part.triangles.iter().flatten();
        corners.map(|corner| seen(part.corners[*corner].position))
    });
    let first = points.next()?;
    Some(points.fold((first, first), |(low, high), point| {
        (
            std::array::from_fn(|i| low[i].min(point[i])),
            std::array::from_fn(|i| high[i].max(point[i])),
        )
    }))
}

struct Canvas {
    width: usize,
    height: usize,
    /// How close the closest thing is so far.
    depth: Vec<f32>,
    /// From 0 to 1, or `None` where nothing is.
    colors: Vec<Option<[f32; 3]>>,
}

impl Canvas {
    fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            depth: vec![f32::NEG_INFINITY; width * height],
            colors: vec![None; width * height],
        }
    }

    fn triangle(&mut self, corners: [Corner; 3], part: &Part) {
        let [a, b, c] = corners.map(|corner| corner.position);
        // Twice the size of the triangle with these corners, or less than none if they go
        // the other way around.
        let area = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        };
        let flat = |point: Point| [point[0], point[1]];
        let whole = area(flat(a), flat(b), flat(c));
        if whole == 0.0 || !whole.is_finite() {
            return;
        }
        let range = |axis: usize, size: usize| {
            let low = a[axis].min(b[axis]).min(c[axis]).floor().max(0.0) as usize;
            let high = a[axis].max(b[axis]).max(c[axis]).ceil().max(0.0) as usize;
            low..high.min(size)
        };
        for y in range(1, self.height) {
            for x in range(0, self.width) {
                let point = [x as f32 + 0.5, y as f32 + 0.5];
                let shares = [
                    area(point, flat(b), flat(c)) / whole,
                    area(flat(a), point, flat(c)) / whole,
                    area(flat(a), flat(b), point) / whole,
                ];
                if shares.iter().any(|share| *share < 0.0) {
                    continue;
                }
                let mix = |value: fn(&Corner, usize) -> f32, at: usize| {
                    corners
                        .iter()
                        .zip(shares)
                        .map(|(corner, share)| value(corner, at) * share)
                        .sum::<f32>()
                };
                let depth = mix(|corner, at| corner.position[at], 2);
                let at = y * self.width + x;
                if depth <= self.depth[at] {
                    continue;
                }
                let texture = |at| mix(|corner, at| corner.texture[at], at);
                let [red, green, blue, opacity] = part.texture.at(texture(0), texture(1));
                if opacity < HOLE {
                    continue;
                }
                let facing = std::array::from_fn(|at| mix(|corner, at| corner.facing[at], at));
                self.depth[at] = depth;
                self.colors[at] = Some(if part.opacity < 1.0 {
                    crystal(part.tint, facing)
                } else {
                    let light = light(facing);
                    [
                        red * part.tint[0] * light,
                        green * part.tint[1] * light,
                        blue * part.tint[2] * light,
                    ]
                });
            }
        }
    }

    /// Makes one pixel of each square.
    fn finish(self) -> Picture {
        let (width, height) = (self.width / FINER, self.height / FINER);
        let mut pixels = Vec::with_capacity(width * height * 4);
        for y in 0..height {
            for x in 0..width {
                let square = (0..FINER * FINER).filter_map(|at| {
                    let (x, y) = (x * FINER + at % FINER, y * FINER + at / FINER);
                    self.colors[y * self.width + x]
                });
                let (count, sum) = square.fold((0, [0.0; 3]), |(count, sum), color| {
                    (
                        count + 1,
                        std::array::from_fn(|i| sum[i] + color[i].min(1.0)),
                    )
                });
                let part =
                    |sum: f32, count: usize| (sum / count.max(1) as f32 * 255.0).round() as u8;
                pixels.extend(sum.map(|sum| part(sum, count)));
                pixels.push(part(count as f32, FINER * FINER));
            }
        }
        Picture {
            width,
            height,
            pixels,
        }
    }
}

/// Where the light comes from: the upper left.
const SUN: Point = [-0.45, 0.8, 0.65];

/// To the eye, also for the inside of a cape or a hat.
fn to_eye(facing: Point) -> Point {
    let facing = normal(facing);
    if facing[2] < 0.0 {
        facing.map(|it| -it)
    } else {
        facing
    }
}

/// How bright a surface is. Edges shine a bit.
fn light(facing: Point) -> f32 {
    let facing = to_eye(facing);
    let from_light = dot(facing, normal(SUN)).max(0.0);
    let edge = (1.0 - facing[2]).powi(3);
    (0.6 + 0.6 * from_light + 0.25 * edge) * 1.1
}

/// What the crystal of a trap looks like, as in `src/lib/portal-scene.ts`: light that comes
/// in at the upper left comes out at the other side. Its texture is only gray.
fn crystal(color: [f32; 3], facing: Point) -> [f32; 3] {
    let facing = to_eye(facing);
    let sun = normal(SUN);
    let from_light = dot(facing, sun).max(0.0);
    let leaving = dot(facing, normal([0.5, -0.55, 0.5])).max(0.0);
    let edge = (1.0 - facing[2]).powi(2);
    let gleam = dot(facing, normal([sun[0], sun[1], sun[2] + 1.0]))
        .max(0.0)
        .powi(70);
    let most = color.into_iter().fold(0.01, f32::max);
    color.map(|part| {
        let deep = part * (part / most * 0.55 + 0.45);
        let pale = part * 0.65 + 0.35;
        deep * (0.42 + 0.62 * from_light + 0.9 * leaving * leaving)
            + pale * edge * 0.4
            + gleam * 0.8
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::texture::Texture;

    /// A square that faces the front, as high as it's wide.
    fn square(color: u16, side: f32, z: f32, tint: [f32; 3]) -> Part {
        let part = [&color.to_be_bytes()[..], &[0; 6]].concat();
        let corner = |x: f32, y: f32| Corner {
            position: [x * side, y * side, z],
            facing: [0.0, 0.0, 1.0],
            texture: [0.5, 0.5],
        };
        Part {
            corners: vec![
                corner(-1.0, 0.0),
                corner(1.0, 0.0),
                corner(1.0, 2.0),
                corner(-1.0, 2.0),
            ],
            triangles: vec![[0, 1, 2], [0, 3, 2]],
            texture: Texture::new(&part.repeat(4), 8, 8).unwrap(),
            tint,
            opacity: 1.0,
        }
    }

    #[test]
    fn closer_parts_cover_others_and_the_rest_is_see_through() {
        let picture = draw(&[
            square(0xF800, 0.5, 1.0, [1.0; 3]),
            square(0xFFFF, 1.0, 0.0, [0.0, 0.5, 1.0]),
        ])
        .unwrap();
        assert_eq!(picture.width.max(picture.height), 480);
        assert_eq!(picture.pixels.len(), picture.width * picture.height * 4);
        let pixel = |x: usize, y: usize| {
            let at = (y * picture.width + x) * 4;
            <[u8; 4]>::try_from(&picture.pixels[at..at + 4]).unwrap()
        };
        let [red, green, blue, opacity] = pixel(picture.width / 2, picture.height * 3 / 4);
        assert!(red > 200 && green == 0 && blue == 0 && opacity == 255);
        let [red, green, blue, opacity] = pixel(picture.width / 2, picture.height / 5);
        assert!(red == 0 && green > 100 && blue > green && opacity == 255);
        // The smaller square is closer, so from above it sticks out at the bottom.
        assert_eq!(pixel(2, picture.height - 1)[3], 0);
    }

    #[test]
    fn crystal_has_its_own_color_and_shines_toward_the_light() {
        let glass = Part {
            opacity: 0.5,
            ..square(0x0000, 1.0, 0.0, [0.1, 0.2, 0.9])
        };
        let picture = draw(&[glass]).unwrap();
        let at = (picture.height / 2 * picture.width + picture.width / 2) * 4;
        let [red, green, blue, opacity] = picture.pixels[at..at + 4] else {
            panic!("a pixel has four parts");
        };
        assert!(red < green && green < blue && blue > 120 && opacity == 255);

        let sun = normal(SUN);
        let shine = crystal([0.1, 0.2, 0.9], [sun[0], sun[1], sun[2] + 1.0]);
        assert!(shine.iter().all(|part| *part > 0.8), "{shine:?}");
    }

    #[test]
    fn nothing_makes_no_picture() {
        assert!(draw(&[]).is_none());
        let mut flat = square(0xF800, 1.0, 0.0, [1.0; 3]);
        flat.corners
            .iter_mut()
            .for_each(|corner| corner.position = [0.0; 3]);
        assert!(draw(&[flat]).is_none());
    }
}
