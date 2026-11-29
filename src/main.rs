use clap::{Arg, ArgAction, Command, value_parser};
use mnemo_lib_rs::{
    DmpError,
    commands::{self, Corrections},
};
use std::{path::PathBuf, process::ExitCode};
use time::{Date, OffsetDateTime, SignedDuration, macros::format_description};

fn past_date(value: &str) -> Result<Date, String> {
    let date = Date::parse(value, format_description!("[year]-[month]-[day]"))
        .map_err(|e| e.to_string())?;
    if date.year() < 1 || date.to_string() != value || value.len() != 10 {
        return Err("Expected YYYY-MM-DD".into());
    }
    let now = OffsetDateTime::now_local().map_err(|e| e.to_string())?;
    if date.midnight() >= now.date().with_time(now.time()) + SignedDuration::days(1) {
        return Err("Date must be in the past".into());
    }
    Ok(date)
}

fn files(command: Command, output: &'static str) -> Command {
    command
        .arg(
            Arg::new("input_file")
                .short('i')
                .long("input_file")
                .required(true)
                .value_parser(value_parser!(PathBuf))
                .help("Source MNemo DMP file"),
        )
        .arg(
            Arg::new("output")
                .short('o')
                .long(output)
                .required(true)
                .value_parser(value_parser!(PathBuf))
                .help("Destination path"),
        )
        .arg(
            Arg::new("overwrite")
                .short('w')
                .long("overwrite")
                .action(ArgAction::SetTrue)
                .help("Allow writing to an existing destination"),
        )
}

fn cli() -> Command {
    let convert = files(
        Command::new("convert").about("Convert DMP to canonical JSON"),
        "output_file",
    )
    .arg(
        Arg::new("format")
            .short('f')
            .long("format")
            .required(true)
            .value_parser(["json"]),
    );
    let correct = files(
        Command::new("correct").about("Apply post-survey corrections"),
        "output_file",
    )
    .arg(
        Arg::new("date")
            .long("date")
            .value_parser(past_date)
            .help("Replace section dates (YYYY-MM-DD)"),
    )
    .arg(
        Arg::new("length_scaling")
            .long("length_scaling")
            .value_parser(commands::parse_length_scaling)
            .help("Multiply lengths by a positive factor"),
    )
    .arg(
        Arg::new("compass_offset")
            .long("compass_offset")
            .value_parser(commands::parse_compass_offset)
            .help("Add a compass offset in degrees (0–359)"),
    )
    .arg(
        Arg::new("depth_offset")
            .long("depth_offset")
            .allow_negative_numbers(true)
            .value_parser(commands::parse_depth_offset)
            .help("Add a signed depth offset"),
    )
    .arg(
        Arg::new("reverse_azimuth")
            .long("reverse_azimuth")
            .action(ArgAction::SetTrue)
            .help("Take the reciprocal azimuth"),
    );
    Command::new("mnemo")
        .about("Work with MNemo cave survey dumps")
        .display_name("mnemo_lib")
        .version(concat!("version: ", env!("CARGO_PKG_VERSION")))
        .disable_version_flag(true)
        .disable_help_subcommand(true)
        .subcommand_required(true)
        .arg(
            Arg::new("version")
                .long("version")
                .short('v')
                .action(ArgAction::Version),
        )
        .subcommand(convert)
        .subcommand(correct)
        .subcommand(files(
            Command::new("split").about("Write one DMP per section"),
            "output_directory",
        ))
}

fn run() -> Result<(), DmpError> {
    let matches = cli().get_matches();
    let (command, args) = matches.subcommand().expect("required action");
    let input = args
        .get_one::<PathBuf>("input_file")
        .expect("required input");
    let output = args
        .get_one::<PathBuf>("output")
        .expect("required destination");
    let overwrite = args.get_flag("overwrite");
    match command {
        "convert" => commands::convert(input, output, overwrite),
        "split" => commands::split(input, output, overwrite),
        "correct" => commands::correct(
            input,
            output,
            &Corrections {
                date: args.get_one("date").copied(),
                length_scaling: args.get_one("length_scaling").copied(),
                compass_offset: args.get_one("compass_offset").copied(),
                depth_offset: args.get_one("depth_offset").copied(),
                reverse_azimuth: args.get_flag("reverse_azimuth"),
            },
            overwrite,
        ),
        _ => unreachable!("registered actions"),
    }
}

fn main() -> ExitCode {
    // An independently installed action receives the argument tail verbatim.
    let mut args = std::env::args_os().skip(1);
    let action = args.next();
    if let Some(name) = action
        .as_deref()
        .and_then(std::ffi::OsStr::to_str)
        .filter(|name| {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
                && !name.starts_with('-')
                && !matches!(*name, "convert" | "correct" | "split")
        })
    {
        match std::process::Command::new(format!("mnemo-{name}"))
            .args(args)
            .status()
        {
            Ok(status) => return ExitCode::from(status.code().unwrap_or(1) as u8),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => {
                eprintln!("mnemo-{name}: {e}");
                return ExitCode::FAILURE;
            }
        }
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
