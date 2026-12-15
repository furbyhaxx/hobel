//! Frozen snapshot ownership, pointer transitions, and reversible mark edits.

use hobel::TextEdit;

use super::geometry::{FrameTransform, Geometry, Ink, NormalizedBounds, Point};

/// Tools for placing marks on a frozen frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkTool {
    /// A point placed by tapping or clicking.
    #[default]
    Pin,
    /// An ellipse inscribed in the drag rectangle.
    Circle,
    /// An outline of the drag rectangle.
    Box,
    /// A line pointing from the start toward the release point.
    Arrow,
    /// A polyline through the stroke samples.
    Freehand,
}

/// An annotation session's gesture and snapshot phase.
#[derive(Debug, Default, PartialEq)]
pub enum MarkState {
    /// No frozen frame or annotation controls are shown.
    #[default]
    Viewing,
    /// Waiting for the requested snapshot and its hit map.
    Freezing {
        /// Caller-supplied request identity.
        request_gen: u64,
    },
    /// A frozen snapshot is ready for input.
    Editing {
        /// Frozen source frame generation.
        frame_gen: u64,
        /// Digest of the hit map captured with the frame.
        hit_map_digest: u64,
    },
    /// One pointer owns an unfinished stroke.
    Drawing {
        /// Frozen source frame generation.
        frame_gen: u64,
        /// Digest of the hit map captured with the frame.
        hit_map_digest: u64,
        /// Pointer that began this stroke.
        pointer_id: u64,
        /// Tool in effect at pointer down.
        tool: MarkTool,
        /// Normalized source position of the press.
        origin: Point,
        /// Normalized samples, beginning with the press point.
        points: Vec<Point>,
    },
}

/// A semantic target in the captured hit map.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HitTarget {
    /// Caller-owned target identifier, interpreted in the captured hit map.
    pub id: String,
}

/// Looks up what was at a normalized anchor when a frame was captured.
pub trait HitTester {
    /// Returns the target in `frame_gen`, or `None` when the point hits no target.
    fn hit_test(&self, frame_gen: u64, norm_pt: [f32; 2]) -> Option<HitTarget>;
}

impl<F: Fn(u64, [f32; 2]) -> Option<HitTarget>> HitTester for F {
    fn hit_test(&self, frame_gen: u64, norm_pt: [f32; 2]) -> Option<HitTarget> {
        self(frame_gen, norm_pt)
    }
}

/// An input event for the mark state machine, using window-relative physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnnotationEvent {
    /// Starts a stroke only when the press is over the rendered source.
    PointerDown {
        /// Identity of the contact.
        pointer_id: u64,
        /// Pointer position in pixels.
        at: Point,
    },
    /// Appends or updates a sample for the active pointer.
    PointerMove {
        /// Identity of the contact.
        pointer_id: u64,
        /// Pointer position in pixels.
        at: Point,
    },
    /// Finishes the active stroke, if its geometry is valid.
    PointerUp {
        /// Identity of the contact.
        pointer_id: u64,
        /// Pointer position in pixels.
        at: Point,
    },
    /// Discards the active stroke if this pointer owns it.
    PointerCancel {
        /// Identity of the cancelled contact.
        pointer_id: u64,
    },
    /// Cancels an unfinished stroke; otherwise leaves mark mode.
    Escape,
    /// Checks that the current draft can be submitted against the live frame.
    Submit,
}

/// Outcome of an annotation event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnnotationStatus {
    /// No state changed (for example, a secondary pointer).
    Ignored,
    /// The visible annotation state changed.
    Updated,
    /// The source changed; request a fresh frame and hit map before drawing or submitting.
    RecaptureRequired,
    /// The frozen frame is still current and the finished marks can be submitted.
    ReadyToSubmit,
}

/// A committed mark on a frozen frame. Its displayed badge is its one-based list position.
#[derive(Debug)]
pub struct AnnotationMark {
    id: u64,
    tool: MarkTool,
    origin: Point,
    points: Vec<Point>,
    pub(super) ink: Ink,
    bounds: NormalizedBounds,
    anchor: Point,
    target: Option<HitTarget>,
    note: TextEdit,
}

impl AnnotationMark {
    /// Returns the stable mark identifier, including across undo and redo.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Returns the tool used to create this mark.
    pub fn tool(&self) -> MarkTool {
        self.tool
    }

    /// Returns the normalized stroke samples, starting at the press point.
    pub fn points(&self) -> &[[f32; 2]] {
        &self.points
    }

    /// Returns the ink bounds (including stroke thickness, pin radius or arrow wings).
    pub fn bounds(&self) -> NormalizedBounds {
        self.bounds
    }

    /// Returns the normalized point queried in the frozen hit map.
    pub fn anchor(&self) -> [f32; 2] {
        self.anchor
    }

    /// Returns the hit target stored with the mark, if any.
    pub fn target(&self) -> Option<&HitTarget> {
        self.target.as_ref()
    }

    /// Returns the mark's note and its editor state.
    pub fn note(&self) -> &TextEdit {
        &self.note
    }

