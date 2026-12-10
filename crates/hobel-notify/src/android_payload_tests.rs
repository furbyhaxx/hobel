use super::*;

#[test]
fn notification_keys_survive_process_restart_and_separate_tap_targets() {
    assert_eq!(notification_id("hobel.gallery.demo"), -1_311_474_762);
    assert_ne!(pending_key("message", 0), pending_key("message", 1));
    assert_ne!(pending_key("1:message", 0), pending_key("message", 1));
    assert_ne!(pending_key("message", 1), pending_key("message", 2));
}

#[test]
fn click_preserves_ordered_info_and_cannot_confuse_user_info_with_the_action() {
    let n = Notification::new("é:📬", "Message")
        .info("thread", "📬\0:123")
        .info("thread", "duplicate")
        .info(ACTION, "forged");
    let click = decode_click(n.id.clone(), None, encode_info(&n).map(str::to_owned).collect())
        .expect("content tap");
    assert_eq!(click.id, "é:📬");
    assert_eq!(click.info, [("thread".into(), "📬\0:123".into()), ("thread".into(), "duplicate".into())]);
    assert_eq!(click.action(), None);

    let click = decode_click(n.id, Some("open:📬".into()), vec![ACTION.into(), "forged".into()])
        .expect("action tap");
    assert_eq!(click.action(), Some("open:📬"));
    assert!(decode_click("truncated".into(), None, vec!["key".into()]).is_none());
}

#[test]
fn reply_fields_do_not_use_up_android_button_slots() {
    let n = Notification::new("n", "Message")
        .reply("reply", "Write a reply", "Send")
        .action("open", "Open")
        .action("read", "Mark read")
        .action("archive", "Archive")
        .action("dismiss", "Dismiss");
    assert_eq!(buttons(&n).collect::<Vec<_>>(), [("open", "Open"), ("read", "Mark read"), ("archive", "Archive")]);
}

#[test]
fn locking_a_channel_to_silent_does_not_disable_opt_in_sound() {
    let n = Notification::new("n", "Message");
    assert_eq!(channel(n.sound), "hobel.notifications.silent");
    assert_eq!(channel(n.sound(true).sound), "hobel.notifications.sound");
}
