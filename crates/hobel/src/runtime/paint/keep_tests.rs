use super::*;
use crate::{col, el, row, text, Color, Cx, El, Env, Runtime, TextStyle};

#[test]
fn held_header_after_dropping_sticky_never_copies_stale_paint() {
    use crate::{GrowthSpec, ScrollSpec};

    const STEPS: usize = 40;
    const STEP_H: f32 = 28.0;
    const HDR_H: f32 = 28.0;
    const GROUP_TOP: f32 = 200.0;

    #[derive(Clone, Copy)]
    struct Fold {
        open: bool,
        sticky_shut: bool,
        drop_steps: bool,
        virtualized: bool,
    }

    fn build_group(s: &Fold) -> El {
        let shown = if s.open { STEPS } else { 0 };
        let mut hdr = row()
            .key("hdr")
            .w_full()
            .h(HDR_H)
            .fill(Color {
                r: 0.25,
                g: 0.35,
                b: 0.55,
                a: 1.0,
            })
            .on_press(|_: &mut Fold| {})
            .child(text("Section header").font(TextStyle::new(12.0, 600.0)));
        if shown > 0 || s.sticky_shut {
            hdr = hdr.sticky_top(0.0);
        }
        let mut g = col().key("group").w_full().child(hdr);
        let laid = if s.drop_steps { shown } else { STEPS };
        if laid > 0 {
            let steps = col()
                .key("steps")
                .w_full()
                .children((0..laid).map(|k| el().key(format!("step-{k}")).w_full().h(STEP_H)));
            let held = col().key("steps-box").w_full();
            g = g.child(if shown == laid { held } else { held.h(0.0) }.child(steps));
        }
        g
    }

    fn build_row(s: &Fold, i: usize) -> El {
        match i {
            0 => el().key("before").w_full().h(GROUP_TOP),
            1 => col().key("turn").w_full().child(build_group(s)),
            2 => el().key("after").w_full().h(100.0).fill(Color {
                r: 0.15,
                g: 0.15,
                b: 0.18,
                a: 1.0,
            }),
            _ => el().key("tail").w_full().h(100.0),
        }
    }

    fn view(s: &Fold, _: &mut Cx<Fold>) -> El {
        let mut stack = col().key("stack").w_full().growth(GrowthSpec::default());
        if s.virtualized {
            let keys = ["before", "turn", "after", "tail"];
            stack = stack.virtual_rows(4, 100.0, move |_: &Fold, i| keys[i].into(), build_row);
        } else {
            for i in 0..4 {
                stack = stack.child(build_row(s, i));
            }
        }
        col()
            .key("scroll")
            .size(300.0, 200.0)
            .scroll(ScrollSpec { stick_bottom: true })
            .child(stack)
    }

    for sticky_shut in [false, true] {
        for drop_steps in [false, true] {
            for virtualized in [false, true] {
                let init = Fold {
                    open: true,
                    sticky_shut,
                    drop_steps,
                    virtualized,
                };
                let setup = || {
                    let mut rt = Runtime::new(init, view, (300.0, 200.0), Env::new(true, 1.0));
                    rt.frame(0.0);
                    rt.update(|_, tx| tx.scroll_to_instant("scroll", 0.0, GROUP_TOP + 500.0));
                    for _ in 0..4 {
                        rt.frame(1.0 / 120.0);
                    }
                    rt.update(|s, tx| {
                        s.open = false;
                        tx.keep_on_screen("hdr");
                    });
                    rt
                };

                // 1. Debug verify mode must record zero keep_check mismatches.
                let mut rt_dbg = setup();
                for f in 0..180 {
                    rt_dbg.frame(1.0 / 120.0);
                    assert_eq!(
                        rt_dbg.core().paint.keep.check_mismatches,
                        0,
                        "sticky_shut={sticky_shut} drop_steps={drop_steps} virtualized={virtualized} frame={f}: debug keep_check mismatch"
                    );
                }

                // 2. Release-like mode (force_copy = true) must match a full unskipped paint bit-for-bit.
                let mut rt_copy = setup();
                let mut rt_fresh = setup();
                rt_copy.core_mut().paint.keep.force_copy = true;
                for f in 0..180 {
                    rt_copy.frame(1.0 / 120.0);
                    rt_fresh.core_mut().paint.keep.off_once = true;
                    rt_fresh.frame(1.0 / 120.0);
                    let a = bytemuck::cast_slice::<Instance, u8>(&rt_copy.core().instances);
                    let b = bytemuck::cast_slice::<Instance, u8>(&rt_fresh.core().instances);
                    assert_eq!(
                        a, b,
                        "sticky_shut={sticky_shut} drop_steps={drop_steps} virtualized={virtualized} frame={f}: release-mode PaintKeep instances differ from full paint"
                    );
                    assert_eq!(
                        rt_copy.core().hit.hits,
                        rt_fresh.core().hit.hits,
                        "sticky_shut={sticky_shut} drop_steps={drop_steps} virtualized={virtualized} frame={f}: hits differ"
                    );
                    assert_eq!(
                        rt_copy.core().paint.drawn,
                        rt_fresh.core().paint.drawn,
                        "sticky_shut={sticky_shut} drop_steps={drop_steps} virtualized={virtualized} frame={f}: drawn rects differ"
                    );
                    assert_eq!(
                        rt_copy.core().scroll.stuck,
                        rt_fresh.core().scroll.stuck,
                        "sticky_shut={sticky_shut} drop_steps={drop_steps} virtualized={virtualized} frame={f}: scroll.stuck differs"
                    );
                    assert_eq!(
                        rt_copy.core().scroll.sticky_frame,
                        rt_fresh.core().scroll.sticky_frame,
                        "sticky_shut={sticky_shut} drop_steps={drop_steps} virtualized={virtualized} frame={f}: sticky_frame differs"
                    );
                }
            }
        }
    }
}

