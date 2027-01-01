/** A part of a 3D model with its own material. */
export type Shape = {
  positions: Float32Array<ArrayBuffer>;
  normals: Float32Array<ArrayBuffer>;
  /** Where each corner is on the textures. */
  places: Float32Array<ArrayBuffer> | null;
  /** Each corner's own color. The fourth part is how shiny it is. */
  colors: Uint8Array<ArrayBuffer> | null;
  triangles: Uint16Array<ArrayBuffer> | Uint32Array<ArrayBuffer>;
  color: number[];
  /** Less than one if the whole shape is clear. */
  opacity: number;
  texture: ImageBitmap | null;
  /** How much each place glows, if only some do. */
  glow: ImageBitmap | null;
  glows: boolean;
  /** Anything less opaque than this is a hole. */
  cutoff: number;
  /** Whether you can see through it, as much as its texture says. */
  isClear: boolean;
};

type TextureUse = { index: number };

/** The parts of the format that Skylauncher's own files use. */
type Description = {
  meshes: {
    primitives: { attributes: Record<string, number>; indices: number; material: number }[];
  }[];
  materials: {
    pbrMetallicRoughness: { baseColorFactor?: number[]; baseColorTexture?: TextureUse };
    emissiveTexture?: TextureUse;
    emissiveFactor?: number[];
    alphaMode?: string;
    alphaCutoff?: number;
  }[];
  accessors: { bufferView: number; componentType: number; count: number; type: string }[];
  bufferViews: { byteOffset?: number; byteLength: number }[];
  textures?: { source: number }[];
  images?: { bufferView: number; mimeType: string }[];
};

const PARTS: Record<string, number> = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4 };
const FLOAT = 5126;
const UNSIGNED_BYTE = 5121;
const UNSIGNED_SHORT = 5123;

/**
 * Loads a model in the binary form of glTF. It only reads files that Skylauncher made: the
 * portal in src/assets/portals, the bases in src/assets/bases, and figures from
 * src-tauri/src/models/glb.rs.
 */
export async function loadModel(url: string): Promise<Shape[]> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`The model can't be loaded: ${response.status}`);
  const file = await response.arrayBuffer();
  const header = new DataView(file);
  if (header.getUint32(0, true) !== 0x46546c67) throw new Error("This isn't a model.");
  const size = header.getUint32(12, true);
  const about: Description = JSON.parse(new TextDecoder().decode(new Uint8Array(file, 20, size)));
  const start = 20 + size + 8;

  const numbers = (index: number) => {
    const { bufferView, componentType, count, type } = about.accessors[index];
    const from = start + (about.bufferViews[bufferView].byteOffset ?? 0);
    const length = count * PARTS[type];
    if (componentType === FLOAT) return new Float32Array(file, from, length);
    if (componentType === UNSIGNED_BYTE) return new Uint8Array(file, from, length);
    return componentType === UNSIGNED_SHORT
      ? new Uint16Array(file, from, length)
      : new Uint32Array(file, from, length);
  };
  const pictures = await Promise.all(
    (about.images ?? []).map(({ bufferView, mimeType }) => {
      const { byteOffset = 0, byteLength } = about.bufferViews[bufferView];
      const picture = new Blob([new Uint8Array(file, start + byteOffset, byteLength)], {
        type: mimeType,
      });
      return createImageBitmap(picture, {
        premultiplyAlpha: "none",
        colorSpaceConversion: "none",
      });
    }),
  );
  const picture = (use?: TextureUse) =>
    use && about.textures ? pictures[about.textures[use.index].source] : null;

  return about.meshes.flatMap(({ primitives }) =>
    primitives.map(({ attributes, indices, material: index }) => {
      const material = about.materials[index];
      const { baseColorFactor, baseColorTexture } = material.pbrMetallicRoughness;
      return {
        positions: numbers(attributes.POSITION) as Float32Array<ArrayBuffer>,
        normals: numbers(attributes.NORMAL) as Float32Array<ArrayBuffer>,
        places:
          "TEXCOORD_0" in attributes
            ? (numbers(attributes.TEXCOORD_0) as Float32Array<ArrayBuffer>)
            : null,
        colors:
          "COLOR_0" in attributes
            ? (numbers(attributes.COLOR_0) as Uint8Array<ArrayBuffer>)
            : null,
        triangles: numbers(indices) as Shape["triangles"],
        color: baseColorFactor?.slice(0, 3) ?? [1, 1, 1],
        opacity: baseColorFactor?.[3] ?? 1,
        texture: picture(baseColorTexture),
        glow: picture(material.emissiveTexture),
        glows: material.emissiveFactor?.some((part) => part > 0) ?? false,
        cutoff: material.alphaMode === "MASK" ? (material.alphaCutoff ?? 0.5) : 0,
        isClear: material.alphaMode === "BLEND",
      };
    }),
  );
}
