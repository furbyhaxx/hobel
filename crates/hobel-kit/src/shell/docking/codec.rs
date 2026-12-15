use std::collections::HashSet;
use std::fmt::{self, Write};
use std::str::SplitAsciiWhitespace;

use super::model::{MAX_DEPTH, valid_ratio};
use super::stripe::ToolGroup;
use super::{
    DockLayoutError, DockNode, DockNodeId, DockTabId, DockingModel, LayoutSnapshot, MaximiseState, MaximiseTarget,
    SwitchCollapsePolicy, ToolStripeModel, ToolWindowId,
};
use crate::shell::SplitAxis;

const VERSION: &str = "dock1";

/// Failure to decode a saved workspace layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DockCodecError {
    /// This text does not start with a supported layout version.
    UnsupportedVersion,
    /// A field was missing, invalid, or followed by unrecognized data.
    Malformed,
    /// A tool appeared twice or a region or pane referenced a missing member.
    InvalidReference,
    /// The central tree did not satisfy workspace invariants.
    InvalidTree(DockLayoutError),
}

impl fmt::Display for DockCodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedVersion => f.write_str("unsupported docking layout version"),
            Self::Malformed => f.write_str("malformed docking layout"),
            Self::InvalidReference => f.write_str("invalid tool or pane reference in docking layout"),
            Self::InvalidTree(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for DockCodecError {}

impl DockingModel {
    /// Encodes the complete workspace, including the restore snapshot if maximised.
    /// Use the returned versioned text as an opaque value in the app's persistence layer.
    pub fn encode_layout(&self) -> String {
        let mut text = VERSION.to_owned();
        encode_topology(&mut text, &self.root, &self.stripes, self.focused);
        for tab in &self.detached {
            append(&mut text, format_args!(" {}", tab.0));
        }
        text.push_str(" .");
        match &self.maximise {
            MaximiseState::Normal => encode_target(&mut text, None),
            MaximiseState::Maximised { target, snapshot } => {
                encode_target(&mut text, Some(*target));
                encode_topology(&mut text, &snapshot.root, &snapshot.stripes, snapshot.focused);
            }
        }
        text
    }

    /// Decodes previously saved layout text, with no filesystem or platform dependency.
    pub fn decode_layout(text: &str) -> Result<Self, DockCodecError> {
        let mut parser = Parser(text.split_ascii_whitespace());
        if parser.0.next() != Some(VERSION) {
            return Err(DockCodecError::UnsupportedVersion);
        }
        let (mut root, stripes, focused) = parser.topology()?;
        let detached = parser.ids(DockTabId)?;
        let mut seen = HashSet::with_capacity(detached.len());
        for &tab in &detached {
            if !seen.insert(tab) {
                return Err(DockCodecError::InvalidTree(DockLayoutError::DuplicateTab(tab)));
            }
        }
        Self::validate_tree(&root, &mut seen).map_err(DockCodecError::InvalidTree)?;
        root.prune();
        check_target(focused, &root, &stripes)?;
        let maximise = if let Some(target) = parser.target()? {
            check_target(Some(target), &root, &stripes)?;
            let (mut root, stripes, focused) = parser.topology()?;
            let mut seen = detached.iter().copied().collect();
            Self::validate_tree(&root, &mut seen).map_err(DockCodecError::InvalidTree)?;
            root.prune();
            check_target(focused, &root, &stripes)?;
            MaximiseState::Maximised { target, snapshot: LayoutSnapshot { root, stripes: Box::new(stripes), focused } }
        } else {
            MaximiseState::Normal
        };
        if parser.0.next().is_some() {
            return Err(DockCodecError::Malformed);
        }
        Ok(Self { root, stripes, detached, focused, maximise })
    }
}

fn encode_topology(text: &mut String, root: &DockNode, stripes: &ToolStripeModel, focus: Option<MaximiseTarget>) {
    encode_node(text, root);
    let policy = usize::from(stripes.switch_policy == SwitchCollapsePolicy::ReopenLastOpen);
    append(text, format_args!(" {} {policy}", usize::from(stripes.stripe_labels)));
    for group in &stripes.groups {
        append(text, format_args!(" {:x}", group.ratio.to_bits()));
        for tool in [group.open, group.last_open] {
            if let Some(id) = tool {
                append(text, format_args!(" {}", id.0));
            } else {
                text.push_str(" -");
            }
        }
        for tool in &group.tools {
            append(text, format_args!(" {}", tool.0));
        }
        text.push_str(" .");
    }
    encode_target(text, focus);
}

fn encode_node(text: &mut String, node: &DockNode) {
    match node {
        DockNode::Tabs { id, tabs, active } => {
            append(text, format_args!(" t {} {active}", id.0));
            for tab in tabs {
                append(text, format_args!(" {}", tab.0));
            }
            text.push_str(" .");
        }
        DockNode::Split { id, axis, ratio, first, second } => {
            let tag = if *axis == SplitAxis::Horizontal { 'h' } else { 'v' };
            append(text, format_args!(" {tag} {} {:x}", id.0, ratio.to_bits()));
            encode_node(text, first);
            encode_node(text, second);
        }
    }
}

fn encode_target(text: &mut String, target: Option<MaximiseTarget>) {
    match target {
        None => text.push_str(" -"),
        Some(MaximiseTarget::Leaf(id)) => {
            append(text, format_args!(" l {}", id.0));
        }
        Some(MaximiseTarget::Tool(id)) => {
            append(text, format_args!(" w {}", id.0));
        }
    }
}

fn append(text: &mut String, args: fmt::Arguments<'_>) {
    // The writer is a String, and the formatters only write primitive numbers and tags.
    let _infallible = text.write_fmt(args);
}

fn check_target(
    target: Option<MaximiseTarget>,
    root: &DockNode,
    stripes: &ToolStripeModel,
) -> Result<(), DockCodecError> {
    match target {
        Some(MaximiseTarget::Leaf(id)) if !matches!(root.find(id), Some(DockNode::Tabs { .. })) => {
            Err(DockCodecError::InvalidReference)
        }
        Some(MaximiseTarget::Tool(id)) if stripes.slot_of(id).is_none() => Err(DockCodecError::InvalidReference),
        _ => Ok(()),
    }
}

struct Parser<'a>(SplitAsciiWhitespace<'a>);

