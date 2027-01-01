//! Finds the character in one of the games' files, and puts it in the pose of its figure.

use std::collections::HashMap;

use super::{
    havok,
    scene::Scene,
    space::{Point, Transform, add, scale},
    texture::Texture,
};

/// Left over in the files of many characters, though it's only in its own.
const LEFTOVER: (&str, u16) = ("FireDragon", 8);

/// What the figures hold or wear, which are objects of their own in the games. Each has
/// the character, the name of the item, and the place or the bone that it's attached to.
/// The files have the upgraded ones too, which the figures don't.
const ITEMS: [(u16, &str, &str); 35] = [
    (6, "DinoRangBoomerang", "J_attach_L"),
    (6, "DinoRangBoomerang", "J_attach_R"),
    (7, "GemGolemCrystalBackpack", "backpack"),
    (7, "GemGolemCrystalHandL", "crystal hand L"),
    (7, "GemGolemCrystalHandR", "crystal hand R"),
    (7, "GemGolemCrystalShoulderL", "crystal shoulder L"),
    (7, "GemGolemCrystalShoulderR", "crystal shoulder R"),
    (10, "FlameKnightSword", "sword"),
    (10, "FlameKnightSwordBlade", "sword"),
    (11, "FireArcherBowBottom", "Bow"),
    (11, "FireArcherBowTop", "Bow"),
    (11, "FireArcherArrow", "Arrow"),
    (12, "WaterDragon2Jetpack", "air tanks"),
    (13, "CrustbucklerSpear", "spear"),
    (13, "CrustbucklerSpearHead", "spear"),
    (14, "GillGruntHarpoonGun", "gun"),
    (14, "GillGruntHarpoon_Prop", "harpoon tip"),
    (17, "SkullOrcAxe", "axe head"),
    (17, "SkullOrcStaff", "Spear"),
    (18, "TikiWizardStaff", "staff attach point"),
    (19, "GoldenCheatGun", "J_attach_L"),
    (19, "GoldenCheatGun", "J_attach_R"),
    (19, "GoldenCheatGun_legendary", "J_attach_L"),
    (19, "GoldenCheatGun_legendary", "J_attach_R"),
    (21, "DrillBotDrill", "J_drill_L"),
    (21, "DrillBotDrill", "J_drill_R"),
    (22, "Dynamite", "grenade hand"),
    (25, "BambazookerGun", "Bazooka Attach"),
    (26, "StealthElfKnife", "J_attach_L"),
    (26, "StealthElfKnife", "J_attach_R"),
    (31, "GhostEaterBall", "ball"),
    (30, "PandoranGuardShield", "J_shield"),
    (30, "PandoranGuardSword", "sword_node"),
    (30, "PandoranGuardShieldLegendary", "J_shield"),
    (30, "PandoranGuardSwordLegendary", "sword_node"),
];

/// A part of a character with one texture.
pub struct Part {
    pub corners: Vec<Corner>,
    pub triangles: Vec<[usize; 3]>,
    pub texture: Texture,
    /// What the texture's colors are multiplied by.
    pub tint: [f32; 3],
    /// From 0 to 1. Less than that is clear, like the crystal of a trap.
    pub opacity: f32,
}

#[derive(Clone, Copy)]
pub struct Corner {
    /// The second number is up. Characters look to where the third grows.
    pub position: Point,
    /// Which way the surface faces.
    pub facing: Point,
    /// The place on the texture.
    pub texture: [f32; 2],
}

/// What the character in a file looks like. `number` is the one in the file's name.
pub fn read(scene: &Scene, number: u16) -> Option<Vec<Part>> {
    let body = Body::find(scene, number)?;
    let pose = body.pose(scene)?;
    let mut parts = parts(scene, body.looks(scene), |shape| shape.posed(&pose.shapes));
    if parts.is_empty() {
        return None;
    }
    let items = ITEMS.iter().filter(|(character, ..)| *character == number);
    for (_, name, place) in items {
        let place = body.place(scene, &pose, place);
        if let (Some(item), Some(place)) = (item(scene, name), place) {
            parts.extend(self::parts(scene, looks(scene, item), |shape| {
                shape.moved(&place)
            }));
        }
    }
    Some(parts)
}

