//! Every connector's manifest in this repository keeps every rule: the same check ODIN's review starts with.
use std::path::Path;

#[test]
fn every_connector_manifest_keeps_every_rule() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../connectors");
    let mut seen = 0;
    for entry in std::fs::read_dir(&root).expect("the connectors folder") {
        let dir = entry.unwrap().path();
        let file = dir.join("manifest.json");
        if !file.exists() {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        let (m, problems) = odin_connector_kit::manifest::check(&text);
        let m = m.unwrap_or_else(|| panic!("{}: {problems:?}", file.display()));
        assert_eq!(problems, Vec::<String>::new(), "{}", file.display());
        assert_eq!(dir.file_name().unwrap().to_str().unwrap(), m.id, "the folder is named after the connector's id");
        seen += 1;
    }
    assert!(seen >= 5, "the first five connectors are here");
}
