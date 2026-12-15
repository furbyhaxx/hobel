use crate::render::{ElementShaderDraw, Instance, Kind, LAYER_SHADER_PARAM};
use crate::runtime::intersect;

type Bounds = [f32; 4];

pub(super) fn all_covered(
    instances: &[Instance],
    shaders: &[ElementShaderDraw],
    viewport: [f32; 2],
) -> bool {
    if instances.iter().any(|i| matches!(i.kind(), None | Some(Kind::Effect | Kind::BackdropBlur))) {
        return false;
    }
    let mut clocks = shaders.iter().filter(|shader| shader.clock).peekable();
    clocks.peek().is_some()
        && clocks.all(|shader| covered(instances, shader.layer_instance as usize, viewport))
}

fn edges([x, y, w, h]: Bounds) -> Bounds {
    [x, y, x + w, y + h]
}

fn local(layer: &Instance) -> bool {
    layer.params[0] == 0.0 && layer.params[2] == 0.0 && layer.border[1] == 0.0
}

fn covered(instances: &[Instance], at: usize, viewport: [f32; 2]) -> bool {
    let Some(layer) = instances.get(at) else { return false };
    if layer.kind() != Some(Kind::Layer) || layer.params[3] != LAYER_SHADER_PARAM || !local(layer) {
        return false;
    }
    // Only enclosing scopes matter. An outer shader, turn or filter can move the output.
    let mut clip = intersect(layer.clip, [0.0, 0.0, viewport[0], viewport[1]]);
    let mut depth = 0usize;
    for i in instances[..at].iter().rev() {
        match i.kind() {
            Some(Kind::LayerEnd) => depth += 1,
            Some(Kind::Layer) if depth > 0 => depth -= 1,
            Some(Kind::Layer) => {
                if !local(i) || i.params[3] == LAYER_SHADER_PARAM { return false; }
                clip = intersect(clip, i.clip);
            }
            _ => {}
        }
    }
    if depth != 0 { return false; }
    let mut bounds = edges(layer.rect);
    for (index, i) in instances.iter().enumerate().skip(at + 1) {
        let [x0, y0, x1, y1] = match i.kind() {
            Some(Kind::Layer) => {
                if !local(i) { return false; }
                depth += 1;
                edges(i.rect)
            }
            Some(Kind::LayerEnd) if depth == 0 => {
                let [l, t, r, b] = intersect(bounds, clip);
                return l < r && t < b && covered_after(
                    &instances[index + 1..], [l.floor(), t.floor(), r.ceil(), b.ceil()],
                );
            }
            Some(Kind::LayerEnd) => {
                depth -= 1;
                continue;
            }
            _ => {
                let (l, t, r, b) = i.layer_bounds_non_scope();
                [l, t, r, b]
            }
        };
        bounds = [bounds[0].min(x0), bounds[1].min(y0), bounds[2].max(x1), bounds[3].max(y1)];
    }
    false
}

fn covered_after(later: &[Instance], bounds: Bounds) -> bool {
    // Bound work and stack space: a fragmented or deeply nested proof can fail safely.
    let mut clips = [bounds; 32];
    let mut depth = 0usize;
    let mut remaining = [bounds; 32];
    let mut count = 1;
    for i in later {
        match i.kind() {
            Some(Kind::Layer) => {
                if depth + 1 == clips.len() { return false; }
                clips[depth + 1] = if local(i) && i.fill[3] == 1.0 && i.fade == [0; 4]
                    && (i.params[3] == 1.0 || (i.params[3] == 0.0 && i.radii[3] == 0.0))
                {
                    let clip = intersect(clips[depth], i.clip);
                    if i.params[3] == 1.0 { intersect(clip, edges(i.rect)) } else { clip }
                } else {
                    [0.0; 4]
                };
                depth += 1;
            }
            // At depth zero we are leaving a shared ancestor of the shader and its cover.
            Some(Kind::LayerEnd) => depth = depth.saturating_sub(1),
            Some(Kind::Rect) if i.fill[3] == 1.0 && i.params[0] == 0.0 && i.params[2] == 0.0
                && i.params[3] == 1.0 && i.radii == [0.0; 4] && i.fade == [0; 4] && i.uv[2] >= 0.0 => {
                // Only whole pixels are opaque, even at a seam between adjacent rects.
                let [l, t, r, b] = intersect(intersect(edges(i.rect), i.clip), clips[depth]);
                let cover = [l.ceil(), t.ceil(), r.floor(), b.floor()];
                for at in (0..count).rev() {
                    let [x, y, u, v] = remaining[at];
                    let [l, t, r, b] = intersect(remaining[at], cover);
                    if l >= r || t >= b { continue; }
                    count -= 1;
                    remaining[at] = remaining[count];
                    for piece in [[x, y, u, t], [x, b, u, v], [x, t, l, b], [r, t, u, b]] {
                        if piece[0] < piece[2] && piece[1] < piece[3] {
                            if count == remaining.len() { return false; }
                            remaining[count] = piece;
                            count += 1;
                        }
                    }
                }
                if count == 0 { return true; }
            }
            _ => {}
        }
    }
    false
}
