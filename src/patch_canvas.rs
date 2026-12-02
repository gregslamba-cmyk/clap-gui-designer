#![forbid(unsafe_code)]
//! PatchCanvas – canvas vettoriale per il routing patch del plugin `greg_bay`.

use nih_plug_vizia::vizia::prelude::*;
use nih_plug_vizia::vizia::vg::{Color as VgColor, Paint, Path};
use crate::{ThemePalette, GuiTheme};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PatchNodeId {
    Input = 0, Slot1 = 1, Slot2 = 2, Slot3 = 3,
    Slot4 = 4, ParallelSum = 5, Output = 6,
}

impl PatchNodeId {
    pub fn label(self) -> &'static str {
        match self {
            PatchNodeId::Input => "IN",
            PatchNodeId::Slot1 => "SLOT 1",
            PatchNodeId::Slot2 => "SLOT 2",
            PatchNodeId::Slot3 => "SLOT 3",
            PatchNodeId::Slot4 => "SLOT 4",
            PatchNodeId::ParallelSum => "PARALLEL SUM",
            PatchNodeId::Output => "OUT",
        }
    }
    pub const fn count() -> usize { 7 }
    pub fn all() -> [PatchNodeId; 7] {
        [PatchNodeId::Input, PatchNodeId::Slot1, PatchNodeId::Slot2,
         PatchNodeId::Slot3, PatchNodeId::Slot4, PatchNodeId::ParallelSum,
         PatchNodeId::Output]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatchEdge { pub src: PatchNodeId, pub dst: PatchNodeId }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchPreset { Serial, Parallel, MidSide, Custom }

#[derive(Debug, Clone)]
pub struct PatchCanvasState {
    pub nodes: [(f32, f32); 7],
    pub edges: Vec<PatchEdge>,
    pub selected_node: Option<PatchNodeId>,
    pub theme: GuiTheme,
}

impl Default for PatchCanvasState {
    fn default() -> Self {
        let mut nodes = [(0.0, 0.0); 7];
        nodes[0] = (80.0, 60.0); nodes[1] = (240.0, 30.0);
        nodes[2] = (240.0, 110.0); nodes[3] = (240.0, 190.0);
        nodes[4] = (240.0, 270.0); nodes[5] = (400.0, 150.0);
        nodes[6] = (560.0, 150.0);
        Self { nodes, edges: Vec::new(), selected_node: None, theme: GuiTheme::ConsoleSage }
    }
}

impl PatchCanvasState {
    pub fn new() -> Self { Self::default() }
    pub fn palette(&self) -> ThemePalette { ThemePalette::for_theme(self.theme) }
    pub fn add_edge(&mut self, src: PatchNodeId, dst: PatchNodeId) -> bool {
        if src == dst { return false; }
        if self.edges.iter().any(|e| e.src == src && e.dst == dst) { return false; }
        if self.would_create_cycle(src, dst) { return false; }
        self.edges.push(PatchEdge { src, dst }); true
    }
    pub fn remove_edge(&mut self, src: PatchNodeId, dst: PatchNodeId) -> bool {
        let l = self.edges.len();
        self.edges.retain(|e| !(e.src == src && e.dst == dst));
        self.edges.len() != l
    }
    pub fn remove_edges_for_node(&mut self, n: PatchNodeId) {
        self.edges.retain(|e| e.src != n && e.dst != n);
    }
    pub fn select_node(&mut self, n: Option<PatchNodeId>) { self.selected_node = n; }
    pub fn move_node(&mut self, n: PatchNodeId, x: f32, y: f32) { self.nodes[n as usize] = (x, y); }
    pub fn from_preset(preset: PatchPreset) -> Self {
        let mut s = Self::new();
        match preset {
            PatchPreset::Serial => {
                let _ = s.add_edge(PatchNodeId::Input, PatchNodeId::Slot1);
                let _ = s.add_edge(PatchNodeId::Slot1, PatchNodeId::Slot2);
                let _ = s.add_edge(PatchNodeId::Slot2, PatchNodeId::Slot3);
                let _ = s.add_edge(PatchNodeId::Slot3, PatchNodeId::Slot4);
                let _ = s.add_edge(PatchNodeId::Slot4, PatchNodeId::Output);
            }
            PatchPreset::Parallel => {
                let _ = s.add_edge(PatchNodeId::Input, PatchNodeId::Slot1);
                let _ = s.add_edge(PatchNodeId::Input, PatchNodeId::Slot2);
                let _ = s.add_edge(PatchNodeId::Slot1, PatchNodeId::ParallelSum);
                let _ = s.add_edge(PatchNodeId::Slot2, PatchNodeId::ParallelSum);
                let _ = s.add_edge(PatchNodeId::ParallelSum, PatchNodeId::Output);
            }
            PatchPreset::MidSide => {
                let _ = s.add_edge(PatchNodeId::Input, PatchNodeId::Slot1);
                let _ = s.add_edge(PatchNodeId::Slot1, PatchNodeId::ParallelSum);
                let _ = s.add_edge(PatchNodeId::ParallelSum, PatchNodeId::Output);
            }
            PatchPreset::Custom => {}
        }
        s
    }
    fn would_create_cycle(&self, ns: PatchNodeId, nd: PatchNodeId) -> bool {
        let mut vis = [false; 7];
        let mut st = vec![nd as usize];
        vis[nd as usize] = true;
        while let Some(c) = st.pop() {
            if c == ns as usize { return true; }
            for e in &self.edges {
                if e.src as usize == c && !vis[e.dst as usize] {
                    vis[e.dst as usize] = true; st.push(e.dst as usize);
                }
            }
        }
        false
    }
}

const NODE_W: f32 = 110.0;
const NODE_H: f32 = 44.0;
const GRAVITY: f32 = 45.0;

/// View Vizia che disegna il patch canvas con nodi e cavi.
pub struct PatchCanvasView {
    state: PatchCanvasState,
    dragging: bool,
    pending_edge_src: Option<PatchNodeId>,
}

impl PatchCanvasView {
    pub fn new(_cx: &mut Context, state: PatchCanvasState) -> Self {
        Self { state, dragging: false, pending_edge_src: None }
    }
}

impl View for PatchCanvasView {
    fn element(&self) -> Option<&'static str> { Some("patch-canvas-view") }
    fn event(&mut self, cx: &mut EventContext, event: &mut Event) {
        event.map(|we, _m| match we {
            WindowEvent::MouseDown(MouseButton::Left) => {
                self.dragging = true;
                let pos = (cx.mouse().cursorx, cx.mouse().cursory);
                if let Some(src) = self.node_at_pos(pos) {
                    self.pending_edge_src = Some(src);
                    self.state.select_node(Some(src));
                }
                cx.capture(); cx.set_active(true);
            }
            WindowEvent::MouseUp(MouseButton::Left) => {
                if self.dragging {
                    self.dragging = false;
                    if let Some(src) = self.pending_edge_src.take() {
                        let pos = (cx.mouse().cursorx, cx.mouse().cursory);
                        if let Some(dst) = self.node_at_pos(pos) {
                            if src != dst { self.state.add_edge(src, dst); }
                        }
                    }
                    self.state.select_node(None);
                }
                cx.release(); cx.set_active(false);
            }
            WindowEvent::MouseMove(_x, _y) => {
                if self.dragging { cx.needs_redraw(); }
            }
            _ => {}
        });
    }
    fn draw(&self, cx: &mut DrawContext, canvas: &mut Canvas) {
        let b = cx.bounds();
        if b.w == 0.0 || b.h == 0.0 { return; }
        let s = &self.state;
        let p = s.palette();
        let bg_col: VgColor = VgColor::rgb(p.panel_base[0], p.panel_base[1], p.panel_base[2]);
        let mut bg = Path::new();
        bg.rect(b.x, b.y, b.w as f32, b.h as f32);
        canvas.fill_path(&bg, &Paint::color(bg_col));
        for e in &s.edges {
            let p1 = self.pin_out_pos(e.src, s);
            let p2 = self.pin_in_pos(e.dst, s);
            self.draw_bezier(canvas, p1, p2, &VgColor::rgb(255, 180, 60));
        }
        if self.dragging {
            if let Some(src) = self.pending_edge_src {
                let p1 = self.pin_out_pos(src, s);
                let pos = (cx.mouse().cursorx, cx.mouse().cursory);
                self.draw_bezier(canvas, p1, pos, &VgColor::rgb(255, 180, 60));
            }
        }
        let nc: VgColor = VgColor::rgb(p.panel_card[0], p.panel_card[1], p.panel_card[2]);
        for nid in PatchNodeId::all() {
            let (nx, ny) = s.nodes[nid as usize];
            self.draw_node(canvas, nx, ny, &nc);
        }
    }
}

impl PatchCanvasView {
    fn draw_node(&self, canvas: &mut Canvas, x: f32, y: f32, col: &VgColor) {
        let mut np = Path::new();
        np.rect(x, y, NODE_W, NODE_H);
        canvas.fill_path(&np, &Paint::color(*col));
        let mut bp = Path::new();
        bp.rect(x, y, NODE_W, NODE_H);
        canvas.stroke_path(&bp, &Paint::color(VgColor::rgb(70, 80, 90)));
    }
    fn pin_out_pos(&self, n: PatchNodeId, s: &PatchCanvasState) -> (f32, f32) {
        let (nx, ny) = s.nodes[n as usize];
        (nx + NODE_W, ny + NODE_H / 2.0)
    }
    fn pin_in_pos(&self, n: PatchNodeId, s: &PatchCanvasState) -> (f32, f32) {
        let (nx, ny) = s.nodes[n as usize];
        (nx, ny + NODE_H / 2.0)
    }
    fn node_at_pos(&self, pos: (f32, f32)) -> Option<PatchNodeId> {
        let s = PatchCanvasState::default();
        for nid in PatchNodeId::all() {
            let (nx, ny) = s.nodes[nid as usize];
            if pos.0 >= nx && pos.0 <= nx + NODE_W && pos.1 >= ny && pos.1 <= ny + NODE_H {
                return Some(nid);
            }
        }
        None
    }
    fn draw_bezier(&self, canvas: &mut Canvas, p1: (f32, f32), p2: (f32, f32), col: &VgColor) {
        let mut p = Path::new();
        p.move_to(p1.0, p1.1);
        let c1 = (p1.0 + 80.0, p1.1);
        let c2 = (p2.0 - 80.0, p2.1 + GRAVITY);
        p.bezier_to(c1.0, c1.1, c2.0, c2.1, p2.0, p2.1);
        canvas.stroke_path(&p, &Paint::color(*col));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_has_seven_nodes() {
        let s = PatchCanvasState::default();
        assert_eq!(s.nodes.len(), 7);
        assert_eq!(s.edges.len(), 0);
    }
    #[test]
    fn add_remove_edge() {
        let mut s = PatchCanvasState::default();
        assert!(s.add_edge(PatchNodeId::Input, PatchNodeId::Slot1));
        assert_eq!(s.edges.len(), 1);
        assert!(s.remove_edge(PatchNodeId::Input, PatchNodeId::Slot1));
        assert_eq!(s.edges.len(), 0);
    }
    #[test]
    fn self_loop_rejected() {
        let mut s = PatchCanvasState::default();
        assert!(!s.add_edge(PatchNodeId::Input, PatchNodeId::Input));
        assert_eq!(s.edges.len(), 0);
    }
    #[test]
    fn duplicate_rejected() {
        let mut s = PatchCanvasState::default();
        assert!(s.add_edge(PatchNodeId::Input, PatchNodeId::Slot1));
        assert!(!s.add_edge(PatchNodeId::Input, PatchNodeId::Slot1));
        assert_eq!(s.edges.len(), 1);
    }
    #[test]
    fn cycle_prevention() {
        let mut s = PatchCanvasState::default();
        assert!(s.add_edge(PatchNodeId::Input, PatchNodeId::Slot1));
        assert!(s.add_edge(PatchNodeId::Slot1, PatchNodeId::Slot2));
        assert!(!s.add_edge(PatchNodeId::Slot2, PatchNodeId::Input));
        assert_eq!(s.edges.len(), 2);
    }
    #[test]
    fn preset_serial() {
        let s = PatchCanvasState::from_preset(PatchPreset::Serial);
        assert_eq!(s.edges.len(), 5);
        assert!(s.edges.iter().any(|e| e.src == PatchNodeId::Input && e.dst == PatchNodeId::Slot1));
    }
    #[test]
    fn preset_parallel() {
        let s = PatchCanvasState::from_preset(PatchPreset::Parallel);
        assert_eq!(s.edges.len(), 5);
        assert!(s.edges.iter().any(|e| e.src == PatchNodeId::Input && e.dst == PatchNodeId::Slot1));
    }
    #[test]
    fn preset_midside() {
        let s = PatchCanvasState::from_preset(PatchPreset::MidSide);
        assert_eq!(s.edges.len(), 3);
        assert!(s.edges.iter().any(|e| e.src == PatchNodeId::Input && e.dst == PatchNodeId::Slot1));
    }
    #[test]
    fn preset_custom_empty() {
        let s = PatchCanvasState::from_preset(PatchPreset::Custom);
        assert_eq!(s.edges.len(), 0);
    }
    #[test]
    fn move_node() {
        let mut s = PatchCanvasState::default();
        s.move_node(PatchNodeId::Slot1, 500.0, 200.0);
        assert_eq!(s.nodes[1], (500.0, 200.0));
    }
    #[test]
    fn remove_edges_for_node() {
        let mut s = PatchCanvasState::default();
        s.add_edge(PatchNodeId::Input, PatchNodeId::Slot1);
        s.add_edge(PatchNodeId::Slot1, PatchNodeId::Slot2);
        s.add_edge(PatchNodeId::Slot2, PatchNodeId::Output);
        assert_eq!(s.edges.len(), 3);
        s.remove_edges_for_node(PatchNodeId::Slot1);
        assert_eq!(s.edges.len(), 1);
        assert!(s.edges.iter().all(|e| e.src != PatchNodeId::Slot1 && e.dst != PatchNodeId::Slot1));
    }
}
