//! Details shared by live snapshots and `--tree`.

use crate::runtime::{ElementInfo, RuntimeCore, prop_name};
use serde_json::{Value, json};
use taffy::style::CompactLength;

fn length(raw: CompactLength) -> Value {
    match raw.tag() {
        CompactLength::LENGTH_TAG => raw.value().into(),
        CompactLength::PERCENT_TAG => format!("{}%", raw.value() * 100.).into(),
        _ => "auto".into(),
    }
}

impl RuntimeCore {
    pub(crate) fn inspection_details(&self, elements: &[ElementInfo], tree: &mut Value) {
        tree["safeArea"] = json!(self.host.safe_area.unwrap_or_default());
        tree["keyboardInset"] = self.host.keyboard_inset.into();
        let rows = tree["elements"].as_array_mut().unwrap();
        let mut indices = vec![None; self.tree.nodes.len()];
        let presented = self
            .tree
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| self.scene.presented(n.id).is_some());
        for (row, (i, node)) in presented.enumerate() {
            indices[i] = Some(row);
            let v = &mut rows[row];
            if let Some(site) = node.source {
                v["source"] = format!("{}:{}", site.file(), site.line()).into();
            }
            v["paint"] = self.paint_reuse(i).into();
            if !elements[row].exiting && self.commit.layout.mounted_node_index(node.id.0) == Some(i)
            {
                let style = self.commit.layout.style(node.taffy).to_style();
                let b = self.commit.layout.box_layout(node.taffy);
                let [l, t, r, bottom] = b.inset;
                let m = style.margin;
                let p = style.padding;
                let border = style.border;
                v["box"] = json!({
                    "margin": ([m.left, m.top, m.right, m.bottom].map(|v| length(v.into_raw()))),
                    "padding": ([p.left, p.top, p.right, p.bottom].map(|v| length(v.into_raw()))),
                    "border": ([border.left, border.top, border.right, border.bottom].map(|v| length(v.into_raw()))),
                    "inset": b.inset,
                    "content": [l, t, (b.w-l-r).max(0.), (b.h-t-bottom).max(0.)],
                    "display": format!("{:?}", style.display), "direction": format!("{:?}", style.flex_direction),
                    "position": format!("{:?}", style.position),
                });
            }
        }
        for v in rows.iter_mut() {
            v["children"] = Value::Array(Vec::new());
        }
        for (i, e) in elements.iter().enumerate() {
            let parent = e.parent.and_then(|p| indices.get(p).copied().flatten());
            rows[i]["parent"] = json!(parent);
            if let Some(parent) = parent {
                rows[parent]["children"]
                    .as_array_mut()
                    .unwrap()
                    .push(i.into());
            }
        }
        let by_access_id: crate::runtime::HashMap<_, _> = self.tree.nodes.iter().zip(&indices)
            .filter_map(|(node, row)| Some((crate::a11y::tree::element_id(node.id), (*row)?)))
            .collect();
        let accessibility = crate::a11y::dump::json_with_nodes(&self.accessibility_tree(), false, |id, fields| {
            if let Some(&row) = by_access_id.get(&id) {
                rows[row]["accessibility"] = fields.clone();
            }
        });
        for (id, prop) in self.scene.store().active() {
            if let Some(&i) = self.tree.node_index.get(&id)
                && let Some(row) = indices[i]
            {
                let springs = &mut rows[row]["activeSprings"];
                if springs.is_null() {
                    *springs = Value::Array(Vec::new());
                }
                springs
                    .as_array_mut()
                    .unwrap()
                    .push(prop_name(prop.0).into());
            }
        }
        tree["accessibility"] = accessibility;
        if let Some(stats) = self.surface_stats() {
            tree["surface"] =
                json!({"redraws": stats.totals.redraws, "presents": stats.totals.presents});
        }
    }
}