#[test]
fn record_mismatch_counts_both_plain_and_scroll_and_enforces_strict_policy() {
    // Downstream debug builds (is_test = false) must never panic by default.
    assert!(!should_panic_on_mismatch(false, false, None));
    assert!(!should_panic_on_mismatch(false, false, Some("0")));
    assert!(!should_panic_on_mismatch(false, false, Some("2")));
    assert!(should_panic_on_mismatch(false, false, Some("1")));
    assert!(should_panic_on_mismatch(true, false, None));
    assert!(should_panic_on_mismatch(true, false, Some("0")));

    // Hobel's own unit tests (is_test = true) panic unless explicitly opted out with "0".
    assert!(should_panic_on_mismatch(false, true, None));
    assert!(should_panic_on_mismatch(false, true, Some("1")));
    assert!(!should_panic_on_mismatch(false, true, Some("0")));
    assert!(should_panic_on_mismatch(true, true, Some("0")));

    // Normal dev/debug app runs (is_test = false) actually copy cached subtrees unless opted into
    // verification via `set_paint_keep_strict`, `HOBEL_PAINT_KEEP_STRICT=1`, or `HOBEL_PAINT_KEEP_VERIFY=1`.
    assert!(!should_verify_copy(false, false, None, None));
    assert!(should_verify_copy(true, false, None, None));
    assert!(should_verify_copy(false, false, Some("1"), None));
    assert!(should_verify_copy(false, false, None, Some("1")));
    assert!(should_verify_copy(false, true, None, None));
    assert!(!should_verify_copy(false, true, Some("0"), None));

    let mut rt = Runtime::new((), |_: &(), _| el(), (200.0, 120.0), Env::new(true, 1.0));
    assert_eq!(rt.paint_keep_mismatches(), 0);
    assert!(!rt.core().paint.keep.strict_check);
    rt.set_paint_keep_strict(true);
    assert!(rt.core().paint.keep.strict_check);
    rt.set_paint_keep_strict(false);
    assert!(!rt.core().paint.keep.strict_check);

    // With allow_check_mismatch, both unshifted and scroll-shifted mismatches increment the unified counter without panicking.
    rt.core_mut().paint.keep.allow_check_mismatch = true;
    rt.core_mut()
        .paint
        .keep
        .record_mismatch(false, "root/a", &["instances"]);
    assert_eq!(rt.core().paint.keep.check_mismatches, 1);
    assert_eq!(rt.core().paint.keep.verify_mismatches, 0);
    assert_eq!(rt.paint_keep_mismatches(), 1);
    assert_eq!(rt.core().paint.keep_check_mismatches(), 1);

    rt.core_mut()
        .paint
        .keep
        .record_mismatch(true, "root/b", &["drawn rects", "hits"]);
    assert_eq!(rt.core().paint.keep.check_mismatches, 1);
    assert_eq!(rt.core().paint.keep.verify_mismatches, 1);
    assert_eq!(rt.paint_keep_mismatches(), 2);
    assert_eq!(rt.core().paint.keep_check_mismatches(), 2);

    // With allow_check_mismatch off and strict mode on, both plain and scroll mismatches panic with the diagnostic.
    rt.core_mut().paint.keep.allow_check_mismatch = false;
    rt.set_paint_keep_strict(true);
    let plain_panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        rt.core_mut()
            .paint
            .keep
            .record_mismatch(false, "root/a", &["instances"]);
    }))
    .expect_err("plain mismatch must panic in strict mode");
    let plain_msg = plain_panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| plain_panic.downcast_ref::<&str>().copied())
        .unwrap_or("");
    assert_eq!(
        plain_msg,
        "hobel: paint keep: root/a would have copied what differs: instances (set HOBEL_PAINT_KEEP_STRICT=1 to panic)"
    );
    assert_eq!(rt.paint_keep_mismatches(), 3);

    let scroll_panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        rt.core_mut()
            .paint
            .keep
            .record_mismatch(true, "root/b", &["drawn rects", "hits"]);
    }))
    .expect_err("scroll mismatch must panic in strict mode");
    let scroll_msg = scroll_panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| scroll_panic.downcast_ref::<&str>().copied())
        .unwrap_or("");
    assert_eq!(
        scroll_msg,
        "hobel: paint keep (scroll): root/b would have copied what differs: drawn rects, hits (set HOBEL_PAINT_KEEP_STRICT=1 to panic)"
    );
    assert_eq!(rt.paint_keep_mismatches(), 4);
}