impl<'a> Parser<'a> {
    fn token(&mut self) -> Result<&'a str, DockCodecError> {
        self.0.next().ok_or(DockCodecError::Malformed)
    }

    fn number(&mut self) -> Result<u64, DockCodecError> {
        parse_number(self.token()?)
    }

    fn toggle(&mut self) -> Result<bool, DockCodecError> {
        match self.token()? {
            "0" => Ok(false),
            "1" => Ok(true),
            _ => Err(DockCodecError::Malformed),
        }
    }

    fn tool(&mut self) -> Result<Option<ToolWindowId>, DockCodecError> {
        match self.token()? {
            "-" => Ok(None),
            token => Ok(Some(ToolWindowId(parse_number(token)?))),
        }
    }

    fn target(&mut self) -> Result<Option<MaximiseTarget>, DockCodecError> {
        match self.token()? {
            "-" => Ok(None),
            "l" => Ok(Some(MaximiseTarget::Leaf(DockNodeId(self.number()?)))),
            "w" => Ok(Some(MaximiseTarget::Tool(ToolWindowId(self.number()?)))),
            _ => Err(DockCodecError::Malformed),
        }
    }

    fn ids<T>(&mut self, map: impl Fn(u64) -> T) -> Result<Vec<T>, DockCodecError> {
        let mut ids = Vec::new();
        loop {
            let token = self.token()?;
            if token == "." {
                return Ok(ids);
            }
            ids.push(map(parse_number(token)?));
        }
    }

    fn ratio(&mut self) -> Result<f32, DockCodecError> {
        let bits = u32::from_str_radix(self.token()?, 16).map_err(|_| DockCodecError::Malformed)?;
        let ratio = f32::from_bits(bits);
        if !valid_ratio(ratio) {
            return Err(DockCodecError::Malformed);
        }
        Ok(ratio)
    }

    fn node(&mut self, depth: usize) -> Result<DockNode, DockCodecError> {
        if depth > MAX_DEPTH {
            return Err(DockCodecError::InvalidTree(DockLayoutError::TooDeep));
        }
        let tag = self.token()?;
        let id = DockNodeId(self.number()?);
        match tag {
            "t" => {
                let active = self.number()?;
                let tabs = self.ids(DockTabId)?;
                if active >= tabs.len().max(1) as u64 {
                    return Err(DockCodecError::InvalidTree(DockLayoutError::InvalidActive(id)));
                }
                Ok(DockNode::Tabs { id, active: active as usize, tabs })
            }
            "h" | "v" => {
                let axis = if tag == "h" { SplitAxis::Horizontal } else { SplitAxis::Vertical };
                let ratio = self.ratio()?;
                let first = Box::new(self.node(depth + 1)?);
                let second = Box::new(self.node(depth + 1)?);
                Ok(DockNode::Split { id, axis, ratio, first, second })
            }
            _ => Err(DockCodecError::Malformed),
        }
    }

    fn topology(&mut self) -> Result<(DockNode, ToolStripeModel, Option<MaximiseTarget>), DockCodecError> {
        let root = self.node(0)?;
        let stripe_labels = self.toggle()?;
        let switch_policy =
            if self.toggle()? { SwitchCollapsePolicy::ReopenLastOpen } else { SwitchCollapsePolicy::StayCollapsed };
        let mut groups = ToolStripeModel::default().groups;
        let mut seen = HashSet::new();
        for group in &mut groups {
            let ratio = self.ratio()?;
            let open = self.tool()?;
            let last_open = self.tool()?;
            let tools = self.ids(ToolWindowId)?;
            if tools.iter().any(|&tool| !seen.insert(tool))
                || [open, last_open].into_iter().flatten().any(|id| !tools.contains(&id))
                || open.is_some_and(|id| last_open != Some(id))
            {
                return Err(DockCodecError::InvalidReference);
            }
            *group = ToolGroup { tools, open, last_open, ratio };
        }
        Ok((root, ToolStripeModel { groups, stripe_labels, switch_policy }, self.target()?))
    }
}

fn parse_number(token: &str) -> Result<u64, DockCodecError> {
    token.parse().map_err(|_| DockCodecError::Malformed)
}
