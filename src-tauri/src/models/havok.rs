//! Skeletons and poses, in the format of Havok's physics library that the games use.

use std::collections::{BTreeMap, HashMap};

use super::space::Place;

const MAX_BONES: usize = 1000;

/// A Havok file, which is a copy of the console's memory like the games' own.
struct File<'a> {
    data: &'a [u8],
    /// Where the objects start, and the places in it that the rest is counted from.
    base: usize,
    /// Where each pointer leads.
    pointers: HashMap<usize, usize>,
    /// The type of every object, by where it is.
    objects: BTreeMap<usize, &'a [u8]>,
}

impl<'a> File<'a> {
    fn new(data: &'a [u8]) -> Option<Self> {
        if !data.starts_with(&[0x57, 0xE0, 0xE0, 0x57]) {
            return None;
        }
        let number = |at: usize| Some(u32::from_be_bytes(*data.get(at..)?.first_chunk()?));
        let part = |section: usize, part: usize| Some(number(section + 0x14 + part * 4)? as usize);
        // The headers of the sections aren't equally long in every version.
        let section = |name: &[u8]| {
            (0x40..0x180)
                .step_by(0x10)
                .find(|at| data.get(*at..).is_some_and(|it| it.starts_with(name)))
        };
        let names = part(section(b"__classnames__\0")?, 0)?;
        let objects = section(b"__data__\0")?;
        let base = part(objects, 0)?;
        let place = |index| base.checked_add(part(objects, index)?);
        let (pointers, others, types, end) = (place(1)?, place(2)?, place(3)?, place(4)?);

        let pointers = data
            .get(pointers..others)?
            .as_chunks::<8>()
            .0
            .iter()
            .map(|pair| {
                let part = |at| u32::from_be_bytes(*pair[at..].first_chunk().unwrap_or(&[0; 4]));
                (part(0) as usize, part(4) as usize)
            })
            .collect();
        let objects = data
            .get(types..end)?
            .as_chunks::<12>()
            .0
            .iter()
            .filter_map(|entry| {
                let part = |at| u32::from_be_bytes(*entry[at..].first_chunk().unwrap_or(&[0; 4]));
                // Unused entries at the end are filled up.
                (part(0) != u32::MAX)
                    .then(|| Some((part(0) as usize, text(data, names + part(8) as usize)?)))
            })
            .collect::<Option<_>>()?;
        Some(Self {
            data,
            base,
            pointers,
            objects,
        })
    }

    fn find(&self, kind: &str) -> Option<usize> {
        self.objects
            .iter()
            .find(|(_, its)| **its == kind.as_bytes())
            .map(|(object, _)| *object)
    }

    /// Everything from a place on, counted from the start of the objects.
    fn from(&self, at: usize) -> Option<&'a [u8]> {
        self.data.get(self.base.checked_add(at)?..)
    }

    fn number(&self, at: usize) -> Option<u32> {
        Some(u32::from_be_bytes(*self.from(at)?.first_chunk()?))
    }

    fn follow(&self, at: usize) -> Option<usize> {
        self.pointers.get(&at).copied()
    }

    fn shorts(&self, at: usize, count: usize) -> Option<Vec<i16>> {
        let data = self.from(at)?.get(..count * 2)?;
        Some(
            data.as_chunks()
                .0
                .iter()
                .map(|it| i16::from_be_bytes(*it))
                .collect(),
        )
    }

    fn decimals<const N: usize>(&self, at: usize) -> Option<[f32; N]> {
        decimals(self.from(at)?, f32::from_be_bytes)
    }
}

fn text(data: &[u8], at: usize) -> Option<&[u8]> {
    let text = data.get(at..)?;
    text.get(..text.iter().position(|byte| *byte == 0)?)
}

fn decimals<const N: usize>(data: &[u8], read: fn([u8; 4]) -> f32) -> Option<[f32; N]> {
    let mut decimals = [0.0; N];
    for (decimal, bytes) in decimals.iter_mut().zip(data.get(..N * 4)?.as_chunks().0) {
        *decimal = read(*bytes);
    }
    decimals.iter().all(|it| it.is_finite()).then_some(decimals)
}

pub struct Bone {
    pub name: String,
    /// The bone it's attached to, which always comes before it.
    pub parent: Option<usize>,
    /// Where it is if the pose doesn't say.
    pub rest: Place,
}

pub fn skeleton(data: &[u8]) -> Option<Vec<Bone>> {
    let file = File::new(data)?;
    let skeleton = file.find("hkaSkeleton")?;
    let count = file.number(skeleton + 0x10)? as usize;
    if count > MAX_BONES {
        return None;
    }
    let parents = file.shorts(file.follow(skeleton + 0x0C)?, count)?;
    let names = file.follow(skeleton + 0x18)?;
    let rest = file.follow(skeleton + 0x24)?;
    parents
        .into_iter()
        .enumerate()
        .map(|(bone, parent)| {
            let name = text(file.data, file.base + file.follow(names + bone * 8)?)?;
            let parent = usize::try_from(parent).ok();
            Some(Bone {
                name: String::from_utf8_lossy(name).into_owned(),
                parent: match parent {
                    Some(parent) if parent >= bone => return None,
                    parent => parent,
                },
                rest: Place {
                    position: file.decimals(rest + bone * 48)?,
                    turn: file.decimals(rest + bone * 48 + 16)?,
                    size: file.decimals(rest + bone * 48 + 32)?,
                },
            })
        })
        .collect()
}

