use crate::render::{ElementShaderDraw, Instance, Kind};

pub(super) fn all_covered(
    instances: &[Instance],
    shaders: &[ElementShaderDraw],
    viewport: [f32; 2],
) -> bool {
    if instances
        .iter()
        .any(|i| matches!(i.kind(), None | Some(Kind::Effect | Kind::BackdropBlur)))
    {
        return false;
    }
    let mut clocks = shaders.iter().filter(|shader| shader.clock).peekable();
    clocks.peek().is_some()
        && clocks.all(|shader| covered(instances, shader.layer_instance as usize, viewport))
}

fn covered(instances: &[Instance], at: usize, viewport: [f32; 2]) -> bool {
    let Some(layer) = instances.get(at) else {
        return false;
    };
    if layer.kind() != Some(Kind::Layer) || layer.params[2] != 0.0 || layer.border[1] != 0.0 {
        return false;
    }
    let mut depth = 0usize;
    for i in &instances[..at] {
        match i.kind() {
            Some(Kind::Layer) => depth += 1,
            Some(Kind::LayerEnd) => {
                let Some(next) = depth.checked_sub(1) else {
                    return false;
                };
                depth = next;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return false;
    }
    let mut bounds = [
        layer.rect[0],
        layer.rect[1],
        layer.rect[0] + layer.rect[2],
        layer.rect[1] + layer.rect[3],
    ];
    let mut end = None;
    for (index, i) in instances.iter().enumerate().skip(at + 1) {
        match i.kind() {
            Some(Kind::Layer) => return false,
            Some(Kind::LayerEnd) => {
                end = Some(index);
                break;
            }
            _ => {
                let (x0, y0, x1, y1) = i.layer_bounds_non_scope();
                bounds = [
                    bounds[0].min(x0),
                    bounds[1].min(y0),
                    bounds[2].max(x1),
                    bounds[3].max(y1),
                ];
            }
        }
    }
    let Some(end) = end else { return false };
    bounds = [
        bounds[0].max(0.0),
        bounds[1].max(0.0),
        bounds[2].min(viewport[0]),
        bounds[3].min(viewport[1]),
    ];
    if bounds[2] <= bounds[0] || bounds[3] <= bounds[1] {
        return false;
    }
    for i in &instances[end + 1..] {
        match i.kind() {
            Some(Kind::Layer) => depth += 1,
            Some(Kind::LayerEnd) => {
                let Some(next) = depth.checked_sub(1) else {
                    return false;
                };
                depth = next;
            }
            Some(Kind::Rect) if depth == 0 && opaque_cover(i, bounds) => return true,
            _ => {}
        }
    }
    false
}

fn opaque_cover(i: &Instance, b: [f32; 4]) -> bool {
    let r = i.rect;
    i.fill[3] >= 1.0
        && i.params[0] == 0.0
        && i.params[2] == 0.0
        && i.params[3] == 1.0
        && i.radii == [0.0; 4]
        && i.fade == [0; 4]
        && r[0] <= b[0] - 2.0
        && r[1] <= b[1] - 2.0
        && r[0] + r[2] >= b[2] + 2.0
        && r[1] + r[3] >= b[3] + 2.0
        && i.clip[0] <= b[0] - 1.0
        && i.clip[1] <= b[1] - 1.0
        && i.clip[2] >= b[2] + 1.0
        && i.clip[3] >= b[3] + 1.0
}
