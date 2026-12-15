//! Run with `--scene drawer`, `sheet`, `dock-morph` or `maximise`; append `-reduced` to reduce motion.
use hobel::{App, AppSpec, Cx, El, MotionIntent, PrewarmEffects, col, el, text};
use hobel_islands::{
    EditorTab, IslandsShell, IslandsTheme, IslandsTransition, IslandsWorkspace, PermissionDock,
    QuestionnaireDock,
    mobile::{IslandsBottomSheet, IslandsDrawer},
};
use hobel_kit::{
    BottomSheetState, NavigationDrawerState, SheetDetent, SplitAxis,
    headless::questionnaire::{
        ActiveSlotState, DockItem, DockQueueEvent, DockQueueState, Question, QuestionKind,
        QuestionOption, QuestionnaireModel, QuestionnaireState,
    },
    shell::{DockNode, DockNodeId, DockTabId, DockingModel, ToolStripeItem, ToolStripeModel},
};

#[derive(Clone, Copy, Default)]
enum Scene {
    #[default]
    Drawer,
    Sheet,
    DockMorph,
    Maximise,
}

struct Lab {
    scene: Scene,
    reduced: bool,
    drawer: NavigationDrawerState,
    sheet: BottomSheetState,
    queue: DockQueueState<u8>,
    workspace: IslandsWorkspace,
}

impl Lab {
    fn new() -> Self {
        let pane = |id| {
            Box::new(DockNode::Tabs {
                id: DockNodeId(id),
                tabs: vec![DockTabId(id)],
                active: 0,
            })
        };
        let split = DockNode::Split {
            id: DockNodeId(3),
            axis: SplitAxis::Horizontal,
            ratio: 0.5,
            first: pane(1),
            second: pane(2),
        };
        let Ok(model) = DockingModel::new(split, ToolStripeModel::default()) else {
            panic!("Invalid workspace")
        };
        Self {
            scene: Scene::default(),
            reduced: false,
            drawer: NavigationDrawerState::default(),
            sheet: BottomSheetState::default(),
            queue: DockQueueState::default(),
            workspace: IslandsWorkspace::new(model),
        }
    }

    fn ask(&mut self) {
        let options = ["Personal", "Shared"].map(|label| QuestionOption {
            id: label.into(),
            label: label.into(),
            detail: None,
            recommended: false,
            has_preview: false,
        });
        let Ok(model) = QuestionnaireModel::new(vec![Question {
            label: "Choose a workspace".into(),
            kind: QuestionKind::Single,
            required: true,
            allow_custom: false,
            options: options.into(),
        }]) else {
            panic!("Invalid workspace question")
        };
        let item = DockItem::AsyncQuestionnaire(Box::new(QuestionnaireState::new(model)));
        assert!(self.queue.enqueue(1, item).is_ok());
    }

    fn finish(&mut self, id: u8) {
        assert!(self.queue.step(DockQueueEvent::Remove(id)).is_ok());
    }

    fn docks(&self, theme: IslandsTheme, height: f32) -> El {
        let kit = theme.kit();
        let slot = self.queue.active_slot();
        let mut page = col().w_full().h_full().fill(theme.tokens().island);
        if theme.immediate_presence() {
            page = page
                .instant_changes()
                .motion_intent(MotionIntent::CUT | MotionIntent::STEP);
        }
        if slot != ActiveSlotState::Showing(&2) {
            let empty = slot == ActiveSlotState::Empty;
            let button = theme
                .filled_button(&kit, "Next request")
                .on_press(move |s: &mut Self| {
                    if empty {
                        s.ask();
                    } else {
                        assert!(s.queue.enqueue(2, DockItem::Permission).is_ok());
                    }
                })
                .build(&kit)
                .key("request");
            page = page.child(button);
        }
        page = page.child(el().grow(1.));
        let dock = match slot {
            ActiveSlotState::Empty => return page,
            ActiveSlotState::Showing(&2) => {
                PermissionDock::new("Workspace", "Allow access to project files?")
                    .action("Allow", "A", |s: &mut Self, _| s.finish(2))
                    .build(theme, height)
            }
            _ => QuestionnaireDock::new(
                "question",
                &self.queue,
                |s: &mut Self| &mut s.queue,
                |s, id, _| s.finish(*id),
            )
            .build(theme, height),
        };
        page.child(
            col()
                .key("dock")
                .w_full()
                .clip_soft(0.)
                .motion(theme.spring(IslandsTransition::DockMorph))
                .transition(theme.transition(IslandsTransition::Overlay))
                .child(
                    dock.instant_changes()
                        .transition(theme.transition(IslandsTransition::DockMorph))
                        .enter_delay(if theme.immediate_presence() { 0. } else { 0.1 }),
                ),
        )
    }
}