/// How an animation starts: which bones it moves, and where they are. `None` if it's for
/// a skeleton that doesn't have `bones` bones, or in a format that's not supported.
pub fn first_pose(data: &[u8], bones: usize) -> Option<Vec<(usize, Place)>> {
    let file = File::new(data)?;
    let animation = file.find("hkaSplineCompressedAnimation")?;
    let tracks = file.number(animation + 0x10)? as usize;
    if tracks > MAX_BONES {
        return None;
    }
    let targets = match file.find("hkaAnimationBinding") {
        Some(binding) => bone_map(&file, binding, animation, tracks),
        None => None,
    };
    // Without a list, every bone has its own track. With one, some may stay as they are.
    let targets = match targets {
        Some(targets) if tracks * 10 > bones * 7 && targets.iter().all(|it| *it < bones) => targets,
        _ if tracks == bones => (0..tracks).collect(),
        _ => return None,
    };

    // The animation is in blocks, and the pose is at the start of the first one.
    let block =
        file.follow(animation + 0x74)? + file.number(file.follow(animation + 0x44)?)? as usize;
    let header = file.number(animation + 0x34)? as usize;
    let mut track = Tracks {
        data: file.from(block)?,
        at: header.next_multiple_of(4),
    };
    targets
        .into_iter()
        .enumerate()
        .map(|(number, bone)| {
            let kinds = track.data.get(number * 4..)?.first_chunk()?;
            Some((bone, track.next(*kinds)?))
        })
        .collect()
}

/// Which bone each track moves.
fn bone_map(file: &File, binding: usize, animation: usize, tracks: usize) -> Option<Vec<usize>> {
    (0..0x30)
        .step_by(4)
        .map(|at| binding + at)
        .filter(|at| file.number(at + 4) == Some(tracks as u32))
        .filter_map(|at| file.follow(at))
        .find(|target| *target != animation)
        .and_then(|target| file.shorts(target, tracks))?
        .into_iter()
        .map(|bone| usize::try_from(bone).ok())
        .collect()
}

/// Reads tracks one after another. Unlike the rest, their lowest byte comes first. A value
/// either stays the same, or changes along a curve that starts at its first point. Only
/// the start is needed here.
struct Tracks<'a> {
    data: &'a [u8],
    at: usize,
}

impl Tracks<'_> {
    fn next(&mut self, [formats, position, turn, size]: [u8; 4]) -> Option<Place> {
        Some(Place {
            position: self.point(position, formats & 3, 0.0)?,
            turn: self.turn(turn, formats >> 2 & 15)?,
            size: self.point(size, formats >> 6, 1.0)?,
        })
    }

    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let bytes = self.data.get(self.at..)?.first_chunk()?;
        self.at += N;
        Some(*bytes)
    }

    fn decimal(&mut self) -> Option<f32> {
        self.take()
            .map(f32::from_le_bytes)
            .filter(|it| it.is_finite())
    }

    fn align(&mut self, to: usize) {
        self.at = self.at.next_multiple_of(to);
    }

    /// Skips the timing of a curve, and says how many points it has.
    fn curve(&mut self) -> Option<usize> {
        let last = usize::from(u16::from_le_bytes(self.take()?));
        let [degree] = self.take()?;
        self.at += last + usize::from(degree) + 2;
        Some(last + 1)
    }

    fn point(&mut self, kinds: u8, format: u8, otherwise: f32) -> Option<[f32; 3]> {
        let changes = |axis: usize| kinds >> (4 + axis) & 1 == 1;
        let is_set = |axis: usize| kinds >> axis & 1 == 1;
        let mut point = [otherwise; 3];
        if kinds & 0x70 == 0 {
            for (axis, value) in point.iter_mut().enumerate() {
                if is_set(axis) {
                    *value = self.decimal()?;
                }
            }
        } else {
            let points = self.curve()?;
            self.align(4);
            let mut ranges = [None; 3];
            for axis in 0..3 {
                if changes(axis) {
                    ranges[axis] = Some((self.decimal()?, self.decimal()?));
                } else if is_set(axis) {
                    point[axis] = self.decimal()?;
                }
            }
            let start = self.at;
            for (value, range) in point.iter_mut().zip(ranges) {
                let Some((low, high)) = range else { continue };
                let share = match format {
                    0 => f32::from(self.take::<1>()?[0]) / 255.0,
                    1 => f32::from(u16::from_le_bytes(self.take()?)) / 65535.0,
                    _ => return None,
                };
                *value = low + (high - low) * share;
            }
            self.at = start + (self.at - start) * points;
        }
        self.align(4);
        Some(point)
    }

    fn turn(&mut self, kinds: u8, format: u8) -> Option<[f32; 4]> {
        let mut turn = [0.0, 0.0, 0.0, 1.0];
        let alignment = match format {
            0 | 5 => 4,
            1 => 1,
            2 => 2,
            _ => return (kinds == 0).then_some(turn),
        };
        if kinds != 0 {
            let points = if kinds & 0xF0 == 0 { 1 } else { self.curve()? };
            self.align(alignment);
            let start = self.at;
            turn = match format {
                0 => polar(u32::from_le_bytes(self.take()?)),
                1 => {
                    let [a, b, c, d, e] = self.take()?;
                    let packed = u64::from_le_bytes([a, b, c, d, e, 0, 0, 0]);
                    let part =
                        |at: u64| ((packed >> (12 * at) & 0xFFF) as f32 - 2047.0) * 0.000_345_436;
                    let missing = (packed >> 36 & 3) as usize;
                    with_missing([part(0), part(1), part(2)], missing, packed >> 38 & 1 == 1)
                }
                2 => {
                    let parts: [u16; 3] = [
                        u16::from_le_bytes(self.take()?),
                        u16::from_le_bytes(self.take()?),
                        u16::from_le_bytes(self.take()?),
                    ];
                    let missing = parts[1] >> 14 & 2 | parts[0] >> 15;
                    with_missing(
                        parts.map(|part| (f32::from(part & 0x7FFF) - 16383.0) * 0.000_043_161),
                        missing.into(),
                        parts[2] >> 15 == 1,
                    )
                }
                _ => decimals(&self.take::<16>()?, f32::from_le_bytes)?,
            };
            self.at = start + (self.at - start) * points;
        }
        self.align(4);
        Some(turn)
    }
}

