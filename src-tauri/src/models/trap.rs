//! Trap Team's traps: crystals that go into the slot of its portal. They have no bones, and
//! their shapes are the commands that the Wii's graphics chip draws them with.

use std::collections::HashMap;

use super::{
    body::{Corner, Look, Part},
    scene::Scene,
};

/// What the trap in a file looks like. It's upright, with the end that goes into the slot at
/// the bottom.
pub fn read(scene: &Scene) -> Option<Vec<Part>> {
    let info = scene.all("tfbPhysicsBody").into_iter().find_map(|body| {
        let mut parts = scene.parts(body).into_iter();
        parts.rfind(|part| scene.is(*part, "tfbBodyEntityInfo"))
    })?;
    let parts: Vec<_> = Look::all(scene, info)
        .into_iter()
        .map(|look| {
            let shape = scene.follow(look.shape + 0x10)?;
            let commands = scene.from(scene.follow(shape + 0x0C)?);
            let length = scene.number(shape + 8)? & 0x07FF_FFFF;
            let data = scene.from(scene.follow(shape + 0x14)?);
            let (corners, triangles) = draw(commands.get(..length as usize)?, data)?;
            let [red, green, blue, opacity] = look.tint.unwrap_or([1.0; 4]);
            Some(Part {
                corners,
                triangles,
                texture: look.texture(scene)?,
                tint: [red, green, blue],
                opacity,
            })
        })
        .collect::<Option<_>>()?;
    (!parts.is_empty()).then_some(parts)
}

/// Follows the commands. `data` has the values that corners refer to.
fn draw(commands: &[u8], data: &[u8]) -> Option<(Vec<Corner>, Vec<[usize; 3]>)> {
    const SET: u8 = 0x08;
    const SET_OTHERS: u8 = 0x10;
    const STRIP: u8 = 0x98;
    /// The part of a command that says which of eight formats its corners have.
    const FORMAT: u8 = 7;

    let mut settings = [0u32; 256];
    let (mut corners, mut triangles) = (Vec::new(), Vec::new());
    // Strips have many corners in common.
    let mut known = HashMap::new();
    let mut rest = Bytes(commands);
    while let Some([command]) = rest.take() {
        match command {
            // These do nothing, and fill up the end.
            0 => {}
            SET => {
                let [setting] = rest.take()?;
                settings[usize::from(setting)] = u32::from_be_bytes(rest.take()?);
            }
            SET_OTHERS => {
                let count = usize::from(u16::from_be_bytes(rest.take()?)) + 1;
                rest.skip(2 + count * 4)?;
            }
            _ if command & !FORMAT == STRIP => {
                let layout = Layout::new(&settings, command & FORMAT)?;
                let count = u16::from_be_bytes(rest.take()?);
                let strip = (0..count)
                    .map(|_| {
                        let corner = layout.corner(&mut rest, data)?;
                        let [x, y, z] = corner.position;
                        let [u, v] = corner.texture;
                        let [right, up, front] = corner.facing;
                        let key = [x, y, z, u, v, right, up, front].map(f32::to_bits);
                        Some(*known.entry(key).or_insert_with(|| {
                            corners.push(corner);
                            corners.len() - 1
                        }))
                    })
                    .collect::<Option<Vec<_>>>()?;
                for (at, triangle) in strip.array_windows().enumerate() {
                    let &[a, b, c] = triangle;
                    // A strip can repeat corners to start over.
                    if a != b && b != c && a != c {
                        // Every other triangle goes the other way around.
                        triangles.push(if at % 2 == 1 { [b, a, c] } else { [a, b, c] });
                    }
                }
            }
            _ => return None,
        }
    }
    (!triangles.is_empty()).then_some((corners, triangles))
}

/// What's left of some bytes.
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (taken, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(*taken)
    }

    fn skip(&mut self, count: usize) -> Option<()> {
        self.0 = self.0.get(count..)?;
        Some(())
    }
}

/// What a list of corners has for each of them, in this order. There's a color before the
/// place on the texture, but it's the same everywhere.
struct Layout {
    position: Value,
    facing: Value,
    /// How many bytes it takes.
    color: usize,
    texture: Value,
}

/// Where one of a corner's values is, and what its numbers are divided by.
struct Value {
    place: Place,
    scale: f32,
}

enum Place {
    Nowhere,
    /// In the list itself.
    Here,
    /// The list has its number, with one or two bytes.
    InData {
        is_long: bool,
        start: usize,
        stride: usize,
    },
}