fn parts(scene: &Scene, looks: Vec<Look>, corners: impl Fn(&Shape) -> Vec<Corner>) -> Vec<Part> {
    looks
        .into_iter()
        .filter_map(|look| {
            let shape = Shape::read(scene, look.shape)?;
            Some(Part {
                corners: corners(&shape),
                triangles: shape.triangles,
                texture: look.texture(scene)?,
                tint: look
                    .tint
                    .map_or([1.0; 3], |[red, green, blue, _]| [red, green, blue]),
                opacity: 1.0,
            })
        })
        .filter(|part| !part.triangles.is_empty())
        .collect()
}

fn item(scene: &Scene, name: &str) -> Option<usize> {
    scene
        .all("tfbPhysicsBody")
        .into_iter()
        .find(|body| scene.name(*body).is_some_and(|it| file_name(it) == name))
}

/// The surfaces of something that isn't from Trap Team.
fn looks(scene: &Scene, object: usize) -> Vec<Look> {
    scene
        .under(object, "tfbRuntimeTechniqueInstance")
        .into_iter()
        .filter_map(|part| {
            Some(Look {
                shape: *scene.under(part, "igGeometryAttr").first()?,
                pictures: scene.under(part, "igImage2"),
                tint: scene
                    .under(part, "igColorAttr")
                    .first()
                    .and_then(|color| scene.decimals(color + 0x10)),
            })
        })
        .collect()
}

struct Pose {
    bones: HashMap<String, Transform>,
    /// How to move each bone from where the shapes have it to where it is in the pose.
    shapes: HashMap<usize, Transform>,
}

struct Body {
    name: String,
    object: usize,
    actor: usize,
    /// In Trap Team, where to find the shapes.
    info: Option<usize>,
    skeleton: usize,
    bones: usize,
}

impl Body {
    /// A file can have several, such as what the character turns into. The figure is the
    /// one with the most bones.
    fn find(scene: &Scene, number: u16) -> Option<Self> {
        let bodies: Vec<_> = scene
            .all("tfbPhysicsBody")
            .into_iter()
            .filter_map(|object| Self::read(scene, object))
            .filter(|body| body.name != LEFTOVER.0 || number == LEFTOVER.1)
            .collect();
        let bones = bodies.iter().map(|body| body.bones).max()?;
        bodies
            .into_iter()
            .rev()
            .filter(|body| body.bones == bones)
            .max_by_key(|body| {
                body.looks(scene)
                    .iter()
                    .filter_map(|look| Some(Shape::read(scene, look.shape)?.triangles.len()))
                    .sum::<usize>()
            })
    }

    fn read(scene: &Scene, object: usize) -> Option<Self> {
        // Some have no skeleton of their own.
        if scene.sized(object + 0x14)?.len() < 0x100 {
            return None;
        }
        let parts = scene.parts(object);
        let last = |kind| parts.iter().rfind(|part| scene.is(**part, kind)).copied();
        let actor = last("igActor2")?;
        let skeleton = *scene.under(actor, "igSkeleton2").first()?;
        Some(Self {
            name: file_name(scene.name(object)?).to_owned(),
            object,
            actor,
            info: last("tfbBodyEntityInfo"),
            skeleton,
            bones: scene.number(scene.follow(skeleton + 0x0C)? + 8)? as usize,
        })
    }

    fn looks(&self, scene: &Scene) -> Vec<Look> {
        match self.info {
            Some(info) => Look::all(scene, info),
            None => looks(scene, self.actor),
        }
    }

    /// Where something that's attached goes, from the name of a place or of a bone.
    fn place(&self, scene: &Scene, pose: &Pose, name: &str) -> Option<Transform> {
        let on_bone = scene
            .all("tfbPhysicsModel")
            .into_iter()
            .filter(|model| scene.follow(model + 0x14) == Some(self.object))
            .flat_map(|model| scene.under(model, "BoneAttachInfo"))
            .find(|place| scene.name(*place) == Some(name));
        let Some(place) = on_bone else {
            return pose.bones.get(name).copied();
        };
        let bone = pose.bones.get(scene.text_of(place + 0x1C)?)?;
        let [x, y, z, turns @ ..]: [f32; 6] = scene.decimals(place + 0x24)?;
        Some(Transform::turned(turns.map(f32::to_radians), [x, y, z]).then(bone))
    }

