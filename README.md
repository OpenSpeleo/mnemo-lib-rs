# mnemo-lib-rs

`mnemo-lib-rs` reads and writes MNemo v2 and v5 cave survey dumps. Use the
`mnemo_lib_rs` Rust library or the `mnemo` command to export JSON, correct
measurements, or split a survey into sections.

## Command line

Install `mnemo` from the crate directory with `cargo install --locked --path .`.

```sh
mnemo convert -i survey.dmp -o survey.json -f json
mnemo correct -i survey.dmp -o corrected.dmp --length_scaling=1.05
mkdir sections
mnemo split -i survey.dmp -o sections
```

The correction above increases shot lengths by 5%. Use `mnemo correct --help`
for date, compass, depth, and reverse-azimuth options. Corrections also apply to
end-of-survey records. Changing their heading or depth can cause a later read to
omit the affected section.

`split` requires an existing directory and writes `survey.dmp.1.dmp`,
`survey.dmp.2.dmp`, and so on. Use an empty directory or pass `--overwrite` to
write into a populated one. All three commands accept `--overwrite` to replace
existing output files.

## Rust library

To use a local checkout, run `cargo add --path /path/to/mnemo-lib-rs` in your
Rust project.

```rust,no_run
# #[cfg(feature = "models")]
use mnemo_lib_rs::{DmpError, DmpFile};

# #[cfg(feature = "models")]
fn main() -> Result<(), DmpError> {
    let survey = DmpFile::from_dmp("survey.dmp")?;
    for section in &survey.sections {
        println!("{} ({})", section.name, section.date);
    }
    survey.write_json("survey.json")
}
# #[cfg(not(feature = "models"))]
# fn main() {}
```

`DmpFile::parse` reads DMP text from memory. `to_json` returns a JSON array of
sections, and `write_dmp` saves a survey in DMP format.

The reader returns sections with a recognized end-of-survey record and omits an
unfinished tail. For interrupted v5 dumps,
`DmpFile::from_dmp_repair(path, date)` recovers sections by their headers and
sets their dates to midnight on the supplied date.
[DMP format reference](https://github.com/OpenSpeleo/mnemo-lib-rs/blob/master/docs/format.md)

## License

[AGPL-3.0-or-later](https://github.com/OpenSpeleo/mnemo-lib-rs/blob/master/LICENSE)

## Embedded device API

Use `default-features = false, features = ["device"]` for native v5 survey
records, streaming USB/HTTP DMP/CSV/JSON exports, shot encoding, warnings,
geometry and statistics. The implementation lives under `device`; it borrows
record bytes and streams exports through `std::io::Write` instead of allocating
a complete token buffer or file model. Geometry retains the device's bounded
station collection. This API needs `std`, as provided by ESP-IDF.

`device::exports::NativeImage` accepts a complete logical EEPROM snapshot.
`ExportFormat` distinguishes raw USB bytes, signed decimal HTTP DMP, native CSV
and canonical JSON. These formats deliberately preserve their separate native
framing and numeric rules. They are not interchangeable with the
Python-compatible `DmpFile::to_dmp` output. `device::records`, `device::measure`
and `device::geometry` own record framing, measurement encoding and survey
calculations. EEPROM writes, USB/HTTP transport ownership and screen behavior
belong to callers.

The default `cli` feature preserves the CLI and existing public file/model APIs.
`models` exposes those APIs without compiling Clap; it retains local-clock
support used by `Section::from_tokens_uncorrupt`. The device-only feature set
compiles neither Clap nor the whole-file model and local-clock implementation.
