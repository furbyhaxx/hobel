use super::*;

#[test]
fn prompt_requires_title_and_cancel_label() {
    assert!(BiometricPromptSpec::new().validate().is_ok());
    assert!(BiometricPromptSpec::new().title(" \n").validate().is_err());
    assert!(BiometricPromptSpec::new()
        .cancel_label("")
        .validate()
        .is_err());
}

#[test]
fn authentication_outcomes_distinguish_cancellation_enrollment_and_failure() {
    assert_eq!(android_result(0, None), BiometricResult::Authenticated);
    assert_eq!(android_result(5, None), BiometricResult::Cancelled);
    assert_eq!(android_result(10, None), BiometricResult::Cancelled);
    assert_eq!(android_result(7, None), BiometricResult::Unavailable);
    assert_eq!(android_result(11, None), BiometricResult::NotEnrolled);
    assert_eq!(android_result(14, None), BiometricResult::NotEnrolled);
    assert_eq!(android_result(12, None), BiometricResult::Unavailable);
    assert_eq!(android_result(-1, None), BiometricResult::Unsupported);
    assert_eq!(
        android_result(8, Some("Sensor failed".into())),
        BiometricResult::Failed("Sensor failed".into())
    );
    assert_eq!(android_availability(14), BiometricAvailability::NotEnrolled);
    assert_eq!(android_availability(12), BiometricAvailability::Unavailable);
}

#[test]
fn headless_prompt_reports_unsupported_once() {
    let result = std::rc::Rc::new(std::cell::Cell::new(None));
    let reply = result.clone();
    crate::Tx::default().authenticate_biometrics(BiometricPromptSpec::new(), move |answer| {
        assert!(reply.replace(Some(answer)).is_none());
    });
    assert_eq!(result.take(), Some(BiometricResult::Unsupported));
    assert_eq!(availability(), BiometricAvailability::Unsupported);
}