#[test]
fn exiting_child_in_tree_order_never_leaks_ghost_instances_after_unmount() {
    use crate::ScrollSpec;

    struct Swap {
        custom: bool,
    }

    fn view(s: &Swap, _: &mut Cx<Swap>) -> El {
        let content = if s.custom {
            row()
                .key("old")
                .size(120.0, 24.0)
                .fill(Color {
                    r: 0.9,
                    g: 0.2,
                    b: 0.2,
                    a: 1.0,
                })
                .transition(crate::Transition::opacity())
                .child(el().key("old-dot").size(8.0, 8.0).fill(Color::WHITE))
        } else {
            row()
                .key("new")
                .size(120.0, 24.0)
                .fill(Color {
                    r: 0.2,
                    g: 0.5,
                    b: 0.9,
                    a: 1.0,
                })
                .transition(crate::Transition::none())
        };
        // A sticky sibling keeps `tree_order == true` across the frame where `old` unmounts,
        // matching a diff file header with `sticky_left` whose custom child fades out.
        let hdr = col()
            .key("hdr")
            .w_full()
            .h(40.0)
            .sticky_left(0.0)
            .child(row().key("inner").w_full().h(36.0).child(content));
        col()
            .key("scroll")
            .size(300.0, 200.0)
            .scroll(ScrollSpec {
                stick_bottom: false,
            })
            .scroll_xy()
            .child(
                col()
                    .key("list")
                    .w(500.0)
                    .child(hdr)
                    .child(el().key("body").w_full().h(400.0)),
            )
    }

    let make = || {
        let mut rt = Runtime::new(
            Swap { custom: true },
            view,
            (300.0, 200.0),
            Env::new(true, 2.0),
        );
        rt.frame(0.0);
        for _ in 0..10 {
            rt.frame(1.0 / 60.0);
        }
        rt.state.custom = false;
        rt.invalidate();
        rt
    };

    // 1. Debug strict mode must find zero PaintKeep mismatches across exit and unmount.
    let mut rt_dbg = make();
    rt_dbg.set_paint_keep_strict(true);
    for f in 0..40 {
        rt_dbg.frame(1.0 / 60.0);
        assert_eq!(
            rt_dbg.paint_keep_mismatches(),
            0,
            "frame {f}: unexpected PaintKeep mismatch"
        );
    }

    // 2. Release-like mode (force_copy = true) must match a fresh unskipped paint byte-for-byte
    //    on every frame, including the frame right after the exiting child unmounts.
    let mut rt_copy = make();
    let mut rt_fresh = make();
    rt_copy.core_mut().paint.keep.force_copy = true;
    for f in 0..40 {
        rt_copy.frame(1.0 / 60.0);
        rt_fresh.core_mut().paint.keep.off_once = true;
        rt_fresh.frame(1.0 / 60.0);
        let a = bytemuck::cast_slice::<Instance, u8>(&rt_copy.core().instances);
        let b = bytemuck::cast_slice::<Instance, u8>(&rt_fresh.core().instances);
        assert_eq!(
            a, b,
            "frame {f}: release-mode PaintKeep copied stale exiting child instances"
        );
    }
}

