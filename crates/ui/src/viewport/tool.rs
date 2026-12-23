//! The running tool of a playback in buffers of its own. It is the one solid
//! that moves on each frame of a playback: as a part of the document it made
//! each frame encode and upload the models and the stock again, with their
//! feature edges. Its faces draw before the models' and its edges after the
//! models', all with the depth test: the picture of one draw of both.
//! Provenance: our own upload over the pass's own pipelines.

use std::hash::Hasher;

use egui_wgpu::wgpu;

use super::{GpuPart, View3D};
use crate::draw_list::{Counts, Pipe};

/// The tool's vertices and indices as the pass draws them.
pub(super) struct ToolBufs {
    vertex: wgpu::Buffer,
    index: wgpu::Buffer,
    edge: wgpu::Buffer,
    counts: Counts,
}

/// The content of a tool part: whether it must be uploaded again.
pub(crate) fn digest(tool: &GpuPart) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    tool.verts.iter().flatten().for_each(|f| h.write_u32(f.to_bits()));
    h.finish()
}

impl View3D {
    /// Replace the tool; `None` draws none.
    pub fn set_tool(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, tool: Option<&GpuPart>) {
        self.tool = tool.filter(|t| !t.verts.is_empty()).map(|t| {
            let zero = [0.0f32, 0.0]; // not selected, no class
            let verts: Vec<u8> = t.verts.iter().flat_map(|v| v.iter().chain(&zero).flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>()).collect();
            let count = u32::try_from(t.verts.len()).unwrap_or(0);
            let edges = super::upload::feature_edges(&t.verts, None);
            let bytes = |ix: &mut dyn Iterator<Item = u32>| ix.flat_map(u32::to_le_bytes).collect::<Vec<u8>>();
            let buffer = |label, usage, data: &[u8]| {
                let size = (data.len() as u64).max(4);
                let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
                if !data.is_empty() {
                    queue.write_buffer(&buf, 0, data);
                }
                buf
            };
            let edge_count = u32::try_from(edges.len()).unwrap_or(0);
            ToolBufs {
                vertex: buffer("viewport3d-tool-vbuf", wgpu::BufferUsages::VERTEX, &verts),
                index: buffer("viewport3d-tool-ibuf", wgpu::BufferUsages::INDEX, &bytes(&mut (0..count))),
                edge: buffer("viewport3d-tool-ebuf", wgpu::BufferUsages::INDEX, &bytes(&mut edges.into_iter())),
                counts: Counts {
                    index_count: count,
                    model_index_count: count,
                    stock_index_end: count,
                    overlay_index_start: count,
                    edge_count,
                    model_edge_count: edge_count,
                    ..Counts::default()
                },
            }
        });
    }

    /// Whether a tool is drawn.
    #[must_use]
    pub const fn has_tool(&self) -> bool {
        self.tool.is_some()
    }

    /// The tool's steps of the display mode, its faces or its edges: those of a
    /// model with no stock.
    pub(super) fn draw_tool(&self, pass: &mut wgpu::RenderPass<'_>, display: crate::state::DisplayMode, edges: bool) {
        let Some(tool) = &self.tool else { return };
        pass.set_vertex_buffer(0, tool.vertex.slice(..));
        for step in crate::draw_list::plan(display, &tool.counts, false).steps().filter(|s| s.pipe.uses_edge_buffer() == edges) {
            let pipeline = match step.pipe {
                Pipe::Faces => &self.pipes.pipeline,
                Pipe::FacesDepthOnly => &self.pipes.depth_pipeline,
                Pipe::Edges => &self.pipes.line_pipeline,
                Pipe::HiddenEdges => &self.pipes.hidden_line_pipeline,
                // A model without stock, shade or fills has no other step.
                Pipe::FacesOccluded | Pipe::GroundShadow | Pipe::Stock | Pipe::TracedStock | Pipe::Region => continue,
            };
            let indices = if step.pipe.uses_edge_buffer() { &tool.edge } else { &tool.index };
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.set_pipeline(pipeline);
            pass.draw_indexed(step.range.clone(), 0, 0..1);
        }
    }
}

#[cfg(test)]
#[path = "tool_tests.rs"]
mod tests;