    pub(super) fn geometry(&self) -> Option<Geometry<'_>> {
        Geometry::new(self.tool, self.origin, &self.points, self.ink)
    }
}

enum Edit {
    Insert { index: usize, mark: Box<AnnotationMark> },
    Remove { index: usize },
    Replace(Vec<AnnotationMark>),
}

impl Edit {
    fn apply(self, marks: &mut Vec<AnnotationMark>) -> Self {
        match self {
            Self::Insert { index, mark } => {
                marks.insert(index, *mark);
                Self::Remove { index }
            }
            Self::Remove { index } => Self::Insert { index, mark: Box::new(marks.remove(index)) },
            Self::Replace(mut replacement) => {
                std::mem::swap(marks, &mut replacement);
                Self::Replace(replacement)
            }
        }
    }
}

/// Caller-owned annotation draft and history. Each marked frame has its own undo and redo stack.
#[derive(Default)]
pub struct AnnotationState {
    phase: MarkState,
    frame: Option<(u64, u64)>,
    tool: MarkTool,
    marks: Vec<AnnotationMark>,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    next_id: u64,
    pub(super) selected_note: Option<u64>,
    unmounted_note: TextEdit,
}

impl AnnotationState {
    /// Returns the current phase and its frozen snapshot identity.
    pub fn phase(&self) -> &MarkState {
        &self.phase
    }

    /// Returns the committed marks in badge order.
    pub fn marks(&self) -> &[AnnotationMark] {
        &self.marks
    }

    /// Returns a mark's editable note, identified by its stable ID.
    pub fn mark_note_mut(&mut self, id: u64) -> Option<&mut TextEdit> {
        self.marks.iter_mut().find(|mark| mark.id == id).map(|mark| &mut mark.note)
    }

    pub(super) fn bound_note(&mut self, id: u64) -> &mut TextEdit {
        // Unmount can deliver the old editor's final focus change after its mark was removed.
        if let Some(mark) = self.marks.iter_mut().find(|mark| mark.id == id) {
            &mut mark.note
        } else {
            &mut self.unmounted_note
        }
    }

    /// Returns the currently selected drawing tool.
    pub fn tool(&self) -> MarkTool {
        self.tool
    }

    /// Selects the tool for the next stroke without changing any stroke in progress.
    pub fn set_tool(&mut self, tool: MarkTool) {
        self.tool = tool;
    }

    /// True while the annotation layer must prevent interaction with the original content.
    pub fn blocks_input(&self) -> bool {
        !matches!(self.phase, MarkState::Viewing)
    }

    /// Starts or replaces a freeze request, discarding any unfinished stroke.
    pub fn begin_freeze(&mut self, request_gen: u64) {
        self.phase = MarkState::Freezing { request_gen };
    }

    /// Binds the current freeze request to the frozen frame and hit map. Returns false if not
    /// freezing. Use [Self::commit_requested_frame] when completion can arrive out of order.
    pub fn commit_frozen_frame(&mut self, frame_gen: u64, hit_map_digest: u64) -> bool {
        let MarkState::Freezing { request_gen } = self.phase else {
            return false;
        };
        self.commit_requested_frame(request_gen, frame_gen, hit_map_digest)
    }

    /// Commits a freeze result only if its request ID is still pending. A different snapshot
    /// starts a new draft; re-entering the same snapshot preserves marks and history.
    pub fn commit_requested_frame(&mut self, request: u64, frame_gen: u64, hit_map_digest: u64) -> bool {
        if !matches!(self.phase, MarkState::Freezing { request_gen } if request_gen == request) {
            return false;
        }
        let identity = (frame_gen, hit_map_digest);
        if self.frame != Some(identity) {
            self.frame = Some(identity);
            self.marks.clear();
            self.undo.clear();
            self.redo.clear();
            self.selected_note = None;
        }
        self.phase = MarkState::Editing { frame_gen, hit_map_digest };
        true
    }

    /// Leaves mark mode without submitting. The current snapshot's draft remains available.
    pub fn leave(&mut self) {
        self.phase = MarkState::Viewing;
    }

    pub(super) fn cancel_stroke(&mut self) -> bool {
        let MarkState::Drawing { frame_gen, hit_map_digest, .. } = self.phase else {
            return false;
        };
        self.phase = MarkState::Editing { frame_gen, hit_map_digest };
        true
    }

