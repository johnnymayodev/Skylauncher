//! The games' files with characters. They're a copy of the console's memory: objects that
//! point to each other, with lists of which types there are and where the pointers are.
//!
//! Every read is checked, so a damaged file gives `None` and never a crash.

use std::collections::{BTreeMap, HashSet};

/// How deep lists of lists can go, in case a damaged file has a loop.
const MAX_LISTS: usize = 6;

pub struct Scene {
    data: Vec<u8>,
    pub version: u32,
    /// Where each part of the file starts.
    sections: Vec<usize>,
    types: Vec<String>,
    /// How long the objects of each type are.
    sizes: Vec<usize>,
    /// The type of every object, by where it is.
    objects: BTreeMap<usize, usize>,
    /// Where the pointers are.
    pointers: HashSet<usize>,
    /// Where the big parts are, such as pictures and shapes, and how long they are.
    blobs: Vec<(usize, usize)>,
}

/// One of the file's lists, by a number in older files and by letters in newer ones.
struct List {
    key: [u8; 4],
    count: usize,
    start: usize,
    end: usize,
}

impl Scene {
    pub fn new(data: Vec<u8>) -> Option<Self> {
        let mut scene = Self {
            version: 0,
            sections: Vec::new(),
            types: Vec::new(),
            sizes: Vec::new(),
            objects: BTreeMap::new(),
            pointers: HashSet::new(),
            blobs: Vec::new(),
            data,
        };
        if !scene.data.starts_with(b"IGZ\x01") {
            return None;
        }
        scene.version = scene.number(4)?;
        let table = match scene.version {
            // Spyro's Adventure and Giants.
            5 | 6 => 0x10,
            // Trap Team.
            8 => 0x18,
            _ => return None,
        };
        scene.sections = (0..32)
            .map_while(|section| scene.number(table + section * 16).filter(|it| *it > 0))
            .map(|start| start as usize)
            .collect();
        let lists = scene.lists()?;
        let list = |number: u32, letters: &[u8; 4]| {
            lists
                .iter()
                .find(|list| list.key == number.to_be_bytes() || list.key == *letters)
        };

        scene.types = scene.texts(list(0, b"TEMT")?)?;
        let sizes = list(12, b"ZSTM")?;
        scene.sizes = (0..scene.types.len())
            .map(|at| scene.number(sizes.start + at * 4).map(|size| size as usize))
            .collect::<Option<_>>()?;
        for place in scene.places(list(5, b"BTVR")?)? {
            let object = scene.pointer(place)?;
            let kind = scene.number(object)? as usize;
            scene.objects.insert(object, kind);
        }
        scene.pointers = scene
            .places(list(6, b"SFOR")?)?
            .into_iter()
            .filter_map(|place| scene.pointer(place))
            .collect();
        let blobs = list(10, b"NHMT")?;
        scene.blobs = (0..blobs.count.min(blobs.end.saturating_sub(blobs.start) / 8))
            .map(|at| {
                let size = scene.number(blobs.start + at * 8)? & 0x07FF_FFFF;
                let start = scene.number(blobs.start + at * 8 + 4)?;
                Some((scene.pointer(start)?, size as usize))
            })
            .collect::<Option<_>>()?;
        Some(scene)
    }

    fn lists(&self) -> Option<Vec<List>> {
        let start = *self.sections.first()?;
        let older = self.version <= 6;
        let (count, mut at) = if older {
            (self.number(start + 0x10)?, start + 0x1C)
        } else {
            (self.number(0x10)?, start)
        };
        // Older files have two more numbers in each header.
        let numbers = if older { 12 } else { 4 };
        (0..count.min(64))
            .map(|_| {
                let part = |part: usize| Some(self.number(at + numbers + part * 4)? as usize);
                let (count, length, start) = (part(0)?, part(1)?, part(2)?);
                let list = List {
                    key: *self.data.get(at..)?.first_chunk()?,
                    count,
                    start: at.checked_add(start)?,
                    end: at.checked_add(length)?,
                };
                at = list.end;
                Some(list)
            })
            .collect()
    }

    fn texts(&self, list: &List) -> Option<Vec<String>> {
        let data = self.data.get(list.start..list.end)?;
        let mut at = 0;
        (0..list.count)
            .map(|_| {
                let text = data.get(at..)?;
                let length = text.iter().position(|byte| *byte == 0)?;
                at += length + 1;
                if self.version > 7 {
                    at = at.next_multiple_of(2);
                }
                Some(String::from_utf8_lossy(&text[..length]).into_owned())
            })
            .collect()
    }

