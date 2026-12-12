use super::{TreeCheckState, TreeModel};

#[test]
fn checked_subtrees_survive_collapse_and_lazy_children() {
    use TreeCheckState::{Checked, Mixed, Unchecked};
    let mut tree = TreeModel::new();
    assert!(tree.insert_branch(None, "root", ()));
    assert!(tree.insert_branch(Some("root"), "habitats", ()));
    assert!(tree.insert(Some("habitats"), "ridge", ()));
    assert!(tree.insert(Some("habitats"), "river", ()));
    assert!(tree.insert(Some("root"), "notes", ()));
    assert_eq!(tree.check_state("root"), Some(Unchecked));
    assert_eq!(tree.check_state("missing"), None);
    assert!(!tree.set_checked("missing", true));
    assert!(tree.set_checked("root", true));
    assert_eq!(tree.check_state("ridge"), Some(Checked));
    assert_eq!(tree.check_state("notes"), Some(Checked));
    assert!(tree.insert(Some("habitats"), "marsh", ()));
    assert_eq!(tree.check_state("marsh"), Some(Checked));

    assert!(tree.set_checked("river", false));
    assert_eq!(tree.check_state("habitats"), Some(Mixed));
    assert_eq!(tree.check_state("root"), Some(Mixed));
    assert!(tree.insert(Some("habitats"), "bay", ()));
    assert_eq!(tree.check_state("bay"), Some(Unchecked));
    tree.set_expanded("habitats", true);
    tree.set_expanded("habitats", false);
    assert_eq!(tree.check_state("habitats"), Some(Mixed));
    assert!(!tree.is_selected("habitats"));
    assert!(tree.set_checked("habitats", true));
    assert_eq!(tree.check_state("root"), Some(Checked));
    assert!(!tree.set_checked("habitats", true));

    tree.clear();
    assert!(tree.insert(None, "root", ()));
    assert_eq!(tree.check_state("root"), Some(Unchecked));
}
