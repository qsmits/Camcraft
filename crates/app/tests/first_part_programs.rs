//! Provenance: our own shipped examples, processed through our public CLI.
//! Gate map: covers app::cli, app::project, app::posting, app::operation.
//!
//! Regenerate each program with `camcraft-cli process examples/<name>.camproj
//! -o examples/<name>.nc` after reviewing an intentional output change.

use std::path::Path;

fn assert_example_program(name: &str) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let project = repo.join(format!("examples/{name}.camproj"));
    let golden = repo.join(format!("examples/{name}.nc"));
    let output = std::env::temp_dir().join(format!(
        "camcraft-{name}-program-pin-{}.nc",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&output);
    let status = camcraft_app::cli::run(&[
        "process".into(),
        project.display().to_string(),
        "-o".into(),
        output.display().to_string(),
    ]);
    assert_eq!(status, 0, "{name} must generate, post and verify");
    let actual = std::fs::read_to_string(&output).expect("the CLI posted a program");
    let expected = std::fs::read_to_string(&golden)
        .unwrap_or_else(|e| panic!("{} must ship beside its project: {e}", golden.display()));
    assert!(actual == expected, "{} is stale; compare {} and regenerate it", golden.display(), output.display());
    std::fs::remove_file(output).expect("remove the generated program");
}

#[test]
fn first_part_posts_the_shipped_program() {
    assert_example_program("first-part");
}

#[test]
fn first_router_part_posts_the_shipped_program() {
    assert_example_program("first-router-part");
}

/// `first-part` was saved before an operation took its feeds from its tool:
/// F1200 and plunge 300 beside tools with F1800 and F3000. It opens with
/// those feeds, saves without a new field, and the program above is the one
/// that it always gave.
#[test]
fn an_operation_that_was_saved_keeps_its_feeds_beside_a_tool_with_others() {
    use camcraft_app::operation::OpParams;
    use camcraft_app::{model, project, world::new_world};
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let world = new_world();
    project::load(&world, &repo.join("examples/first-part.camproj")).expect("the example opens");
    let mut milled = 0;
    for (name, e) in model::named_entities(&world) {
        let Some(op) = model::operation_of(&world, &e) else { continue };
        assert!(op.origins.is_empty(), "{name}: the file does not say who gave its numbers");
        if let OpParams::Pocket { feed, plunge_feed, .. } | OpParams::Face { feed, plunge_feed, .. } = &op.params {
            let tool = model::find_by_name(&world, &op.tool).and_then(|e| model::tool_of(&world, &e)).expect("its tool");
            assert_eq!((*feed, *plunge_feed), (1200.0, 300.0), "{name}");
            assert!(tool.feed > 1700.0, "{name}: the tool has another feed: {}", tool.feed);
            milled += 1;
        }
    }
    assert_eq!(milled, 2, "the Pocket and the Face");
    assert!(!project::save_text(&world).expect("saves").contains("\"origins\""));
    let program = std::fs::read_to_string(repo.join("examples/first-part.nc")).expect("its program");
    assert!(program.contains("F1200") && !program.contains("F1800") && !program.contains("F3000"), "the program that the test above compares");
}