    /// Places in the file, as the distance from one to the next. Each is in groups of three
    /// bits, with a fourth that says whether there's more.
    fn places(&self, list: &List) -> Option<Vec<u32>> {
        let data = self.data.get(list.start..list.end)?;
        let mut halves = data.iter().flat_map(|byte| [byte & 15, byte >> 4]);
        let mut place = 0u32;
        (0..list.count)
            .map(|_| {
                let (mut distance, mut shift) = (0u32, 0);
                loop {
                    let half = u32::from(halves.next()?);
                    distance |= (half & 7).checked_shl(shift)?;
                    shift += 3;
                    if half & 8 == 0 {
                        break;
                    }
                }
                place = place.checked_add(distance.checked_mul(4)?.checked_add(4)?)?;
                Some(place)
            })
            .collect()
    }

    /// Turns a pointer from the file into a place in it.
    fn pointer(&self, pointer: u32) -> Option<usize> {
        let shift = if self.version <= 6 { 24 } else { 27 };
        let section = self.sections.get((pointer >> shift) as usize + 1)?;
        section.checked_add((pointer & ((1 << shift) - 1)) as usize)
    }

    pub fn bytes<const N: usize>(&self, at: usize) -> Option<[u8; N]> {
        self.data.get(at..)?.first_chunk().copied()
    }

    pub fn number(&self, at: usize) -> Option<u32> {
        self.bytes(at).map(u32::from_be_bytes)
    }

    pub fn short(&self, at: usize) -> Option<u16> {
        self.bytes(at).map(u16::from_be_bytes)
    }

    pub fn decimals<const N: usize>(&self, at: usize) -> Option<[f32; N]> {
        let mut decimals = [0.0; N];
        for (index, decimal) in decimals.iter_mut().enumerate() {
            *decimal = self.bytes(at + index * 4).map(f32::from_be_bytes)?;
        }
        decimals.iter().all(|it| it.is_finite()).then_some(decimals)
    }

    /// What the pointer at `at` points to.
    pub fn follow(&self, at: usize) -> Option<usize> {
        self.number(at)
            .filter(|pointer| *pointer != 0)
            .and_then(|pointer| self.pointer(pointer))
    }

    /// A size with a pointer after it, as `at` has them.
    pub fn sized(&self, at: usize) -> Option<&[u8]> {
        let size = self.number(at)? & 0x00FF_FFFF;
        self.data.get(self.follow(at + 4)?..)?.get(..size as usize)
    }

    /// The pointers in a list object, some of which may lead nowhere.
    pub fn list(&self, object: usize, pointer: usize) -> Option<Vec<Option<usize>>> {
        let count = self.number(object + 8)? as usize;
        if count == 0 {
            return Some(Vec::new());
        }
        let start = self.follow(object + pointer)?;
        self.data.get(start..)?.get(..count.checked_mul(4)?)?;
        Some((0..count).map(|at| self.follow(start + at * 4)).collect())
    }

    /// The name of an object, if it's of a type that has one.
    pub fn name(&self, object: usize) -> Option<&str> {
        self.text_of(object + 8)
    }

    /// The text that the pointer at `at` points to.
    pub fn text_of(&self, at: usize) -> Option<&str> {
        self.text(self.follow(at)?)
    }

    fn text(&self, at: usize) -> Option<&str> {
        let text = self.data.get(at..)?;
        std::str::from_utf8(&text[..text.iter().position(|byte| *byte == 0)?]).ok()
    }

    /// One of the big parts, which goes on to the end of the file. `None` for those that
    /// the file mentions but doesn't have.
    pub fn blob(&self, number: usize) -> Option<(usize, usize)> {
        self.blobs.get(number).copied()
    }

    pub fn from(&self, at: usize) -> &[u8] {
        self.data.get(at..).unwrap_or_default()
    }

    pub fn is(&self, object: usize, kind: &str) -> bool {
        self.objects
            .get(&object)
            .and_then(|its| self.types.get(*its))
            .is_some_and(|its| its == kind)
    }

    /// Every object of a type, in the file's order.
    pub fn all(&self, kind: &str) -> Vec<usize> {
        let kind = self.types.iter().position(|its| its == kind);
        self.objects
            .iter()
            .filter(|(_, its)| Some(**its) == kind)
            .map(|(object, _)| *object)
            .collect()
    }