    fn pose(&self, scene: &Scene) -> Option<Pose> {
        let bones = havok::skeleton(scene.sized(self.object + 0x14)?)?;
        let mut places: Vec<_> = bones.iter().map(|bone| bone.rest).collect();
        for (bone, place) in self.first_pose(scene, bones.len()).unwrap_or_default() {
            places[bone] = place;
        }
        let mut posed: Vec<Transform> = Vec::new();
        for (bone, place) in bones.iter().zip(places) {
            let place = Transform::from(place);
            posed.push(match bone.parent {
                Some(parent) => place.then(&posed[parent]),
                None => place,
            });
        }
        let bones: HashMap<_, _> = bones.into_iter().map(|bone| bone.name).zip(posed).collect();

        // The shapes have their own list of the same bones.
        let inverse = scene.sized(self.skeleton + 0x10)?;
        let inverse: Vec<_> = inverse
            .as_chunks::<64>()
            .0
            .iter()
            .map(|matrix| {
                let part = |at: usize| {
                    f32::from_be_bytes(*matrix[at * 4..].first_chunk().unwrap_or(&[0; 4]))
                };
                Transform(std::array::from_fn(|row| {
                    std::array::from_fn(|column| part(row * 4 + column))
                }))
            })
            .collect();
        let list = scene.list(scene.follow(self.skeleton + 0x0C)?, 0x14)?;
        let shapes = list
            .into_iter()
            .flatten()
            .filter_map(|bone| {
                let number = scene.number(bone + 0x10)? as usize;
                let posed = bones.get(scene.name(bone)?)?;
                Some((number, inverse.get(number)?.then(posed)))
            })
            .collect();
        Some(Pose { bones, shapes })
    }

    /// Every figure's pose is in the games, as an animation. Not all of them have it in
    /// their file though, and then the way they stand comes close.
    fn first_pose(&self, scene: &Scene, bones: usize) -> Option<Vec<(usize, super::space::Place)>> {
        let own = self.name.to_lowercase();
        let mut animations: Vec<_> = scene
            .all("tfbPhysicsAnimation")
            .into_iter()
            .filter_map(|it| Some((file_name(scene.name(it)?).to_lowercase(), it)))
            .collect();
        animations.sort_by_key(|(name, _)| (preference(name), !name.starts_with(&own), name.len()));
        animations
            .into_iter()
            .find_map(|(_, animation)| havok::first_pose(scene.sized(animation + 0x14)?, bones))
    }
}

/// How close an animation is to the figure's pose. Lower is closer.
fn preference(animation: &str) -> usize {
    let ends = |endings: &[&str]| endings.iter().any(|ending| animation.ends_with(ending));
    [
        ends(&["_toy"]),
        ends(&["_toyloop", "_toy_loop"]),
        ends(&["_toyidle", "_toy_idle"]),
        ends(&["idle"]),
        ends(&["idlecombat", "idle_combat"]),
        animation.contains("idle"),
        true,
    ]
    .iter()
    .position(|it| *it)
    .unwrap_or(usize::MAX)
}

/// From a path on the computer that the game was made on.
fn file_name(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.strip_suffix(".ma").unwrap_or(name)
}

/// A shape, and how its surface looks.
pub struct Look {
    pub shape: usize,
    /// The color comes first.
    pictures: Vec<usize>,
    /// Red, green, blue and opacity.
    pub tint: Option<[f32; 4]>,
}

impl Look {
    /// The surfaces of something from Trap Team, from its `tfbBodyEntityInfo`.
    pub fn all(scene: &Scene, info: usize) -> Vec<Self> {
        scene
            .under(info, "Drawable")
            .into_iter()
            .filter_map(|part| {
                let shape = scene.follow(part + 0x0C)?;
                // The first is the color, and the others are shine on top of it.
                scene
                    .under(
                        scene.follow(scene.follow(part + 8)? + 0x24)?,
                        "igCachedAttrList",
                    )
                    .into_iter()
                    .filter_map(|settings| Self::from_settings(scene, shape, settings))
                    .find(|look| !look.pictures.is_empty())
            })
            .collect()
    }

