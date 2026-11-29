# MNemo DMP and JSON formats

A DMP file is a sequence of sections. Each section contains a header followed by
shot records, including its end-of-survey record. The text stores signed decimal
integers separated by semicolons. The Rust parser accepts tokens that fit in an
`i64` and skips empty tokens. The writer terminates each token with a semicolon
and the file with a newline. [Reading and recovering surveys](README.md)

## Version support

Lengths below count integer tokens. The header length includes the version. The
shot length includes any start and end markers.

| Version | Header | Shot | Read a whole DMP file | Read one section or shot              |
| ------- | -----: | ---: | --------------------- | ------------------------------------- |
| 2       |     10 |   16 | Yes                   | Yes                                   |
| 3       |     13 |   21 | No                    | Yes, with the v3 field behavior below |
| 4       |     13 |   29 | No                    | Yes                                   |
| 5       |     13 |   35 | Yes, including repair | Yes                                   |

Use `Section::from_tokens(tokens)` for an individual section and
`Shot::from_tokens(version, tokens)` for a shot. The packaged
[MNemo format PDF](../MNemo%20DMP%20File%20description.pdf) also describes the
record fields. The crate consumes 35 tokens per v5 shot.

## Section header

The first 13 tokens of the [sample v5 dump](../tests/fixtures/test_v5.dmp)
identify section `BAS`, recorded on 18 November 2023 at 12:33.

| Tokens in order  | Meaning                                            |
| ---------------- | -------------------------------------------------- |
| `5`              | DMP version                                        |
| `68;89;101`      | Section marker, present in v3 through v5           |
| `23;11;18;12;33` | Year since 2000, month, day, hour, minute          |
| `66;65;83`       | Three Unicode character codes for the section name |
| `0`              | Direction, with 0 for `IN` and 1 for `OUT`         |

DMP header dates accept years 2016 through 2099, valid calendar days 1 through
30, and a 24-hour clock. Day 31 is valid in a JSON date but fails an ordinary
DMP read. Repair supplies its own date and time for v5 headers.

## Shot record

Fields appear in the following order. Paired headings, depths, and pitches list
the incoming value first.

| Field                | Versions | Tokens | Meaning                                                                         |
| -------------------- | -------- | -----: | ------------------------------------------------------------------------------- |
| Start marker         | 5        |      3 | `57;67;77`                                                                      |
| Shot type            | All      |      1 | 0 = `CSA`, 1 = `CSB`, 2 = `STANDARD`, 3 = `END_OF_SURVEY`                       |
| Headings             | All      |      4 | Two angles in tenths of a degree                                                |
| Length               | All      |      2 | Hundredths of a metre                                                           |
| Depths               | All      |      4 | Two depths in hundredths of a metre                                             |
| Pitches              | All      |      4 | Two angles in tenths of a degree                                                |
| Passage dimensions   | 4, 5     |      8 | Left, right, up, down in hundredths of a metre                                  |
| Temperature and time | 3, 4, 5  |      5 | Temperature in tenths of a degree Celsius (2 tokens), then hour, minute, second |
| Marker index         | All      |      1 | Nonnegative integer                                                             |
| End marker           | 5        |      3 | `95;25;35`                                                                      |

The v3 writer emits the temperature and time fields shown above. The v3 reader
takes the first temperature token as the marker index and leaves the temperature
and time fields unset.

For a two-token measurement, compute `high * 256 + (low & 255)`, then apply the
field's scale. In the sample's first shot, `13;106` decodes to an incoming
heading of 343.4°. Its incoming pitch is `-1;-17`. The low token contributes
239, giving `-256 + 239 = -17`, or −1.7°.

The writer scales a measurement and rounds to the nearest integer, with ties to
even. For a nonnegative value, it takes bits 8–15 as the high token. For a
negative value, it uses floor division by 255 for the high token. The low token
is the low eight bits expressed as a signed value. At some negative values this
changes the result on a subsequent read. For example, −256 encodes as `-2;0`,
which decodes to −512.

## End of section and end of file

The whole-file reader chooses an end-of-survey pattern from the first version
token. A v2 end record is type 3 followed by 15 zeros. In v5, the end record
consists of the shot start marker, type 3, 28 zeros, and the shot end marker.
The reader also accepts the v5 variant with both headings set to 180° (`7;8;7;8`
in the first four positions after the type).

Only sections closed by one of these patterns reach the model. An unterminated
tail contributes no sections, even if it contains complete measurements. Within
a section, decoding ignores an incomplete final shot and rejects an invalid
complete shot. An empty section fails validation.

When the first section's version exceeds 2, the writer appends
`77;78;50;79;118;101;114;` (`MN2Over`) after the last section. In v5 the end
record closes the section even when this file trailer is absent.

## JSON representation

`DmpFile::to_json` returns JSON text containing an array in section order. Each
section has `date`, `direction`, `name`, `shots`, and `version`. Dates have
minute precision in `YYYY-MM-DD HH:MM` form. Directions and shot types use their
uppercase names. A shot's JSON field `type` corresponds to `Shot::shot_type`.
Object keys are sorted, indentation is two spaces, and the output ends in a
newline. [Complete JSON for the sample survey](../tests/fixtures/test_v5.json)

Read a JSON document with `DmpFile::from_json`. Section and shot objects reject
unknown fields. Optional dimensions, temperature, and time components may be
omitted or supplied as `null`. They serialize as `null` when absent. DMP encodes
absent optional measurements as zeros when the version includes those fields.

| Shot fields                       | Accepted values on input                                       |
| --------------------------------- | -------------------------------------------------------------- |
| `head_in`, `head_out`             | 0° up to but excluding 360°                                    |
| `pitch_in`, `pitch_out`           | −90° to 90°, inclusive                                         |
| `length`, `depth_in`, `depth_out` | Negative input becomes zero. Depths above 1000 m are rejected. |
| `left`, `right`, `up`, `down`     | Nonnegative metres                                             |
| `temperature`                     | −50 °C up to but excluding 50 °C                               |
| `hours`, `minutes`, `seconds`     | Hours 0–23, minutes and seconds 0–59                           |
| `marker_idx`                      | Nonnegative integer                                            |

Each section needs a three-character name and at least one shot. After editing
public fields, call `section.validate()` to check the section and all its shots.
Serialization writes the edited values without rechecking all input constraints.