impl Layout {
    /// `None` for anything that the traps don't use.
    fn new(settings: &[u32; 256], format: u8) -> Option<Self> {
        let bits = |from: u32, first: u32, count: u32| from >> first & ((1 << count) - 1);
        let [which, others] = [settings[0x50], settings[0x60]];
        let format = settings[0x70 + usize::from(format)];
        // Bones or other numbers in front, and a second color or texture.
        let has_more = bits(which, 0, 9) != 0 || which >> 15 != 0 || others >> 2 != 0;
        // Three numbers of two bytes, three of one byte, and two of two bytes.
        let position_and_facing = bits(format, 0, 4) == 7 && bits(format, 9, 4) == 2;
        if has_more || !position_and_facing || bits(format, 21, 4) != 7 {
            return None;
        }
        let value = |kind: u32, array: usize, shift: u32| Value {
            place: match kind {
                0 => Place::Nowhere,
                1 => Place::Here,
                _ => Place::InData {
                    is_long: kind == 3,
                    start: (settings[0xA0 + array] & 0x03FF_FFFF) as usize,
                    stride: settings[0xB0 + array] as usize,
                },
            },
            scale: (1u32 << shift) as f32,
        };
        Some(Self {
            position: value(bits(which, 9, 2), 0, bits(format, 4, 5)),
            facing: value(bits(which, 11, 2), 1, 6),
            color: match bits(which, 13, 2) {
                0 => 0,
                1 => [2, 3, 4, 2, 3, 4, 0, 0][bits(format, 14, 3) as usize],
                kind => kind as usize - 1,
            },
            texture: value(bits(others, 0, 2), 4, bits(format, 25, 5)),
        })
    }

    fn corner(&self, list: &mut Bytes, data: &[u8]) -> Option<Corner> {
        let position = self.position.read(list, data, i16::from_be_bytes)?;
        let facing = self.facing.read(list, data, i8::from_be_bytes)?;
        list.skip(self.color)?;
        Some(Corner {
            position,
            facing,
            texture: self.texture.read(list, data, i16::from_be_bytes)?,
        })
    }
}

impl Value {
    fn read<T: Into<f32>, const COUNT: usize, const SIZE: usize>(
        &self,
        list: &mut Bytes,
        data: &[u8],
        number: fn([u8; SIZE]) -> T,
    ) -> Option<[f32; COUNT]> {
        let mut from = match self.place {
            Place::Nowhere => return Some([0.0; COUNT]),
            Place::Here => {
                let here = Bytes(list.0);
                list.skip(COUNT * SIZE)?;
                here
            }
            Place::InData {
                is_long,
                start,
                stride,
            } => {
                let index = if is_long {
                    usize::from(u16::from_be_bytes(list.take()?))
                } else {
                    usize::from(u8::from_be_bytes(list.take()?))
                };
                Bytes(data.get(start.checked_add(index.checked_mul(stride)?)?..)?)
            }
        };
        let mut numbers = [0.0; COUNT];
        for it in &mut numbers {
            *it = number(from.take()?).into() / self.scale;
        }
        Some(numbers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A strip of four corners that make a square, with one of them twice. Positions are in
    /// the data, and everything else is in the list.
    fn square() -> (Vec<u8>, Vec<u8>) {
        let set = |setting: u8, value: u32| {
            let mut command = vec![0x08, setting];
            command.extend(value.to_be_bytes());
            command
        };
        let mut commands = [
            set(0x50, 0x2E00 | 0x1000),
            set(0x50, 2 << 9 | 1 << 11 | 1 << 13),
            set(0x60, 1),
            // Positions in halves, colors with two bytes, and textures in quarters.
            set(0x73, 7 | 1 << 4 | 1 << 10 | 7 << 21 | 2 << 25),
            set(0xA0, 2),
            set(0xB0, 6),
            // Settings of another part of the chip.
            vec![0x10, 0, 1, 0x10, 0x20, 9, 9, 9, 9, 9, 9, 9, 9],
            vec![0x9B, 0, 5],
        ]
        .concat();
        for corner in [0u8, 1, 2, 2, 3] {
            commands.extend([corner, 0, 0, 64, 0xAA, 0xBB, 0, corner, 0, 4]);
        }
        commands.resize(commands.len().next_multiple_of(32), 0);
        let mut data = vec![9, 9];
        for [x, y] in [[0i16, 0], [2, 0], [0, 2], [2, -2]] {
            for number in [x, y, 1] {
                data.extend(number.to_be_bytes());
            }
        }
        (commands, data)
    }

    #[test]
    fn follows_the_commands_that_draw_a_shape() {
        let (commands, data) = square();
        let (corners, triangles) = draw(&commands, &data).unwrap();
        let positions: Vec<_> = corners.iter().map(|it| it.position).collect();
        assert_eq!(
            positions,
            [
                [0.0, 0.0, 0.5],
                [1.0, 0.0, 0.5],
                [0.0, 1.0, 0.5],
                [1.0, -1.0, 0.5]
            ]
        );
        assert!(corners.iter().all(|it| it.facing == [0.0, 0.0, 1.0]));
        assert_eq!(corners[3].texture, [0.75, 1.0]);
        assert_eq!(triangles, [[0, 1, 2]]);
    }

    #[test]
    fn damaged_commands_never_crash() {
        let (commands, data) = square();
        // Without the zeros at the end.
        let used = commands.iter().rposition(|byte| *byte != 0).unwrap();
        for size in 0..used {
            assert!(draw(&commands[..size], &data).is_none(), "{size}");
        }
        assert!(draw(&commands, &data[..data.len() - 1]).is_none());
        for at in 0..commands.len() {
            for value in [0, 0x7F, 0xFF] {
                let mut damaged = commands.clone();
                damaged[at] = value;
                let _ = draw(&damaged, &data);
            }
        }
    }
}
