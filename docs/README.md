# Working with MNemo surveys

Use the `mnemo` command to split, correct, or export a DMP file. The
`mnemo_lib_rs` library also lets you inspect individual shots and recover an
interrupted v5 survey. [Installation and quick start](../README.md) ·
[DMP and JSON format reference](format.md)

## Export one section

A dump can contain several sections with the same name. `mnemo split` numbers
them in file order, starting at 1. To try it with the supplied v5 survey, run
these commands from the crate directory with `mnemo` installed.

```sh
cp tests/fixtures/test_v5.dmp survey.dmp
mkdir sections
mnemo split -i survey.dmp -o sections
mnemo convert -i sections/survey.dmp.1.dmp -o first-section.json -f json
```

The first section in `first-section.json` is named `BAS` and dated
`2023-11-18 12:33`. Its first shot measures 0.15 m at an incoming heading of
343.4°. Its second shot is the end-of-survey record. When counting measurements,
exclude shots whose `type` is `END_OF_SURVEY`.

To export the entire survey, give `mnemo convert` the original DMP file. The
split directory must already exist. By default it must be empty, and both
`convert` and `correct` require a new output file. Use `-w` or `--overwrite` to
replace a file or split into a populated directory.

## Correct measurements

Apply a 5% length increase to the section from the example and inspect the
result. The first shot's length rounds to 0.16 m.

```sh
mnemo correct -i sections/survey.dmp.1.dmp -o corrected.dmp --length_scaling 1.05
mnemo convert -i corrected.dmp -o corrected.json -f json
```

You can combine corrections. The command applies them in the following order.

| Option                     | Effect                                                                          |
| -------------------------- | ------------------------------------------------------------------------------- |
| `--date YYYY-MM-DD`        | Set every section's calendar date and preserve its time of day.                 |
| `--length_scaling FACTOR`  | Multiply shot lengths by a positive factor and round to 0.01 m.                 |
| `--compass_offset DEGREES` | Add an integer from 0 to 359 to both headings, wrap at 360°, and round to 0.1°. |
| `--depth_offset METRES`    | Add a signed offset to both depths and round to 0.01 m.                         |
| `--reverse_azimuth`        | Rotate both headings by 180°, wrap at 360°, and round to a whole degree.        |

The same edits apply to end-of-survey records. A compass or depth correction can
change the marker that the file reader uses to find a section. If a later
conversion yields fewer sections than expected, compare the section counts in
the original and corrected files. In Rust, `commands::Corrections::apply` edits
a loaded `DmpFile` in memory, so you can export the corrected values with
`write_json` before reading from disk again.

## Recover an interrupted v5 survey

An ordinary read returns only sections that end with a recognized marker. It can
succeed with zero sections. For example, save the following excerpt as
`interrupted.dmp`. It contains the first header and measurement from the sample
survey and ends just before the end marker.

```text
5;68;89;101;23;11;18;12;33;66;65;83;0;
57;67;77;2;13;106;13;105;0;15;0;0;0;0;-1;-17;-1;-18;
0;0;0;0;0;0;0;0;1;4;12;33;54;0;95;25;35;
```

Use `DmpFile::from_dmp_repair` with the survey date. To construct a
`time::Date`, add `time = "0.3"` to your application's dependencies alongside
`mnemo-lib-rs`.

```rust
use mnemo_lib_rs::DmpFile;
use time::{Date, Month};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let date = Date::from_calendar_date(2023, Month::November, 18)?;
    let survey = DmpFile::from_dmp_repair("interrupted.dmp", date)?;
    for section in &survey.sections {
        println!("{}: {} records", section.name, section.shots.len());
    }
    survey.write_dmp("recovered.dmp")?;
    Ok(())
}
```

The example prints `BAS: 2 records`. Repair finds sections by their v5 headers,
keeps complete shots, and adds an end record when the last shot has another
type. It assigns **every** section the supplied date at midnight, including
sections with an intact date. Repair discards a partial final shot. Each section
needs a decodable header and at least one complete shot. If a complete shot
fails to decode, the repair returns an error.

## Choose a Rust entry point

| Input          | Read a survey                  | Recover v5                             |
| -------------- | ------------------------------ | -------------------------------------- |
| File path      | `DmpFile::from_dmp(path)`      | `DmpFile::from_dmp_repair(path, date)` |
| DMP text       | `DmpFile::parse(text)`         | `DmpFile::parse_repair(text, date)`    |
| Integer tokens | `DmpFile::from_tokens(tokens)` | `DmpFile::repair_tokens(tokens, date)` |

Access the records through `survey.sections` and `section.shots`.
`DmpFile::from_json` reads JSON text. To serialize a survey in memory, use
`to_json`, `to_dmp`, or `to_tokens`. The file methods `write_json` and
`write_dmp` create or replace the destination file.