#[test]
fn inh_stays_compact_and_cold_handles_stay_consistent_across_keep_and_scroll() {
    use crate::runtime::paint::inh::Inh;
    assert!(
        std::mem::size_of::<Inh>() <= 96,
        "Inh must stay compact (<= 96 bytes, >4x smaller than pre-split ~440 B), got {}",
        std::mem::size_of::<Inh>()
    );

    let view = |tick: &u32, _: &mut Cx<u32>| {
        col().size(320.0, 200.0).child(
            col()
                .key("scroll")
                .w_full()
                .h(160.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .children((0..24).map(|i| {
                    let card = col()
                        .key(format!("card-{i}"))
                        .w_full()
                        .h(48.0)
                        .clip_rounded(6.0)
                        .hover_group()
                        .hover(Color::WHITE.alpha(0.06))
                        .child(text(format!("Item {i}")).key("label"));
                    if i == 0 {
                        card.child(text(format!("tick {tick}")).key("tick"))
                    } else {
                        card
                    }
                })),
        )
    };

    // Plain tree with no rounded clips/hover groups should push zero InhCold entries.
    let mut plain = Runtime::new(
        (),
        |_: &(), _| {
            col()
                .size(200.0, 100.0)
                .children((0..20).map(|i| el().key(format!("p{i}")).size(20.0, 20.0)))
        },
        (200.0, 100.0),
        Env::new(true, 1.0),
    );
    plain.frame(0.0);
    assert_eq!(
        plain.core().paint.inh_cold.len(),
        0,
        "plain unstyled nodes should not allocate InhCold entries"
    );

    // Filled leaf nodes have no children to inherit `snap_parent`, so they must not push InhCold entries either.
    let mut filled_leaves = Runtime::new(
        (),
        |_: &(), _| {
            col().size(200.0, 100.0).children((0..20).map(|i| {
                el().key(format!("f{i}"))
                    .size(20.0, 20.0)
                    .fill(Color::WHITE)
            }))
        },
        (200.0, 100.0),
        Env::new(true, 1.0),
    );
    filled_leaves.frame(0.0);
    assert_eq!(
        filled_leaves.core().paint.inh_cold.len(),
        0,
        "filled leaf nodes should not allocate InhCold entries"
    );

    // 1. Strict PaintKeep verification across steady frames, sibling commits, and scroll shifts.
    let mut rt = Runtime::new(0u32, view, (320.0, 200.0), Env::new(true, 1.0));
    rt.set_paint_keep_strict(true);
    rt.frame(0.0);
    for step in 1..=6 {
        rt.update(|t, _| *t = step);
        rt.frame(1.0 / 60.0);
        rt.wheel(160.0, 80.0, -40.0);
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.paint_keep_mismatches(),
            0,
            "step {step}: PaintKeep mismatch with InhCold"
        );
    }

    // 2. Release-mode keep copy + scroll shift must match fresh paint byte-for-byte.
    let mut rt_copy = Runtime::new(0u32, view, (320.0, 200.0), Env::new(true, 1.0));
    let mut rt_fresh = Runtime::new(0u32, view, (320.0, 200.0), Env::new(true, 1.0));
    rt_copy.core_mut().paint.keep.force_copy = true;
    rt_copy.frame(0.0);
    rt_fresh.frame(0.0);
    for step in 1..=6 {
        rt_copy.update(|t, _| *t = step);
        rt_fresh.update(|t, _| *t = step);
        rt_copy.frame(1.0 / 60.0);
        rt_fresh.core_mut().paint.keep.off_once = true;
        rt_fresh.frame(1.0 / 60.0);
        assert_eq!(
            bytemuck::cast_slice::<Instance, u8>(&rt_copy.core().instances),
            bytemuck::cast_slice::<Instance, u8>(&rt_fresh.core().instances),
            "step {step} commit: force_copy instances differ from fresh paint"
        );
        rt_copy.wheel(160.0, 80.0, -40.0);
        rt_fresh.wheel(160.0, 80.0, -40.0);
        rt_copy.frame(1.0 / 60.0);
        rt_fresh.core_mut().paint.keep.off_once = true;
        rt_fresh.frame(1.0 / 60.0);
        assert_eq!(
            bytemuck::cast_slice::<Instance, u8>(&rt_copy.core().instances),
            bytemuck::cast_slice::<Instance, u8>(&rt_fresh.core().instances),
            "step {step} scroll: shifted instances differ from fresh paint"
        );
    }
}