    /// Checks the freeze generation, applies one input event, and commits finished marks only.
    pub fn step(
        &mut self,
        event: AnnotationEvent,
        live_frame_gen: u64,
        transform: FrameTransform,
        hit_tester: &dyn HitTester,
    ) -> AnnotationStatus {
        use AnnotationEvent::{Escape, PointerCancel, PointerDown, PointerMove, PointerUp, Submit};
        use AnnotationStatus::{Ignored, ReadyToSubmit, RecaptureRequired, Updated};

        let (frame_gen, hit_map_digest) = match self.phase {
            MarkState::Editing { frame_gen, hit_map_digest } | MarkState::Drawing { frame_gen, hit_map_digest, .. } => {
                (frame_gen, hit_map_digest)
            }
            MarkState::Freezing { .. } if event == Escape => {
                self.leave();
                return Updated;
            }
            MarkState::Freezing { .. } | MarkState::Viewing => return Ignored,
        };
        if live_frame_gen != frame_gen {
            self.cancel_stroke();
            return RecaptureRequired;
        }
        match (&mut self.phase, event) {
            (MarkState::Editing { .. }, PointerDown { pointer_id, at }) => {
                let Some(origin) = transform.normalize(at) else {
                    return Ignored;
                };
                self.phase = MarkState::Drawing {
                    frame_gen,
                    hit_map_digest,
                    pointer_id,
                    tool: self.tool,
                    origin,
                    points: vec![origin],
                };
                Updated
            }
            (MarkState::Editing { .. }, Submit) if !self.marks.is_empty() => ReadyToSubmit,
            (MarkState::Editing { .. }, Escape) => {
                self.leave();
                Updated
            }
            (MarkState::Drawing { pointer_id, tool, points, .. }, PointerMove { pointer_id: id, at })
                if id == *pointer_id =>
            {
                if let Some(point) = transform.normalize_clipped(at)
                    && sample(*tool, points, point)
                {
                    Updated
                } else {
                    Ignored
                }
            }
            (MarkState::Drawing { pointer_id, .. }, PointerUp { pointer_id: id, at }) if id == *pointer_id => {
                let previous = std::mem::replace(&mut self.phase, MarkState::Editing { frame_gen, hit_map_digest });
                if let MarkState::Drawing { tool, origin, mut points, .. } = previous
                    && let Some(end) = transform.normalize_clipped(at)
                {
                    sample(tool, &mut points, end);
                    let ink = transform.ink();
                    if let Some(geometry) = Geometry::new(tool, origin, &points, ink) {
                        let anchor = geometry.anchor();
                        let bounds = geometry.bounds(ink);
                        let target = hit_tester.hit_test(frame_gen, anchor);
                        self.next_id += 1;
                        let index = self.marks.len();
                        self.marks.push(AnnotationMark {
                            id: self.next_id,
                            tool,
                            origin,
                            points,
                            ink,
                            bounds,
                            anchor,
                            target,
                            note: TextEdit::default(),
                        });
                        self.undo.push(Edit::Remove { index });
                        self.redo.clear();
                    }
                }
                Updated
            }
            (MarkState::Drawing { pointer_id, .. }, PointerCancel { pointer_id: id }) if id == *pointer_id => {
                self.phase = MarkState::Editing { frame_gen, hit_map_digest };
                Updated
            }
            (MarkState::Drawing { .. }, Escape) => {
                self.phase = MarkState::Editing { frame_gen, hit_map_digest };
                Updated
            }
            _ => Ignored,
        }
    }

    /// True when a structural mark edit can be undone.
    pub fn can_undo(&self) -> bool {
        self.editing() && !self.undo.is_empty()
    }

    /// True when an undone structural mark edit can be reapplied.
    pub fn can_redo(&self) -> bool {
        self.editing() && !self.redo.is_empty()
    }

    /// Reverses the latest add, delete, or clear operation. Notes have their own text history.
    pub fn undo(&mut self) -> bool {
        if !self.editing() {
            return false;
        }
        let Some(edit) = self.undo.pop() else {
            return false;
        };
        self.redo.push(edit.apply(&mut self.marks));
        self.reconcile_note();
        true
    }

    /// Reapplies an undone mark operation.
    pub fn redo(&mut self) -> bool {
        if !self.editing() {
            return false;
        }
        let Some(edit) = self.redo.pop() else {
            return false;
        };
        self.undo.push(edit.apply(&mut self.marks));
        self.reconcile_note();
        true
    }

    /// Deletes a mark by stable ID, preserving its position and note for undo.
    pub fn delete_mark(&mut self, id: u64) -> bool {
        if !self.editing() {
            return false;
        }
        let Some(index) = self.marks.iter().position(|mark| mark.id == id) else {
            return false;
        };
        self.apply(Edit::Remove { index });
        true
    }

    /// Clears the draft as one undoable operation.
    pub fn clear_marks(&mut self) -> bool {
        if !self.editing() || self.marks.is_empty() {
            return false;
        }
        self.apply(Edit::Replace(Vec::new()));
        true
    }

    pub(super) fn editing(&self) -> bool {
        matches!(self.phase, MarkState::Editing { .. })
    }

    fn apply(&mut self, edit: Edit) {
        self.undo.push(edit.apply(&mut self.marks));
        self.redo.clear();
        self.reconcile_note();
    }

    fn reconcile_note(&mut self) {
        if self.selected_note.is_some_and(|id| !self.marks.iter().any(|mark| mark.id == id)) {
            self.selected_note = None;
        }
    }
}

fn sample(tool: MarkTool, points: &mut Vec<Point>, at: Point) -> bool {
    if tool == MarkTool::Pin || points.last() == Some(&at) {
        return false;
    }
    if tool == MarkTool::Freehand || points.len() < 2 {
        points.push(at);
    } else if let Some(end) = points.last_mut() {
        *end = at;
    }
    true
}
