use crate::io::IoError;
use crate::model::{MeshData, Node, NodeId, NodeKind, PartData, Puppet, TextureEncoding, TextureSlot};

/// Imports a PNG image buffer as a new `Part` node under `puppet.nodes`.
pub fn import_png_as_part(
    puppet: &mut Puppet,
    name: impl Into<String>,
    png_bytes: &[u8],
) -> Result<NodeId, IoError> {
    let img = image::load_from_memory(png_bytes)?;
    let w = img.width().max(1) as f32;
    let h = img.height().max(1) as f32;

    let slot_idx = puppet.texture_slots.len();
    puppet.texture_slots.push(TextureSlot {
        encoding: TextureEncoding::Png,
        data: png_bytes.to_vec(),
    });

    let id = puppet.next_node_id();
    let part = PartData {
        mesh: MeshData::quad(w, h),
        textures: [slot_idx, usize::MAX, usize::MAX],
        ..Default::default()
    };
    let mut node = Node::new(id, name, NodeKind::Part(part));
    node.zsort = -(puppet.nodes.children.len() as f32);
    puppet.nodes.children.push(node);
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageEncoder;

    #[test]
    fn import_png_creates_part_and_slot() {
        let mut png_bytes = Vec::new();
        let rgba = vec![255u8; 4 * 4 * 4];
        let enc = image::codecs::png::PngEncoder::new(&mut png_bytes);
        enc.write_image(&rgba, 4, 4, image::ExtendedColorType::Rgba8)
            .unwrap();

        let mut puppet = Puppet::new_empty();
        let id = import_png_as_part(&mut puppet, "Sticker", &png_bytes).unwrap();
        assert_eq!(puppet.texture_slots.len(), 1);
        let node = puppet.nodes.find(id).unwrap();
        assert_eq!(node.name, "Sticker");
    }
}