#[test]
fn inner_clip_under_scroll_fade_and_children_of_hover_group_shift_copy_bit_exact() {
    let view = |_: &(), _: &mut Cx<()>| {
        col()
            .size(240.0, 220.0)
            .scroll(crate::ScrollSpec::default())
            .key("scroll")
            .scroll_fade(crate::ScrollFade::strength(16.0).linear().full_at(0.01))
            .child(
                col()
                    .key("tall-row")
                    .w(220.0)
                    .hover_group()
                    .children((0..10).map(|i| {
                        col()
                            .key(format!("b{i}"))
                            .w(200.0)
                            .h(40.0)
                            .clip_soft(0.0)
                            .fill(Color::WHITE.alpha(0.2))
                            .child(
                                text(format!(
                                    "Row {i} clipped inside scroll fade and hover group"
                                ))
                                .key(format!("t{i}"))
                                .font(TextStyle::new(12.0, 400.0))
                                .truncate(),
                            )
                    })),
            )
    };
    let mut strict = Runtime::new((), view, (240.0, 220.0), Env::new(true, 2.0));
    #[cfg(debug_assertions)]
    strict.set_paint_keep_strict(true);
    let mut copy = Runtime::new((), view, (240.0, 220.0), Env::new(true, 2.0));
    let mut fresh = Runtime::new((), view, (240.0, 220.0), Env::new(true, 2.0));
    for r in [&mut strict, &mut copy, &mut fresh] {
        r.frame(0.0);
        r.update_if(|_, tx| {
            tx.scroll_to_instant("scroll", 0.0, 30.0);
            false
        });
        r.frame(1.0 / 60.0);
    }
    copy.paint.keep.force_copy = true;
    for y in [42.0f32, 68.5, 96.0] {
        for r in [&mut strict, &mut copy, &mut fresh] {
            r.update_if(|_, tx| {
                tx.scroll_to_instant("scroll", 0.0, y);
                false
            });
        }
        strict.frame(1.0 / 60.0);
        copy.frame(1.0 / 60.0);
        fresh.paint.keep.off_once = true;
        fresh.frame(1.0 / 60.0);
        assert!(copy.paint.keep.last_kept >= 6, "y={y}: inner-clipped children inside hover_group + scroll_fade must shift-copy (kept={})", copy.paint.keep.last_kept);
        assert_eq!(
            bytemuck::cast_slice::<Instance, u8>(&copy.instances),
            bytemuck::cast_slice::<Instance, u8>(&fresh.instances),
            "scroll_fade+hover_group y={y}: instances differ",
        );
        assert_eq!(
            copy.hit.hits, fresh.hit.hits,
            "scroll_fade+hover_group y={y}: hits differ"
        );
    }
}