/// The parts of a turn have a length of one together, so files leave out the biggest.
fn with_missing(parts: [f32; 3], missing: usize, negative: bool) -> [f32; 4] {
    let rest = (1.0 - parts.iter().map(|it| it * it).sum::<f32>())
        .max(0.0)
        .sqrt();
    let rest = if negative { -rest } else { rest };
    let mut others = parts.into_iter();
    std::array::from_fn(|at| {
        if at == missing {
            rest
        } else {
            others.next().unwrap_or(0.0)
        }
    })
}

/// A turn as a direction on a spiral, and the real part.
fn polar(packed: u32) -> [f32; 4] {
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};
    let real = 1.0 - ((packed >> 18 & 1023) as f32 / 1023.0).powi(2);
    let spiral = (packed & 0x3_FFFF) as f32;
    let ring = spiral.sqrt().floor();
    let around = if ring > 0.0 {
        FRAC_PI_4 * (spiral - ring * ring) / ring
    } else {
        0.0
    };
    let down = FRAC_PI_2 / 511.0 * ring;
    let length = (1.0 - real * real).max(0.0).sqrt();
    let turn = [
        down.sin() * around.cos() * length,
        down.sin() * around.sin() * length,
        down.cos() * length,
        real,
    ];
    std::array::from_fn(|at| {
        if packed >> (28 + at) & 1 == 1 {
            -turn[at]
        } else {
            turn[at]
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_close<const N: usize>(a: [f32; N], b: [f32; N]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.002)
    }

    #[test]
    fn every_way_to_pack_no_turn_gives_no_turn() {
        assert!(is_close(polar(0), [0.0, 0.0, 0.0, 1.0]));
        assert!(is_close(
            with_missing([0.0; 3], 3, false),
            [0.0, 0.0, 0.0, 1.0]
        ));
        assert!(is_close(
            with_missing([0.6, 0.0, 0.0], 1, true),
            [0.6, -0.8, 0.0, 0.0]
        ));
        let mut small = Tracks {
            data: &[0xFF, 0xF7, 0x7F, 0xFF, 0x37, 0, 0, 0],
            at: 0,
        };
        assert!(is_close(small.turn(1, 1).unwrap(), [0.0, 0.0, 0.0, 1.0]));
        assert_eq!(small.at, 8);
    }

    #[test]
    fn a_track_starts_with_the_first_point_of_its_curves() {
        let mut data = Vec::new();
        // A curve with two points, along the first axis, from 10 to 20.
        data.extend(1u16.to_le_bytes());
        data.push(1);
        data.extend([0; 4]);
        data.push(0);
        data.extend(10f32.to_le_bytes());
        data.extend(20f32.to_le_bytes());
        // The third axis always has the same value.
        data.extend(7f32.to_le_bytes());
        data.extend([51, 255, 0, 0]);
        data.extend(2f32.to_le_bytes());
        let mut track = Tracks { data: &data, at: 0 };
        let place = track.next([0, 0b1_0100, 0, 0b1]).unwrap();
        assert!(is_close(place.position, [12.0, 0.0, 7.0]));
        assert_eq!(place.turn, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(place.size, [2.0, 1.0, 1.0]);
        assert_eq!(track.at, data.len());
        assert!(track.next([0, 1, 0, 0]).is_none());
    }

    #[test]
    fn other_data_has_no_skeleton_and_no_pose() {
        for data in [&b""[..], b"text", &[0x57, 0xE0, 0xE0, 0x57], &[0x57; 0x200]] {
            assert!(skeleton(data).is_none());
            assert!(first_pose(data, 1).is_none());
        }
    }
}
