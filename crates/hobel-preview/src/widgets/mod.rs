//! Built-in and custom widget registration for `hobel-preview`.

mod display;
mod fluent;
mod inputs;
mod islands;
mod rich;

use std::cell::RefCell;
use std::rc::Rc;

use hobel::El;
use hobel_script::{Data, HostNode, NodeArgs, ScriptOptions};

use crate::catalog::{ThemeMeta, WidgetMeta};
use crate::store::WidgetStore;
use crate::surface::Viewport;
use crate::theme::{CustomTheme, PreviewTheme, ResolvedTheme};

/// Context passed to custom Rust widget builders registered via [`PreviewRegistry::widget`].
pub struct WidgetContext {
    /// The surface's resolved theme, its type ramp scaled to the viewport's text size.
    pub theme: ResolvedTheme,
    /// The surface's stateful widget values.
    pub store: WidgetStore,
    /// Dark appearance.
    pub dark: bool,
    /// Reduced motion.
    pub reduced_motion: bool,
}

type CustomWidgetFn = Rc<dyn Fn(&mut NodeArgs, &WidgetContext) -> Result<El, String>>;

/// Custom Rust widget registered by a downstream app player.
#[derive(Clone)]
pub struct CustomWidget {
    pub meta: WidgetMeta,
    pub builder: CustomWidgetFn,
}

/// Extensible widget & theme registry shared between [`crate::PreviewApp`] and `hobel-script`.
#[derive(Clone, Default)]
pub struct PreviewRegistry {
    pub(crate) custom_widgets: Vec<CustomWidget>,
    pub(crate) raw_nodes: Vec<HostNode>,
    pub(crate) custom_themes: Vec<CustomTheme>,
    pub(crate) custom_theme_meta: Vec<ThemeMeta>,
}

impl PreviewRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a custom Rust widget with catalog metadata and access to the resolved theme and
    /// host-owned [`WidgetStore`].
    pub fn widget(
        &mut self,
        meta: WidgetMeta,
        builder: impl Fn(&mut NodeArgs, &WidgetContext) -> Result<El, String> + 'static,
    ) -> &mut Self {
        self.custom_widgets.push(CustomWidget {
            meta,
            builder: Rc::new(builder),
        });
        self
    }

    /// Registers a raw [`HostNode`] directly onto `@hobel/ui`.
    pub fn host_node(&mut self, node: HostNode) -> &mut Self {
        self.raw_nodes.push(node);
        self
    }

    /// Registers a custom theme selectable via `--theme <name>` and the toolbar switcher.
    pub fn theme(
        &mut self,
        name: impl Into<String>,
        description: impl Into<String>,
        kit: impl Fn(bool) -> hobel_kit::Kit + 'static,
        palette: Option<hobel_script::Palette>,
    ) -> &mut Self {
        let name = name.into();
        self.custom_theme_meta.push(ThemeMeta {
            id: name.to_ascii_lowercase(),
            label: name.clone(),
            description: description.into(),
        });
        self.custom_themes.push(CustomTheme {
            name,
            kit: Rc::new(kit),
            palette,
        });
        self
    }

    /// Returns custom widget metadata for `--catalog`.
    pub fn custom_widget_meta(&self) -> Vec<WidgetMeta> {
        self.custom_widgets.iter().map(|w| w.meta.clone()).collect()
    }

    /// Returns custom theme metadata for `--catalog`.
    pub fn custom_theme_meta(&self) -> &[ThemeMeta] {
        &self.custom_theme_meta
    }
}

/// Shared runtime environment captured by built-in and custom widget closures.
#[derive(Clone)]
pub(crate) struct WidgetEnv {
    pub(crate) tokens: crate::tokens::SharedTokens,
    pub(crate) active_theme: Rc<RefCell<PreviewTheme>>,
    pub(crate) custom_themes: Rc<Vec<CustomTheme>>,
    pub(crate) store: WidgetStore,
    pub(crate) viewport: Rc<RefCell<Viewport>>,
}

impl WidgetEnv {
    pub(crate) fn resolved(&self, args: &NodeArgs) -> ResolvedTheme {
        let current = self.active_theme.borrow().clone();
        let text_scale = self.viewport.borrow().text_scale;
        ResolvedTheme::resolve(&current, args.dark(), &self.custom_themes)
            .with_tokens(self.tokens.borrow().mode(args.dark()))
            .text_scaled(text_scale)
    }

    pub(crate) fn context(&self, args: &NodeArgs) -> WidgetContext {
        WidgetContext {
            theme: self.resolved(args),
            store: self.store.clone(),
            dark: args.dark(),
            reduced_motion: args.reduced_motion(),
        }
    }
}

/// Registers every built-in widget (Kit/OpenCode/Fluent/Islands adaptive + explicit Fluent +
/// explicit Islands + rich Markdown/Mermaid/Charts) plus all custom widgets from `registry`.
/// Handlers take the host app's state `S` only to satisfy the element API; they act on the
/// surface's own store and script.
pub(crate) fn register_all_widgets<S: 'static>(
    mut opts: ScriptOptions,
    env: &WidgetEnv,
    registry: &PreviewRegistry,
) -> ScriptOptions {
    let env = env.clone();

    opts = inputs::register::<S>(opts, &env);
    opts = display::register::<S>(opts, &env);
    opts = rich::register::<S>(opts, &env);
    opts = fluent::register::<S>(opts, &env);
    opts = islands::register::<S>(opts, &env);

    for custom in &registry.custom_widgets {
        let env_c = env.clone();
        let builder = Rc::clone(&custom.builder);
        let name = custom.meta.name.clone();
        opts = opts.node(HostNode::new(name, move |args| {
            let ctx = env_c.context(args);
            builder(args, &ctx)
        }));
    }

    for node in &registry.raw_nodes {
        opts = opts.node(node.clone());
    }

    opts
}

/// Extracts an explicit string `key` prop, returning a helpful error when missing on stateful nodes.
pub(crate) fn require_key(args: &NodeArgs, widget_name: &str) -> Result<String, String> {
    args.string("key")
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| format!("ui.{widget_name} requires a non-empty `key` prop to preserve state across reloads"))
}

/// Parses an array of `{ value, label, description? }` objects or plain strings from a `Data` prop.
pub(crate) struct OptionItem {
    pub(crate) value: String,
    pub(crate) label: String,
    pub(crate) description: Option<String>,
}

pub(crate) fn parse_options(data: Option<Data>) -> Vec<OptionItem> {
    let Some(Data::List(items)) = data else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|item| match item {
            Data::String(s) => Some(OptionItem {
                label: s.clone(),
                value: s,
                description: None,
            }),
            Data::Integer(n) => {
                let s = n.to_string();
                Some(OptionItem {
                    label: s.clone(),
                    value: s,
                    description: None,
                })
            }
            Data::Map(_) => {
                let value = item
                    .get("value")
                    .as_str()
                    .or_else(|| item.get("id").as_str())
                    .or_else(|| item.get("label").as_str())
                    .map(str::to_owned)?;
                let label = item
                    .get("label")
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| value.clone());
                let description = item.get("description").as_str().map(str::to_owned);
                Some(OptionItem {
                    value,
                    label,
                    description,
                })
            }
            _ => None,
        })
        .collect()
}

/// Reads label text from either the `label` prop or the element's text content.
pub(crate) fn text_or_prop(args: &NodeArgs, prop: &str) -> String {
    args.string(prop)
        .or_else(|| args.content())
        .unwrap_or_default()
        .to_owned()
}