    /// From Trap Team's list of settings for one shape.
    fn from_settings(scene: &Scene, shape: usize, settings: usize) -> Option<Self> {
        let settings: Vec<_> = scene.list(settings, 0x10)?.into_iter().flatten().collect();
        let picture = |setting: usize| {
            let texture = scene.follow(setting)?;
            scene
                .is(texture, "igTextureAttr2")
                .then(|| scene.follow(texture + 0x30))?
        };
        Some(Self {
            shape,
            pictures: settings
                .iter()
                .filter(|it| {
                    scene.is(**it, "tfbTextureBindAttr") || scene.is(**it, "igTextureBindAttr2")
                })
                .flat_map(|it| [picture(it + 0x10), picture(it + 0x18)])
                .flatten()
                .collect(),
            tint: settings
                .iter()
                .find(|it| scene.is(**it, "igColorAttr"))
                .and_then(|it| scene.decimals(it + 0x10)),
        })
    }

    pub fn texture(&self, scene: &Scene) -> Option<Texture> {
        let (color, others) = self.pictures.split_first()?;
        let mut texture = picture(scene, *color)?;
        // The opacity is a picture of its own.
        let name = format!("{}_ALPHACHANNEL", scene.name(*color)?);
        let opacity = others
            .iter()
            .find(|it| scene.name(**it) == Some(&name))
            .and_then(|it| picture(scene, *it));
        if let Some(opacity) = opacity {
            texture.set_opacity(&opacity);
        }
        Some(texture)
    }
}

fn picture(scene: &Scene, object: usize) -> Option<Texture> {
    let size = object + if scene.version == 5 { 0x0C } else { 0x30 };
    let (start, _) = scene.blob(scene.number(size + 0x18)? as usize)?;
    Texture::new(
        scene.from(start),
        scene.short(size)?.into(),
        scene.short(size + 2)?.into(),
    )
}

/// A surface made of triangles, before it's put in a pose.
struct Shape {
    corners: Vec<Corner>,
    /// Up to four bones for each corner, and how much each one moves it.
    bones: Vec<[(usize, f32); 4]>,
    triangles: Vec<[usize; 3]>,
}

/// What a value of a corner is for.
mod usage {
    pub const POSITION: u8 = 0;
    pub const FACING: u8 = 1;
    pub const COLOR: u8 = 4;
    pub const TEXTURE: u8 = 5;
    pub const SHARES: u8 = 6;
    pub const BONES: u8 = 8;
}

/// One value that every corner has.
struct Value {
    format: u8,
    stream: u8,
    usage: u8,
    /// Where its scale is, if it has one.
    scale_at: Option<usize>,
    offset: usize,
}

impl Value {
    fn size(&self) -> Option<usize> {
        match self.format {
            0x2E => Some(6),
            0x32 | 0x1D | 0x1A | 0x17 | 0x06 => Some(4),
            0x33 => Some(2),
            _ => None,
        }
    }

    /// Up to four numbers, as they are in the file.
    fn read(&self, data: &[u8]) -> Option<[f32; 4]> {
        let mut parts = [0.0; 4];
        let shorts = |count: usize| data.get(..count * 2).map(|it| it.as_chunks::<2>().0);
        match self.format {
            0x2E | 0x1D => {
                let count = if self.format == 0x2E { 3 } else { 2 };
                for (part, short) in parts.iter_mut().zip(shorts(count)?) {
                    *part = i16::from_be_bytes(*short).into();
                }
            }
            0x32 => {
                for (part, byte) in parts.iter_mut().zip(data.get(..3)?) {
                    *part = byte.cast_signed().into();
                }
            }
            _ => {
                for (part, byte) in parts.iter_mut().zip(data.get(..self.size()?)?) {
                    *part = (*byte).into();
                }
            }
        }
        Some(parts)
    }
}