    /// The objects that an object points to, also through lists.
    pub fn parts(&self, object: usize) -> Vec<usize> {
        let size = self.objects.get(&object).and_then(|it| self.sizes.get(*it));
        let mut found = Vec::new();
        self.add_parts(object, size.copied().unwrap_or(0), MAX_LISTS, &mut found);
        found
    }

    fn add_parts(&self, start: usize, size: usize, depth: usize, found: &mut Vec<usize>) {
        let end = start.saturating_add(size).min(self.data.len());
        for at in (start..end).step_by(4) {
            if !self.pointers.contains(&at) {
                continue;
            }
            let Some(target) = self.follow(at) else {
                continue;
            };
            if self.objects.contains_key(&target) {
                found.push(target);
            } else if depth > 0
                && let Some(size) = at.checked_sub(4).and_then(|at| self.number(at))
                && size & 0x07FF_FFFF < 0x20000
            {
                self.add_parts(target, (size & 0x07FF_FFFF) as usize, depth - 1, found);
            }
        }
    }

    /// The objects of a type that can be reached from another object, the closest to the
    /// start of the file's lists first. It doesn't look inside the ones it finds.
    pub fn under(&self, object: usize, kind: &str) -> Vec<usize> {
        let mut found = Vec::new();
        let mut seen = HashSet::new();
        let mut waiting = self.parts(object);
        waiting.reverse();
        while let Some(object) = waiting.pop() {
            if !seen.insert(object) {
                continue;
            }
            if self.is(object, kind) {
                found.push(object);
            } else {
                waiting.extend(self.parts(object).into_iter().rev());
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(data: &mut Vec<u8>, at: usize, numbers: &[u32]) {
        data.resize(data.len().max(at + numbers.len() * 4), 0);
        for (number, place) in numbers.iter().zip(data[at..].as_chunks_mut().0) {
            *place = number.to_be_bytes();
        }
    }

    /// Two objects of 16 bytes: a box called "red" that points to a ball.
    fn file() -> Vec<u8> {
        const LISTS: usize = 0x100;
        const OBJECTS: usize = 0x300;
        let mut data = b"IGZ\x01\0\0\0\x05".to_vec();
        set(&mut data, 0x10, &[LISTS as u32]);
        set(&mut data, 0x20, &[OBJECTS as u32]);
        set(&mut data, LISTS + 0x10, &[5]);
        let mut at = LISTS + 0x1C;
        for (key, count, contents) in [
            (0u32, 2, &b"Box\0Ball\0\0\0\0"[..]),
            (12, 2, &[0, 0, 0, 16, 0, 0, 0, 16]),
            // The places 0x10 and 0x20 have objects, as distances of 3 and 3.
            (5, 2, &[0x33, 0, 0, 0]),
            // The places 0x18 and 0x1C have pointers, as distances of 5 and 0.
            (6, 2, &[0x05, 0, 0, 0]),
            (10, 0, &[]),
        ] {
            let length = 24 + contents.len();
            set(&mut data, at, &[key, 0, 0, count, length as u32, 24]);
            data.extend(contents);
            at += length;
        }
        set(&mut data, OBJECTS + 0x10, &[0, 0, 0x30, 0x20]);
        set(&mut data, OBJECTS + 0x20, &[1, 0, 0, 0]);
        data.extend(b"red\0");
        data
    }

    #[test]
    fn finds_objects_and_what_they_point_to() {
        let scene = Scene::new(file()).unwrap();
        let [red] = scene.all("Box")[..] else {
            panic!("there's one box");
        };
        assert_eq!(scene.name(red), Some("red"));
        let balls = scene.all("Ball");
        assert_eq!(balls.len(), 1);
        assert_eq!(scene.under(red, "Ball"), balls);
        assert!(scene.is(balls[0], "Ball") && !scene.is(red, "Ball"));
        assert_eq!(scene.name(balls[0]), None);
        assert!(scene.all("Cone").is_empty() && scene.blob(0).is_none());
    }

    #[test]
    fn a_damaged_file_never_crashes() {
        let whole = file();
        for size in 0..0x300 {
            assert!(Scene::new(whole[..size].to_vec()).is_none(), "{size:#x}");
        }
        for at in 0..whole.len() {
            let mut damaged = whole.clone();
            damaged[at] = 0xFF;
            if let Some(scene) = Scene::new(damaged) {
                for object in scene.all("Box") {
                    let _ = (scene.name(object), scene.under(object, "Ball"));
                }
            }
        }
    }
}
