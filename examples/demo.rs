use mnemo_lib_rs::{DmpError, DmpFile};
use std::path::Path;

fn main() -> Result<(), DmpError> {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    for name in ["test_v5.dmp", "test_v2.dmp"] {
        let file = DmpFile::from_dmp(fixtures.join(name))?;
        eprintln!("{name}: {} sections", file.sections.len());
        for section in &file.sections {
            eprintln!(
                "{}  {}  {} shots",
                section.name,
                section.date,
                section.shots.len()
            );
        }
        print!("{}", file.to_json()?);
    }
    Ok(())
}
