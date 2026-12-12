use super::*;

#[cfg(test)]
thread_local! { static ENCODED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) }; }

#[cfg(test)]
pub(super) fn note_encoded() { ENCODED.with(|n| n.set(n.get() + 1)); }

impl Renderer {
    pub(in crate::render) fn prepare_backdrop_blur(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, (vw, vh): (u32, u32)) {
        let any = self.effects.iter().any(|(_, i)| i.kind() == Some(Kind::BackdropBlur));
        if let Some(b) = &mut self.backdrop_blur { b.records.clear(); }
        if !any || vw == 0 || vh == 0 { return; }
        let staging = self.uploads.staging(device, queue);
        if self.backdrop_blur.is_none() {
            let mut blur = match self.harvest_warmed_backdrop_blur() {
                Some(warmed) => BackdropBlur::from_warmed(device, warmed),
                None => BackdropBlur::new(device, &self.bind_layout),
            };
            for bd in &self.backdrops { blur.bind_backdrop(device, bd.format, &bd.view); }
            self.backdrop_blur = Some(blur);
        }
        let Some(blur) = &mut self.backdrop_blur else { return };
        blur.ensure_composite(device, self.format);
        for (format, _) in &self.extra { blur.ensure_composite(device, *format); }
        if self.layers.targets.iter().any(Option::is_some) { blur.ensure_composite(device, layers::FORMAT); }
        let (corner, held) = self.backdrops.iter().find(|b| b.format == self.format)
            .map_or(([0.0; 2], [vw as f32, vh as f32]), |b| {
                ([b.origin[0] as f32, b.origin[1] as f32], [b.texture.width() as f32, b.texture.height() as f32])
            });
        let grouped = self.effects.iter().any(|(_, i)| i.kind() == Some(Kind::BackdropBlur) && unpack_u64_f32(i.uv) != 0)
            && self.surfaces.as_ref().is_none_or(|s| s.draws_nothing());
        let mut groups = grouped.then(|| captures(&self.effects, (vw, vh)));
        blur.placed.clear();
        let mut need = [STEP; 2];
        if let Some(groups) = &groups {
            for group in groups {
                let plan = group.plan;
                for (n, size) in need.iter_mut().zip(plan.size) { *n = (*n).max(size); }
                blur.placed.push((group.members[0], plan.levels, plan.share, plan.region, plan.origin));
            }
        } else {
            for (at, i) in self.effects.iter().filter(|(_, i)| i.kind() == Some(Kind::BackdropBlur)) {
                let Some(plan) = plan_region(i, (vw, vh)) else { continue };
                for (n, size) in need.iter_mut().zip(plan.size) { *n = (*n).max(size); }
                blur.placed.push((*at, plan.levels, plan.share, plan.region, plan.origin));
            }
        }
        if blur.placed.is_empty() { return; }
        let slots = blur.ensure_capacity(device, blur.placed.len(), &self.backdrops);
        blur.placed.truncate(slots);
        if let Some(groups) = &mut groups { groups.truncate(slots); }
        if blur.placed.is_empty() { return; }
        let cap = [vw, vh].map(|v| (v.div_ceil(2) + STEP).next_multiple_of(STEP));
        blur.ensure_pyramid(device, need, cap);
        let Some(pyramid_size) = blur.pyramid.as_ref().map(|p| p.size) else { return };
        let extent = [pyramid_size[0] as f32 * 2.0, pyramid_size[1] as f32 * 2.0];
        blur.levels.clear();
        blur.levels.resize(blur.placed.len() * SLOTS * SLOT as usize, 0);
        for (slot, &(at, n, share, region, origin)) in blur.placed.iter().enumerate() {
            let inside = [(region[0] - origin[0]) / extent[0], (region[1] - origin[1]) / extent[1],
                (region[2] - origin[0]) / extent[0], (region[3] - origin[1]) / extent[1]];
            let place = [origin[0], origin[1], extent[0], extent[1]];
            for m in 0..SLOTS {
                let (region, map) = if m == MIPS as usize {
                    ([(region[0] - corner[0]) / held[0], (region[1] - corner[1]) / held[1],
                        (region[2] - corner[0]) / held[0], (region[3] - corner[1]) / held[1]],
                     [extent[0] / held[0], extent[1] / held[1], (origin[0] - corner[0]) / held[0], (origin[1] - corner[1]) / held[1]])
                } else { (inside, [1.0, 1.0, 0.0, 0.0]) };
                let level = Level { w: [if m + 1 == n { share } else { 1.0 }, 0.0, 0.0, 0.0], region, map, place };
                let at = (slot * SLOTS + m) * SLOT as usize;
                blur.levels[at..at + std::mem::size_of::<Level>()].copy_from_slice(bytemuck::bytes_of(&level));
            }
            if let Some(groups) = &groups {
                for &at in &groups[slot].members { blur.records.push(Record { at, slot, levels: n, region, origin }); }
            } else {
                blur.records.push(Record { at, slot, levels: n, region, origin });
            }
        }
        staging.write_buffer(&blur.uniforms, 0, &blur.levels);
    }
}

pub(in crate::render) struct Capture {
    pub(in crate::render) members: Vec<u32>,
    pub(in crate::render) plan: Plan,
    bounds: [f32; 4],
    cost: f32,
    key: u64,
    sigma: f32,
    outputs: [f32; 4],
}

fn edges(rect: [f32; 4]) -> [f32; 4] {
    [rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]]
}

fn output_edges(rect: [f32; 4]) -> [f32; 4] {
    [rect[0] - 1.0, rect[1] - 1.0, rect[0] + rect[2] + 1.0, rect[1] + rect[3] + 1.0]
}

fn union(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn area(r: [f32; 4]) -> f32 {
    (r[2] - r[0]).max(0.0) * (r[3] - r[1]).max(0.0)
}

fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

pub(super) fn copy_region(region: [f32; 4]) -> [f32; 4] {
    // A bilinear tap clamped to the region edge still reads the neighboring texel.
    [region[0] - 1.0, region[1] - 1.0, region[2] + 1.0, region[3] + 1.0]
}

pub(in crate::render) fn captures(effects: &[(u32, Instance)], viewport: (u32, u32)) -> Vec<Capture> {
    let mut captures: Vec<Capture> = Vec::new();
    for &(at, instance) in effects {
        if instance.kind() != Some(Kind::BackdropBlur) { continue; }
        let Some(plan) = plan_region(&instance, viewport) else { continue };
        let key = unpack_u64_f32(instance.uv);
        let bounds = edges(instance.rect);
        let candidate = captures.last_mut().filter(|group| {
            key != 0 && group.key == key && group.sigma == instance.params[0]
                && group.members.last().is_some_and(|last| last.checked_add(1) == Some(at))
                && !overlaps(group.outputs, copy_region(plan.region))
        });
        if let Some(group) = candidate {
            let combined = union(group.bounds, bounds);
            let mut input = instance;
            input.rect = [combined[0], combined[1], combined[2] - combined[0], combined[3] - combined[1]];
            if let Some(combined_plan) = plan_region(&input, viewport)
                && area(combined_plan.region) <= group.cost + area(plan.region) {
                group.members.push(at);
                group.plan = combined_plan;
                group.bounds = combined;
                group.cost += area(plan.region);
                group.outputs = union(group.outputs, output_edges(instance.rect));
                continue;
            }
        }
        captures.push(Capture { members: vec![at], plan, bounds, cost: area(plan.region), key, sigma: instance.params[0], outputs: output_edges(instance.rect) });
    }
    captures
}

#[cfg(test)]
#[path = "backdrop_group_tests.rs"]
mod tests;
