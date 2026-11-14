use mako_local::{Phase, Progress, WorldInfo};

pub const EULA_TEXT: [&str; 3] = [
    "Singleplayer runs the official Minecraft 1.8.9 server on this computer. Mako Client downloads it and a Java runtime from Mojang the first time you play.",
    "The server is covered by the Minecraft EULA. By clicking I Agree you accept it.",
    "Nothing starts until you agree. You can read the full text here:",
];

const MIB: f64 = 1024.0 * 1024.0;

fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

pub fn format_time(ms: u64) -> String {
    let seconds = i64::try_from(ms / 1000).unwrap_or(i64::MAX / 2);
    let (year, month, day) = civil(seconds.div_euclid(86_400));
    let minutes = seconds.rem_euclid(86_400) / 60;
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        minutes / 60,
        minutes % 60
    )
}

pub fn detail(world: &WorldInfo) -> String {
    match world.last_played_ms {
        Some(ms) => format!("{} ({})", world.id, format_time(ms)),
        None => format!("{} (never played)", world.id),
    }
}

pub fn mode_line(world: &WorldInfo) -> String {
    let mut line = format!("{} Mode", world.mode.label());
    if world.allow_cheats {
        line.push_str(", Cheats");
    }
    line
}

pub fn status_text(progress: Progress) -> String {
    let what = match progress.phase {
        Phase::Checking => return "Checking files...".into(),
        Phase::Starting => return "Starting the world...".into(),
        Phase::ServerFiles => "Downloading the Minecraft server",
        Phase::JavaRuntime => "Downloading Java",
    };
    if progress.total == 0 {
        return format!("{what}...");
    }
    let percent = progress.done * 100 / progress.total;
    format!(
        "{what}: {percent}% ({:.0} of {:.0} MB)",
        progress.done as f64 / MIB,
        progress.total as f64 / MIB
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_dates_in_utc() {
        assert_eq!(format_time(0), "1970-01-01 00:00 UTC");
        assert_eq!(format_time(1_700_000_000_000), "2023-11-14 22:13 UTC");
        assert_eq!(format_time(951_782_400_000), "2000-02-29 00:00 UTC");
    }

    #[test]
    fn describes_progress() {
        let progress = |phase, done, total| Progress { phase, done, total };
        assert_eq!(
            status_text(progress(Phase::Checking, 0, 0)),
            "Checking files..."
        );
        assert_eq!(
            status_text(progress(Phase::JavaRuntime, 50 << 20, 100 << 20)),
            "Downloading Java: 50% (50 of 100 MB)"
        );
        assert_eq!(
            status_text(progress(Phase::ServerFiles, 0, 0)),
            "Downloading the Minecraft server..."
        );
    }
}