impl Shape {
    fn read(scene: &Scene, object: usize) -> Option<Self> {
        let corners = scene.follow(object + 0x10)?;
        let count = scene.number(corners + 8)? as usize;
        let (start, size) = scene.blob(scene.number(corners + 0x14)? as usize)?;
        // Each corner takes several bytes, so this also rules out damaged files.
        if count > size {
            return None;
        }
        let values = Self::values(scene, scene.follow(corners + 0x18)?)?;
        let scales = if scene.version == 5 {
            // After everything else, and only as many as are needed.
            let last = values.iter().filter_map(|value| value.scale_at).max()?;
            (start + size).checked_sub(last + 4)?
        } else {
            scene
                .follow(corners + 0x20)
                .or_else(|| scene.follow(corners + 0x24))?
        };

        let mut shape = Self {
            corners: vec![
                Corner {
                    position: [0.0; 3],
                    facing: [0.0, 1.0, 0.0],
                    texture: [0.0; 2],
                };
                count
            ],
            bones: vec![[(0, 0.0); 4]; count],
            triangles: Vec::new(),
        };
        // Values that belong together are in the same stream, one stream after another.
        let mut streams: Vec<_> = values.iter().map(|value| value.stream).collect();
        streams.sort_unstable();
        streams.dedup();
        let mut stream_start = start;
        for stream in streams {
            let values = || values.iter().filter(|value| value.stream == stream);
            let mut stride = 0;
            for value in values() {
                stride = stride.max(value.offset + value.size()?);
            }
            for value in values() {
                let scale = match value.scale_at {
                    Some(at) => 1.0 / 1u32.checked_shl(scene.number(scales + at)?)? as f32,
                    None => 1.0,
                };
                for corner in 0..count {
                    let at = stream_start + corner * stride + value.offset;
                    let parts = value.read(scene.from(at))?;
                    shape.set(corner, value.usage, parts, scale);
                }
            }
            stream_start += (count * stride).next_multiple_of(32);
        }

        let indexed =
            |usage| [usage::POSITION, usage::FACING, usage::COLOR, usage::TEXTURE].contains(&usage);
        let indexes = values.iter().filter(|value| indexed(value.usage)).count();
        let order = scene.follow(object + 0x14)?;
        let length = scene.number(order + 8)? as usize;
        let (start, size) = scene.blob(scene.number(order + 0x14)? as usize)?;
        shape.triangles = triangles(scene.from(start).get(..size)?, length, count, indexes)?;
        Some(shape)
    }

    fn values(scene: &Scene, format: usize) -> Option<Vec<Value>> {
        const END: u8 = 0x2C;
        Some(
            scene
                .sized(format + 0x0C)?
                .as_chunks::<12>()
                .0
                .iter()
                .take_while(|value| value[0] != END)
                .map(|value| Value {
                    format: value[0],
                    stream: value[1],
                    usage: value[4],
                    scale_at: (value[7] & 7 == 2).then_some(value[6].into()),
                    offset: u16::from_be_bytes([value[8], value[9]]).into(),
                })
                .collect(),
        )
    }

    fn set(&mut self, corner: usize, usage: u8, parts: [f32; 4], by: f32) {
        let [x, y, z, _] = parts;
        let (corner, bones) = (&mut self.corners[corner], &mut self.bones[corner]);
        match usage {
            usage::POSITION => corner.position = scale([x, y, z], by),
            usage::FACING => corner.facing = [x, y, z],
            usage::TEXTURE => corner.texture = [x * by, y * by],
            usage::SHARES => bones
                .iter_mut()
                .zip(parts)
                .for_each(|(it, part)| it.1 = part),
            usage::BONES => bones
                .iter_mut()
                .zip(parts)
                .for_each(|(it, part)| it.0 = part as usize),
            _ => {}
        }
    }

    /// All of it in one piece.
    fn moved(&self, by: &Transform) -> Vec<Corner> {
        let corners = self.corners.iter();
        corners
            .map(|corner| Corner {
                position: by.apply(corner.position),
                facing: by.turn(corner.facing),
                ..*corner
            })
            .collect()
    }

    fn posed(&self, pose: &HashMap<usize, Transform>) -> Vec<Corner> {
        self.corners
            .iter()
            .zip(&self.bones)
            .map(|(corner, bones)| {
                let bones: Vec<_> = bones
                    .iter()
                    .filter(|(_, share)| *share > 0.0)
                    .filter_map(|(bone, share)| Some((pose.get(bone)?, *share)))
                    .collect();
                let total: f32 = bones.iter().map(|(_, share)| share).sum();
                if total == 0.0 {
                    return *corner;
                }
                let mut posed = Corner {
                    position: [0.0; 3],
                    facing: [0.0; 3],
                    ..*corner
                };
                for (bone, share) in bones {
                    let moved = |point| scale(point, share / total);
                    posed.position = add(posed.position, moved(bone.apply(corner.position)));
                    posed.facing = add(posed.facing, moved(bone.turn(corner.facing)));
                }
                posed
            })
            .collect()
    }
}

