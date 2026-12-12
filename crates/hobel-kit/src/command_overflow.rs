//! Width fitting for ordered command groups.

/// A single item or an indivisible group whose width includes its internal gaps.
#[derive(Clone, Copy, Debug)]
pub struct OverflowGroup {
    pub width: f32,
    pub priority: i32,
    pub pinned: bool,
}

/// Returns a mask of visible groups in input order. Larger priorities fit first,
/// with input order breaking ties. A pinned group that exceeds the budget moves
/// into overflow as well, so the caller can keep the trigger reachable.
pub fn fit_overflow(
    groups: &[OverflowGroup],
    available: f32,
    gap: f32,
    trigger: f32,
    force_trigger: bool,
) -> Vec<bool> {
    let gap = gap.max(0.0);
    let all =
        groups.iter().map(|group| group.width.max(0.0)).sum::<f32>() + gap * groups.len().saturating_sub(1) as f32;
    if !force_trigger && all <= available {
        return vec![true; groups.len()];
    }

    let mut budget = available.max(0.0) - trigger.max(0.0);
    let mut order: Vec<_> = (0..groups.len()).collect();
    order.sort_by(|&a, &b| {
        groups[b]
            .pinned
            .cmp(&groups[a].pinned)
            .then_with(|| groups[b].priority.cmp(&groups[a].priority))
            .then_with(|| a.cmp(&b))
    });
    let mut visible = vec![false; groups.len()];
    for index in order {
        let cost = groups[index].width.max(0.0) + gap;
        if cost <= budget {
            visible[index] = true;
            budget -= cost;
        }
    }
    visible
}

#[cfg(test)]
#[path = "command_overflow_tests.rs"]
mod tests;
