//! Saves a character as a 3D model, in the binary form of the standard glTF format. The
//! frontend shows it in `src/lib/portal-scene.ts`.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::{
    body::{Corner, Part},
    draw::HOLE,
};

/// `None` if there's nothing in it, or if it's damaged.
pub fn save(parts: &[Part]) -> Option<Vec<u8>> {
    let mut file = File::default();
    let mut textures: HashMap<Vec<u8>, usize> = HashMap::new();
    let (mut shapes, mut materials) = (Vec::new(), Vec::new());
    for part in parts {
        let texture = part.texture.png()?;
        let texture = match textures.get(&texture) {
            Some(known) => *known,
            None => {
                let number = textures.len();
                file.add_picture(&texture);
                textures.insert(texture, number);
                number
            }
        };
        let [red, green, blue] = part.tint.map(|it| it.clamp(0.0, 1.0));
        shapes.push(json!({
            "attributes": {
                "POSITION": file.add_corners(part, |corner| corner.position)?,
                "NORMAL": file.add_corners(part, |corner| corner.facing)?,
                "TEXCOORD_0": file.add_corners(part, |corner| corner.texture)?,
            },
            "indices": file.add_triangles(part)?,
            "material": materials.len(),
        }));
        let mut material = json!({
            "pbrMetallicRoughness": {
                "baseColorTexture": { "index": texture },
                "baseColorFactor": [red, green, blue, part.opacity.clamp(0.0, 1.0)],
                "metallicFactor": 0.0,
            },
            "doubleSided": true,
        });
        if part.opacity < 1.0 {
            material["alphaMode"] = "BLEND".into();
        } else {
            material["alphaMode"] = "MASK".into();
            material["alphaCutoff"] = HOLE.into();
        }
        materials.push(material);
    }
    if shapes.is_empty() {
        return None;
    }
    let textures: Vec<_> = (0..textures.len())
        .map(|at| json!({ "source": at }))
        .collect();
    file.finish(json!({
        "asset": { "version": "2.0", "generator": "Skylauncher" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": shapes }],
        "materials": materials,
        "textures": textures,
    }))
}

/// The data, and the lists that say where everything in it is.
#[derive(Default)]
struct File {
    data: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
    images: Vec<Value>,
}

impl File {
    fn add(&mut self, data: impl IntoIterator<Item = u8>) -> usize {
        self.data.resize(self.data.len().next_multiple_of(4), 0);
        let start = self.data.len();
        self.data.extend(data);
        self.views.push(json!({
            "buffer": 0,
            "byteOffset": start,
            "byteLength": self.data.len() - start,
        }));
        self.views.len() - 1
    }

    fn add_picture(&mut self, png: &[u8]) {
        let view = self.add(png.iter().copied());
        self.images
            .push(json!({ "bufferView": view, "mimeType": "image/png" }));
    }

    /// `N` numbers of each corner.
    fn add_corners<const N: usize>(
        &mut self,
        part: &Part,
        value: impl Fn(&Corner) -> [f32; N],
    ) -> Option<usize> {
        let values: Vec<_> = part.corners.iter().map(value).collect();
        let first = *values.first()?;
        if !values.iter().flatten().all(|it| it.is_finite()) {
            return None;
        }
        let edge = |of: fn(f32, f32) -> f32| {
            let all = values.iter().fold(first, |edge, value| {
                std::array::from_fn(|i| of(edge[i], value[i]))
            });
            all.to_vec()
        };
        let accessor = json!({
            "componentType": 5126, // 32-bit decimals
            "count": values.len(),
            "type": format!("VEC{N}"),
            "min": edge(f32::min),
            "max": edge(f32::max),
        });
        Some(self.add_accessor(
            accessor,
            values.iter().flatten().flat_map(|it| it.to_le_bytes()),
        ))
    }

    fn add_triangles(&mut self, part: &Part) -> Option<usize> {
        let corners: Vec<_> = part
            .triangles
            .iter()
            .flatten()
            .map(|corner| u32::try_from(*corner))
            .collect::<Result<_, _>>()
            .ok()?;
        let accessor = json!({
            "componentType": 5125, // 32-bit whole numbers
            "count": corners.len(),
            "type": "SCALAR",
        });
        Some(self.add_accessor(accessor, corners.iter().flat_map(|it| it.to_le_bytes())))
    }

    fn add_accessor(&mut self, mut accessor: Value, data: impl IntoIterator<Item = u8>) -> usize {
        accessor["bufferView"] = self.add(data).into();
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    fn finish(mut self, mut description: Value) -> Option<Vec<u8>> {
        self.data.resize(self.data.len().next_multiple_of(4), 0);
        description["buffers"] = json!([{ "byteLength": self.data.len() }]);
        description["bufferViews"] = self.views.into();
        description["accessors"] = self.accessors.into();
        description["images"] = self.images.into();
        let mut description = serde_json::to_vec(&description).ok()?;
        description.resize(description.len().next_multiple_of(4), b' ');

        let size = |bytes: usize| u32::try_from(bytes).map(u32::to_le_bytes).ok();
        let whole = 12 + 8 + description.len() + 8 + self.data.len();
        let mut file = Vec::with_capacity(whole);
        file.extend(b"glTF");
        file.extend(2u32.to_le_bytes());
        file.extend(size(whole)?);
        for (kind, chunk) in [(b"JSON", description), (b"BIN\0", self.data)] {
            file.extend(size(chunk.len())?);
            file.extend(kind);
            file.extend(chunk);
        }
        Some(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::texture::Texture;

    fn part(color: u16, tint: [f32; 3]) -> Part {
        let square = [&color.to_be_bytes()[..], &[0; 6]].concat().repeat(4);
        let corner = |x: f32, y: f32| Corner {
            position: [x, y, 0.5],
            facing: [0.0, 0.0, 1.0],
            texture: [x, -y],
        };
        Part {
            corners: vec![corner(-1.0, 0.0), corner(1.0, 0.0), corner(1.0, 2.0)],
            triangles: vec![[0, 1, 2]],
            texture: Texture::new(&square, 8, 8).unwrap(),
            tint,
            opacity: 1.0,
        }
    }

    #[test]
    fn a_model_has_every_part_and_each_texture_once() {
        let file = save(&[
            part(0xF800, [1.0; 3]),
            part(0x001F, [0.5, 1.0, 2.0]),
            part(0xF800, [1.0; 3]),
        ])
        .unwrap();
        let number = |at: usize| u32::from_le_bytes(*file[at..].first_chunk().unwrap()) as usize;
        assert!(file.starts_with(b"glTF\x02\0\0\0"));
        assert_eq!(number(8), file.len());
        assert_eq!(&file[16..20], b"JSON");
        let data = 20 + number(12);
        assert_eq!(&file[data + 4..data + 8], b"BIN\0");
        assert_eq!(data + 8 + number(data), file.len());
        let about: Value = serde_json::from_slice(&file[20..data]).unwrap();
        let data = &file[data + 8..];
        assert_eq!(about["buffers"][0]["byteLength"], data.len());

        let shapes = about["meshes"][0]["primitives"].as_array().unwrap();
        assert_eq!(shapes.len(), 3);
        assert_eq!(about["images"].as_array().unwrap().len(), 2);
        let texture = |at: usize| {
            &about["materials"][at]["pbrMetallicRoughness"]["baseColorTexture"]["index"]
        };
        assert_eq!([texture(0), texture(1), texture(2)], [0, 1, 0]);
        assert_eq!(
            about["materials"][1]["pbrMetallicRoughness"]["baseColorFactor"],
            json!([0.5, 1.0, 1.0, 1.0])
        );

        let bytes = |view: &Value| {
            let part = |name: &str| view[name].as_u64().unwrap() as usize;
            &data[part("byteOffset")..][..part("byteLength")]
        };
        let accessor = |number: &Value| &about["accessors"][number.as_u64().unwrap() as usize];
        let view = |number: &Value| &about["bufferViews"][number.as_u64().unwrap() as usize];
        let positions = accessor(&shapes[1]["attributes"]["POSITION"]);
        assert_eq!(positions["min"], json!([-1.0, 0.0, 0.5]));
        assert_eq!(positions["max"], json!([1.0, 2.0, 0.5]));
        assert_eq!(bytes(view(&positions["bufferView"])).len(), 3 * 3 * 4);
        let corners = bytes(view(&accessor(&shapes[1]["indices"])["bufferView"]));
        assert_eq!(corners, [0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0]);
        assert!(bytes(view(&about["images"][1]["bufferView"])).starts_with(b"\x89PNG"));
    }

    #[test]
    fn crystal_is_clear_and_the_rest_is_not() {
        let crystal = Part {
            opacity: 0.5,
            ..part(0xF800, [1.0, 0.5, 0.0])
        };
        let file = save(&[crystal, part(0xF800, [1.0; 3])]).unwrap();
        let size = u32::from_le_bytes(*file[12..].first_chunk().unwrap()) as usize;
        let about: Value = serde_json::from_slice(&file[20..20 + size]).unwrap();
        let materials = &about["materials"];
        assert_eq!(materials[0]["alphaMode"], "BLEND");
        let color = &materials[0]["pbrMetallicRoughness"]["baseColorFactor"];
        assert_eq!(*color, json!([1.0, 0.5, 0.0, 0.5]));
        assert_eq!(materials[1]["alphaMode"], "MASK");
    }

    #[test]
    fn nothing_or_damage_makes_no_model() {
        assert!(save(&[]).is_none());
        let mut damaged = part(0xF800, [1.0; 3]);
        damaged.corners[1].position[2] = f32::NAN;
        assert!(save(&[damaged]).is_none());
    }
}
