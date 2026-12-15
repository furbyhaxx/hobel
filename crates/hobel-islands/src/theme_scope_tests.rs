use super::*;

#[test]
fn nested_layout_choices_do_not_change_siblings() {
    let root = IslandsScope::default();
    let child = root
        .palette(IslandsPalette::CoolSlate)
        .density(IslandsDensity::Compact);
    let nested = child
        .sidebar_surface(SidebarSurface::OnFrame)
        .stripe_labels(true);
    assert_eq!(root.theme().metrics().row_height, 32.0);
    assert_eq!(child.theme().metrics().stripe_width, 48.0);
    assert_eq!(child.theme().sidebar_surface, SidebarSurface::Island);
    assert_eq!(nested.theme().sidebar_surface, SidebarSurface::OnFrame);
    let m = nested.theme().metrics();
    assert_eq!(
        (m.row_height, m.tab_height, m.stripe_width),
        (24.0, 28.0, 80.0)
    );
    assert_eq!(nested.theme().tokens(), child.theme().tokens());
    assert_ne!(nested.theme().tokens(), root.theme().tokens());
}
