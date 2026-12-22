use glam::Vec3;
use image::ImageEncoder;

use crate::io::IoError;
use crate::model::{
    MeshData, Node, NodeKind, PartData, Puppet, TextureEncoding, TextureSlot, Transform,
};

/// Parses a `.psd` file buffer and builds a `Puppet` with one `Part` per visible layer.
pub fn import_psd(bytes: &[u8]) -> Result<Puppet, IoError> {
    let psd = psd::Psd::from_bytes(bytes).map_err(|e| IoError::Psd(format!("{e:?}")))?;
    let mut puppet = Puppet::new_empty();
    puppet.meta.name = "Imported PSD".to_string();

    let doc_w = psd.width() as f32;
    let doc_h = psd.height() as f32;
    let mut next_id = puppet.next_node_id();

    for (idx, layer) in psd.layers().iter().enumerate() {
        if !layer.visible() {
            continue;
        }
        let w = layer.width();
        let h = layer.height();
        if w == 0 || h == 0 {
            continue;
        }

        let rgba = layer.rgba();
        let mut png_bytes = Vec::new();
        let enc = image::codecs::png::PngEncoder::new(&mut png_bytes);
        enc.write_image(&rgba, w.into(), h.into(), image::ExtendedColorType::Rgba8)?;

        let slot_idx = puppet.texture_slots.len();
        puppet.texture_slots.push(TextureSlot {
            encoding: TextureEncoding::Png,
            data: png_bytes,
        });

        // Position layer center relative to PSD canvas center.
        let cx = layer.layer_left() as f32 + (w as f32 * 0.5) - (doc_w * 0.5);
        let cy = layer.layer_top() as f32 + (h as f32 * 0.5) - (doc_h * 0.5);

        let part = PartData {
            mesh: MeshData::quad(w as f32, h as f32),
            textures: [slot_idx, usize::MAX, usize::MAX],
            opacity: layer.opacity() as f32 / 255.0,
            ..Default::default()
        };

        let mut node = Node::new(next_id, layer.name(), NodeKind::Part(part));
        next_id += 1;
        node.zsort = -(idx as f32);
        node.transform = Transform {
            trans: Vec3::new(cx, cy, 0.0),
            ..Default::default()
        };

        puppet.nodes.children.push(node);
    }

    Ok(puppet)
}