/// Reads the commands that the console draws a shape with. Each has a list of corners,
/// and gives the number of each corner once for every value that has them. `length` is
/// how many corners all lists have together.
fn triangles(
    commands: &[u8],
    length: usize,
    corners: usize,
    indexes: usize,
) -> Option<Vec<[usize; 3]>> {
    // The numbers have one or two bytes. That's not in the file, but only one of them
    // leads to the right length.
    let strips = [1, 2]
        .into_iter()
        .find_map(|width| strips(commands, length, width, indexes))?;
    let mut triangles = Vec::new();
    for (is_strip, strip) in strips {
        if strip.iter().any(|corner| *corner >= corners) {
            return None;
        }
        let step = if is_strip { 1 } else { 3 };
        for (at, triangle) in strip.windows(3).enumerate().step_by(step) {
            let &[mut a, mut b, c] = triangle else {
                continue;
            };
            // Every other triangle of a strip goes the other way around.
            if is_strip && at % 2 == 1 {
                (a, b) = (b, a);
            }
            if a != b && b != c && a != c {
                triangles.push([a, b, c]);
            }
        }
    }
    Some(triangles)
}

/// The corners of each command, and whether they're a strip of triangles. In a strip,
/// each corner makes a triangle with the two before it.
fn strips(
    commands: &[u8],
    length: usize,
    width: usize,
    indexes: usize,
) -> Option<Vec<(bool, Vec<usize>)>> {
    const LIST: u8 = 0x90;
    const STRIP: u8 = 0x98;
    const SAME_FORMAT: u8 = 7;

    let stride = indexes * width;
    let mut strips = Vec::new();
    let mut total = 0;
    let mut rest = commands;
    while let Some((&command, after)) = rest.split_first() {
        rest = after;
        // Zeros do nothing, and fill up the end.
        if command == 0 {
            continue;
        }
        let kind = command & !SAME_FORMAT;
        if kind != LIST && kind != STRIP {
            return None;
        }
        let count = usize::from(u16::from_be_bytes(*rest.first_chunk()?));
        let list = rest.get(2..)?.get(..count * stride)?;
        rest = &rest[2 + count * stride..];
        total += count;
        let corners = list
            .chunks_exact(stride)
            .map(|corner| {
                corner[..width]
                    .iter()
                    .fold(0, |number, byte| number << 8 | usize::from(*byte))
            })
            .collect();
        strips.push((kind == STRIP, corners));
    }
    (total == length).then_some(strips)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_strips_and_lists_with_either_width() {
        // A strip of four corners and a list of three, each with two values.
        let expected = Some(vec![[0, 1, 2], [2, 1, 3], [3, 2, 1]]);
        for width in [1, 2] {
            let mut commands = Vec::new();
            for (command, corners) in [(0x9D, &[0u8, 1, 2, 3][..]), (0x95, &[3, 2, 1])] {
                commands.extend([command, 0, corners.len() as u8]);
                for corner in corners {
                    for value in [*corner, 9] {
                        commands.resize(commands.len() + width - 1, 0);
                        commands.push(value);
                    }
                }
            }
            commands.resize(commands.len().next_multiple_of(32), 0);
            assert_eq!(triangles(&commands, 7, 4, 2), expected, "{width}");
            // Corners that aren't there, the wrong length, and a file that's cut off.
            assert_eq!(triangles(&commands, 7, 3, 2), None);
            assert_eq!(triangles(&commands, 8, 4, 2), None);
            assert_eq!(triangles(&commands[..8], 7, 4, 2), None);
        }
    }

    #[test]
    fn strips_can_repeat_corners_to_start_over() {
        let strip = [0x98, 0, 6, 0, 1, 2, 2, 3, 4];
        assert_eq!(triangles(&strip, 6, 5, 1), Some(vec![[0, 1, 2], [3, 2, 4]]));
    }

    #[test]
    fn the_pose_of_the_figure_comes_before_others() {
        let mut names = ["run", "x_idle", "x_combat_idle_2", "x_toyidle", "x_toy"];
        names.sort_by_key(|name| preference(name));
        assert_eq!(
            names,
            ["x_toy", "x_toyidle", "x_idle", "x_combat_idle_2", "run"]
        );
    }
}