fn view(s: &Lab, cx: &mut Cx<Lab>) -> El {
    if s.reduced {
        cx.reduced_motion(true);
    }
    let theme = IslandsTheme::default().for_window(cx);
    match s.scene {
        Scene::Drawer | Scene::Sheet => {
            let kit = theme.kit();
            let drawer = matches!(s.scene, Scene::Drawer);
            let trigger = theme
                .filled_button(
                    &kit,
                    if drawer {
                        "Open navigation"
                    } else {
                        "Show tabs"
                    },
                )
                .on_press_tx(move |s: &mut Lab, tx| {
                    if theme.immediate_presence() {
                        tx.instant();
                    }
                    if drawer {
                        s.drawer.open();
                    } else {
                        s.sheet.open(SheetDetent::Half);
                    }
                })
                .build(&kit)
                .w(200.)
                .min_h(44.)
                .key("open");
            let page = col()
                .w_full()
                .h_full()
                .fill(theme.tokens().frame)
                .center()
                .child(trigger);
            cx.push_overlay(text("Workspace").pin(Some(16.), Some(72.), None, None));
            if drawer {
                IslandsDrawer::new("drawer", "Workspace", &s.drawer, "open", |s: &mut Lab| {
                    &mut s.drawer
                })
                .footer(text("Project files"))
                .build(page, &theme, cx)
            } else {
                IslandsBottomSheet::new("sheet", "Tabs", &s.sheet, "open", |s: &mut Lab| {
                    &mut s.sheet
                })
                .child(text("Project files"))
                .mount(&theme, cx);
                page
            }
        }
        Scene::DockMorph => s.docks(theme, cx.window_size().1),
        Scene::Maximise => IslandsShell::new("desk", &s.workspace, |s: &mut Lab| &mut s.workspace)
            .build(
                cx,
                theme,
                |id| EditorTab {
                    title: format!("Page {}", id.0),
                    dirty: false,
                    pinned: false,
                },
                |_| ToolStripeItem::new("Files", &hobel_icons::FOLDER),
                |_| text("Document"),
            ),
    }
}

fn main() {
    App::new(AppSpec {
        scenes: &[
            ("drawer", |s: &mut Lab| s.scene = Scene::Drawer),
            ("sheet", |s| s.scene = Scene::Sheet),
            ("dock-morph", |s| s.scene = Scene::DockMorph),
            ("maximise", |s| s.scene = Scene::Maximise),
            ("drawer-reduced", |s| {
                s.scene = Scene::Drawer;
                s.reduced = true;
            }),
            ("sheet-reduced", |s| {
                s.scene = Scene::Sheet;
                s.reduced = true;
            }),
            ("dock-morph-reduced", |s| {
                s.scene = Scene::DockMorph;
                s.reduced = true;
            }),
            ("maximise-reduced", |s| {
                s.scene = Scene::Maximise;
                s.reduced = true;
            }),
        ],
        ..AppSpec::new("Islands motion lab", (1280., 800.), Lab::new, view)
    })
    .prewarm_effects(PrewarmEffects::ISOLATION)
    .run();
}
