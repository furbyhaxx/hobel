use super::{valid_permission_name, PermissionStatus};

#[test]
fn permission_status_maps_kotlin_codes() {
    assert_eq!(PermissionStatus::from_raw(0), PermissionStatus::Granted);
    assert!(PermissionStatus::Granted.is_granted());
    assert_eq!(PermissionStatus::from_raw(1), PermissionStatus::Denied);
    assert!(!PermissionStatus::Denied.is_granted());
    assert_eq!(
        PermissionStatus::from_raw(2),
        PermissionStatus::Undetermined
    );
    assert_eq!(PermissionStatus::from_raw(3), PermissionStatus::Restricted);
    assert_eq!(
        PermissionStatus::from_raw(-1),
        PermissionStatus::Unsupported
    );
    assert_eq!(
        PermissionStatus::from_raw(99),
        PermissionStatus::Unsupported
    );
}

#[test]
fn permission_name_validation_rejects_empty_nul_and_whitespace() {
    assert!(valid_permission_name("android.permission.RECORD_AUDIO"));
    assert!(valid_permission_name(
        "android.permission.POST_NOTIFICATIONS"
    ));
    assert!(!valid_permission_name(""));
    assert!(!valid_permission_name("android.permission.RECORD_AUDIO\0"));
    assert!(!valid_permission_name("android.permission.RECORD AUDIO"));
    assert!(!valid_permission_name("android.permission.RECORD_AUDIO\n"));
}