#[test]
fn paint_order_scratch_unresolved_anchor_and_scroll_paths_reuse_and_rest_cleanly() {
    use crate::el::{Align, Side};
    use crate::{text_input, GrowthSpec, ScrollSpec, TextEdit};

    struct S {
        large: bool,
        tick: usize,
        edit: TextEdit,
    }
    fn view(s: &S, _: &mut Cx<S>) -> El {
        let count = if s.large { 200 } else { 4 };
        col()
            .key("root")
            .size(300.0, 240.0)
            .child(
                text_input(&s.edit, TextStyle::new(13.0, 400.0))
                    .single_line()
                    .key("field")
                    .size(80.0, 24.0)
                    .on_edit(|s: &mut S| &mut s.edit),
            )
            .child(
                el().key("orphan-tip")
                    .size(40.0, 16.0)
                    .fill(Color::WHITE)
                    .anchored("missing-anchor", Side::Bottom, Align::Start, 4.0),
            )
            .child(
                el().key("pop")
                    .size(40.0, 16.0)
                    .fill(Color::WHITE)
                    .anchored("raised-btn", Side::Bottom, Align::Start, 4.0),
            )
            .children((0..count).map(|i| {
                el().key(format!("item-{i}"))
                    .size(60.0, 14.0)
                    .paint_order((i % 3) as i16 - 1)
                    .child(text(format!("{i}-{}", s.tick)))
            }))
            .child(el().key("raised-btn").size(40.0, 16.0).raise())
            .child(
                col()
                    .key("vscroll")
                    .size(200.0, 80.0)
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(
                        col()
                            .key("vlist")
                            .growth(GrowthSpec::default())
                            .virtual_rows(
                                30,
                                18.0,
                                |_: &S, i| format!("vr-{i}").into(),
                                |s: &S, i| {
                                    el().key(format!("vr-{i}"))
                                        .h(18.0)
                                        .child(text(format!("{i}-{}", s.tick)))
                                },
                            ),
                    ),
            )
    }

    let mut edit = TextEdit::new("wide-single-line-content-beyond-80pt");
    edit.focused = true;
    edit.focus = edit.text.len();
    edit.anchor = edit.focus;
    let mut rt = Runtime::new(
        S {
            large: true,
            tick: 0,
            edit,
        },
        view,
        (300.0, 240.0),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);

    // Settle initial virtual-list overscan pass before recording steady-state scratch pointers.
    rt.update(|s, tx| {
        s.tick += 1;
        tx.instant();
    });
    rt.frame(1.0 / 60.0);

    assert_eq!(rt.paint.unresolved_anchor_warnings.len(), 1);
    let first_ptr = rt.paint.order_first.as_ptr();
    let ranks_ptr = rt.paint.order_ranks.as_ptr();
    assert!(rt.paint.order_first.capacity() > 200 && rt.paint.order_ranks.capacity() > 200);
    let vscroll_ptr = rt
        .commit
        .virtuals
        .values()
        .next()
        .unwrap()
        .scroll_path
        .as_ptr();

    rt.update(|s, tx| {
        s.tick += 1;
        s.edit.insert("!");
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.paint.unresolved_anchor_warnings.len(), 1);
    assert_eq!(rt.paint.order_first.as_ptr(), first_ptr);
    assert_eq!(rt.paint.order_ranks.as_ptr(), ranks_ptr);
    assert_eq!(
        rt.commit
            .virtuals
            .values()
            .next()
            .unwrap()
            .scroll_path
            .as_ptr(),
        vscroll_ptr
    );
    assert_eq!(rt.edit.input_scroll.len(), 1);

    rt.update(|s, tx| {
        s.large = false;
        s.edit.focused = false;
        tx.instant();
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.edit.input_scroll.is_empty());
    rt.rest();
    assert!(rt.paint.order_first.capacity() <= 32);
    assert!(rt.paint.order_next.capacity() <= 32);
    assert!(rt.paint.order_ranks.capacity() <= 32);
    assert!(rt.paint.order_lifted.capacity() <= 16);
    assert!(rt.paint.order_lifted_pos.capacity() <= 32);
    assert!(rt.paint.order_base_rank.capacity() <= 32);
    assert!(rt.paint.order_above.capacity() <= 16);
}

#[test]
fn a_kept_child_paints_again_when_its_parent_starts_or_stops_dissolving() {
    fn view(dissolving: &bool, _: &mut Cx<bool>) -> El {
        let child = crate::memo("child", (), || {
            el().key("child")
                .size(32.0, 32.0)
                .opacity(0.5)
                .fill(Color::WHITE)
        });
        let root = el().key("root").size(64.0, 32.0).child(child);
        if *dissolving {
            root.dissolve()
        } else {
            root
        }
    }

    let make = || Runtime::new(false, view, (64.0, 32.0), Env::new(true, 1.0));
    let (mut strict, mut copy, mut fresh) = (make(), make(), make());
    #[cfg(debug_assertions)]
    strict.set_paint_keep_strict(true);
    copy.core_mut().paint.keep.force_copy = true;

    for r in [&mut strict, &mut copy, &mut fresh] {
        r.frame(0.0);
    }

    for (step, &(dissolving, expect_clean)) in [
        (true, false),
        (true, true),
        (false, false),
        (false, true),
        (true, false),
    ]
    .iter()
    .enumerate()
    {
        for r in [&mut strict, &mut copy, &mut fresh] {
            r.state = dissolving;
            r.invalidate();
        }
        strict.frame(1.0 / 60.0);
        copy.frame(1.0 / 60.0);
        fresh.core_mut().paint.keep.off_once = true;
        fresh.frame(1.0 / 60.0);

        let child = strict
            .core()
            .tree
            .nodes
            .iter()
            .position(|n| n.key.as_deref() == Some("child"))
            .unwrap();
        assert_eq!(
            strict.core().paint.keep.clean[child],
            expect_clean,
            "step {step} dissolving={dissolving}: clean mismatch"
        );
        #[cfg(debug_assertions)]
        assert_eq!(
            strict.core().paint.keep.check_mismatches,
            0,
            "step {step} dissolving={dissolving}"
        );
        assert_eq!(
            bytemuck::cast_slice::<Instance, u8>(&copy.core().instances),
            bytemuck::cast_slice::<Instance, u8>(&fresh.core().instances),
            "step {step} dissolving={dissolving}: force_copy instances differ from fresh paint"
        );
    }
}

#[test]
fn kept_opaque_child_repaints_when_sibling_toggles_dissolve_parent() {
    fn view(sibling_alpha: &f32, _: &mut Cx<f32>) -> El {
        let kept = crate::memo("kept", (), || {
            el().key("kept")
                .size(32.0, 32.0)
                .child(el().key("g1").size(16.0, 16.0).fill(Color::WHITE))
                .child(el().key("g2").size(16.0, 16.0).fill(Color::BLACK))
        });
        let sibling = el()
            .key("sibling")
            .size(32.0, 32.0)
            .opacity(*sibling_alpha)
            .fill(Color::WHITE);
        el().key("root")
            .size(64.0, 32.0)
            .dissolve()
            .child(kept)
            .child(sibling)
    }

    let make = || Runtime::new(1.0f32, view, (64.0, 32.0), Env::new(true, 1.0));
    let (mut strict, mut copy, mut fresh) = (make(), make(), make());
    #[cfg(debug_assertions)]
    strict.set_paint_keep_strict(true);
    copy.core_mut().paint.keep.force_copy = true;

    for r in [&mut strict, &mut copy, &mut fresh] {
        r.frame(0.0);
    }

    for (step, &(alpha, expect_dissolve, expect_clean)) in [
        (0.5f32, true, false),
        (0.4, true, true),
        (1.0, false, false),
        (1.0, false, true),
        (0.5, true, false),
    ]
    .iter()
    .enumerate()
    {
        for r in [&mut strict, &mut copy, &mut fresh] {
            r.update(|s, tx| {
                *s = alpha;
                tx.instant();
            });
        }
        strict.frame(1.0 / 60.0);
        copy.frame(1.0 / 60.0);
        fresh.core_mut().paint.keep.off_once = true;
        fresh.frame(1.0 / 60.0);

        let root = strict
            .core()
            .tree
            .nodes
            .iter()
            .position(|n| n.key.as_deref() == Some("root"))
            .unwrap();
        assert_eq!(
            strict.core().paint.dissolve_scratch()[root],
            expect_dissolve,
            "step {step} alpha={alpha}: root dissolve state mismatch"
        );
        let kept = strict
            .core()
            .tree
            .nodes
            .iter()
            .position(|n| n.key.as_deref() == Some("kept"))
            .unwrap();
        assert_eq!(
            strict.core().paint.keep.clean[kept],
            expect_clean,
            "step {step} alpha={alpha}: clean mismatch"
        );
        #[cfg(debug_assertions)]
        assert_eq!(
            strict.core().paint.keep.check_mismatches,
            0,
            "step {step} alpha={alpha}"
        );
        assert_eq!(
            bytemuck::cast_slice::<Instance, u8>(&copy.core().instances),
            bytemuck::cast_slice::<Instance, u8>(&fresh.core().instances),
            "step {step} alpha={alpha}: force_copy instances differ from fresh paint"
        );
    }
}
