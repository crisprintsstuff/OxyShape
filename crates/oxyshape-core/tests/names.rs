use std::fs;

use glam::Vec3;
use oxyshape_core::{
    ArraySpace, LinearArray, MAX_NAME_CHARS, Project, Row, export_brush_project,
    open_brush_recipes, open_project, save_project,
};

#[test]
fn names_require_v20_only_while_present() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("part.oxyshape");
    let mut project = Project::default();
    save_project(&project, &path).unwrap();
    let original = fs::read_to_string(&path).unwrap();
    assert!(original.contains("\"version\": 1,"));
    assert!(!original.contains("\"name\""));
    project = open_project(&path).unwrap();
    project.rename(1, None, "  Ø 7 mm  ").unwrap();
    assert_eq!(project.rows[1].name(), Some("Ø 7 mm"));
    save_project(&project, &path).unwrap();
    assert_eq!(open_project(&path).unwrap(), project);
    project.rename(1, None, "   ").unwrap();
    save_project(&project, &path).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), original);

    assert!(project.group_with_next(0));
    let label = "穴".repeat(MAX_NAME_CHARS);
    project.rename(0, Some(1), &label).unwrap();
    save_project(&project, &path).unwrap();
    assert_eq!(open_project(&path).unwrap(), project);
    let mut file: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(file["version"], 20);
    file["version"] = 1.into();
    fs::write(&path, file.to_string()).unwrap();
    assert!(open_project(&path).unwrap_err().contains("version 20"));
    file["version"] = 20.into();
    for invalid in [
        "",
        " extra ",
        "a\nb",
        "a\u{2028}b",
        &"a".repeat(MAX_NAME_CHARS + 1),
    ] {
        file["project"]["rows"][0]["members"][1]["name"] = invalid.into();
        fs::write(&path, file.to_string()).unwrap();
        assert!(open_project(&path).is_err());
    }
    fs::write(
        &path,
        original.replace("\"version\": 1,", "\"version\": 20,"),
    )
    .unwrap();
    assert!(open_project(&path).is_err());
}

#[test]
fn grouped_labels_follow_disabled_copies_and_promoted_members() {
    let mut p = Project::default();
    let Row::Shape { primitive, .. } = &mut p.rows[1] else {
        unreachable!()
    };
    primitive.enabled = false;
    p.rename(0, None, "Housing").unwrap();
    p.rename(1, None, "Bore").unwrap();
    assert!(p.group_with_next(0));
    assert_eq!(p.rows[0].name(), None);
    p.rename(0, None, "Bracket").unwrap();
    assert_eq!(p.duplicate(0, None), Some((1, None)));
    assert_eq!(p.rows[0], p.rows[1]);
    p.rename(1, None, "Spare").unwrap();
    p.rename(1, Some(1), "Hole").unwrap();
    *p.array_mut(1, Some(1)).unwrap() = Some(LinearArray {
        enabled: true,
        count: 2,
        spacing: Vec3::X,
        space: ArraySpace::World,
    });
    assert!(p.make_independent(1, Some(1)));
    assert_eq!(p.move_out(1, 2), Some(2));
    p.rename(2, None, "Second hole").unwrap();
    for (index, group_name, cutter) in [(0, "Bracket", "Bore"), (1, "Spare", "Hole")] {
        assert_eq!(p.rows[index].name(), Some(group_name));
        let Row::Group { members, .. } = &p.rows[index] else {
            unreachable!()
        };
        assert_eq!(members[0].name.as_deref(), Some("Housing"));
        assert_eq!(members[1].name.as_deref(), Some(cutter));
        assert!(!members[1].primitive.enabled);
    }
    assert_eq!(p.move_out(0, 1), Some(1));
    assert_eq!(p.rows[1].name(), Some("Bore"));
    assert_eq!(p.rows[3].name(), Some("Second hole"));
    let before = p.clone();
    for (row, child) in [(1, Some(0)), (0, Some(2)), (4, None)] {
        assert!(p.rename(row, child, "Missing").is_err());
    }
    assert_eq!(p, before);
}

#[test]
fn editable_brush_copy_keeps_the_recipe_and_piece_name() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("part.oxb");
    let mut p = Project {
        bake_resolution: 32,
        ..Project::default()
    };
    assert!(p.group_with_next(0));
    let unnamed = p.clone();
    p.rename(0, None, "Bracket").unwrap();
    p.rename(0, Some(1), "Bore").unwrap();
    let original = p.clone();
    export_brush_project(&p, &path, "Part").unwrap();
    let recipe = open_brush_recipes(&path).unwrap().remove(0);
    assert_eq!(recipe.name, "Part");
    assert_eq!(recipe.project, unnamed);
    assert_eq!(p, original);
}
